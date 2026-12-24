//! A browser for an agent (FAC-3). It runs in a container of its own beside the agent's, in the same
//! network: it reaches what the agent serves there, and outside only what the step may reach. It is
//! driven from here, through the port that Chromium opens for tools, and knows nothing of the agent's
//! access or secrets.

use crate::image::Image;
use crate::programs::Running;
use crate::proxy::{self, BACK, PORT};
use crate::sandbox::{At, Pod, Program};
use crate::{Result, Trouble, While};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::runtime::Runtime;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use workflows::hands::{Act, Browsing, Came, PICTURE, Picture};

/// Where the browser listens to us. Not a port that people's programs like to use.
const TOOLS: u16 = 9229;
/// How long the browser may take to start, and one step in it.
const START: Duration = Duration::from_secs(30);
const STEP: Duration = Duration::from_secs(20);
/// The most text of a page that is given back, and how many things to click on.
const TEXT: usize = 6000;
const THINGS: usize = 120;

/// Says what is on the page and finds what a step means. Its answers are text that the page made, so
/// they count as nothing more than that.
const SCRIPT: &str = include_str!("browser.js");

type Socket = WebSocketStream<UnixStream>;
pub struct Browser {
    // In this order: the line, then what carries it, then the browser.
    line: Socket,
    runtime: Runtime,
    _back: Running,
    shell: Running,
    asked: u64,
    /// What went wrong on the page since it was last said.
    errors: Vec<String>,
}

impl Browser {
    pub fn start(pod: &Pod, image: &Image, room: &Path, program: &Path, go_on: &dyn Fn() -> bool) -> Result<Browser> {
        let doing = "Starting the browser";
        let output = File::create(room.join("browser.log")).while_(doing)?;
        let options = format!(
            "--headless --no-sandbox --disable-gpu --disable-dev-shm-usage --no-first-run --hide-scrollbars \
             --user-data-dir=/tmp/browser --window-size=1280,800 --proxy-server=http://127.0.0.1:{PORT} \
             --remote-debugging-address=127.0.0.1 --remote-debugging-port={TOOLS} about:blank"
        );
        let find = format!(
            "for b in headless-shell chromium chromium-browser google-chrome chrome; do \
             if command -v $b >/dev/null 2>&1; then exec $b {options}; fi; done; echo no browser is in this image; exit 1"
        );
        let mut env = vec![
            ("PATH".to_owned(), "/headless-shell:/usr/local/bin:/usr/bin:/bin".to_owned()),
            ("HOME".to_owned(), "/tmp".to_owned()),
        ];
        env.extend(image.env.iter().filter(|(k, _)| k != "PATH" && k != "HOME").cloned());
        let p = Program {
            command: vec!["sh".into(), "-c".into(), find],
            at: "/tmp".into(),
            env,
            folders: Vec::new(),
            output: At::File(&output),
        };
        let mut shell = pod.start("browser", image, &p)?;
        let mut answers = pod.answers(program, TOOLS)?;
        let until = Instant::now() + START;
        while !answers.ended() {
            if shell.ended() || Instant::now() > until {
                let said = std::fs::read_to_string(room.join("browser.log")).unwrap_or_default();
                let last = said.lines().last().unwrap_or("it did not answer in time").to_owned();
                return Err(Trouble::Failed(format!("The browser did not start: {last}.")));
            } else if !go_on() {
                return Err(Trouble::Stopped);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let back = pod.back(program, TOOLS)?;
        let folder = File::open(room.join("net").join(BACK)).while_(doing)?;
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().while_(doing)?;
        let line = runtime.block_on(async {
            tokio::time::timeout(START, open(&folder))
                .await
                .map_err(|_| Trouble::Failed("The browser did not answer.".into()))?
        })?;
        let mut b = Browser { line, runtime, _back: back, shell, asked: 0, errors: Vec::new() };
        for domain in ["Page.enable", "Runtime.enable", "Log.enable"] {
            b.call(domain, json!({}))?;
        }
        Ok(b)
    }
    pub fn ended(&mut self) -> bool {
        self.shell.ended()
    }

    /// Does the steps one after another, and shows the page after the last one. A step that cannot be
    /// done ends them, and the page is shown as it is then.
    pub fn browse(&mut self, steps: &[Browsing], go_on: &dyn Fn() -> bool) -> Result<Came> {
        let mut wrong = None;
        for (n, s) in steps.iter().enumerate() {
            if !go_on() {
                return Err(Trouble::Stopped);
            }
            match self.step(s) {
                Ok(()) => self.settle(go_on)?,
                Err(Trouble::Stopped) => return Err(Trouble::Stopped),
                Err(Trouble::Failed(why) | Trouble::Command(why)) => {
                    wrong = Some(format!("Step {} was not done: {why}", n + 1));
                    break;
                }
            }
        }
        let mut text = wrong.as_ref().map_or_else(String::new, |w| format!("{w}\n\n"));
        text += &self.page()?;
        if !self.errors.is_empty() {
            text += "\n\nErrors that the page reported:\n";
            text += &std::mem::take(&mut self.errors).join("\n");
        }
        Ok(Came { text, failed: wrong.is_some(), picture: self.picture()? })
    }

    fn step(&mut self, s: &Browsing) -> Result<()> {
        match s.act {
            Act::Go => {
                let to = if s.on.contains("://") { s.on.clone() } else { format!("http://{}", s.on) };
                if !(to.starts_with("http://") || to.starts_with("https://")) {
                    return Err("Only addresses with http or https can be opened.".to_owned().into());
                }
                let went = self.call("Page.navigate", json!({ "url": to }))?;
                match went["errorText"].as_str() {
                    Some(why) => Err(format!(
                        "{to} could not be opened ({why}). Addresses outside have to be allowed by the workflow."
                    )
                    .into()),
                    None => Ok(()),
                }
            }
            Act::Click => {
                let at = self.find(&s.on, "click")?;
                self.click(&at)
            }
            Act::Type => {
                let at = self.find(&s.on, "type")?;
                if at["select"].as_bool() == Some(true) {
                    return self.said("choose", &json!([s.on, s.text])).map(drop);
                }
                self.click(&at)?;
                self.said("clear", &json!([s.on]))?;
                self.call("Input.insertText", json!({ "text": s.text })).map(drop)
            }
            Act::Press => self.press(&s.on),
            Act::Wait => {
                let until = Instant::now() + STEP;
                while self.said("shows", &json!([s.on]))? != json!(true) {
                    if Instant::now() > until {
                        return Err(format!("The page did not show \"{}\" in {} seconds.", s.on, STEP.as_secs()).into());
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                Ok(())
            }
            Act::Scroll => self.said("scroll", &json!([s.on])).map(drop),
            Act::Size => {
                let (w, h) =
                    s.on.split_once('x').ok_or_else(|| Trouble::from("Give a size such as 390x844.".to_owned()))?;
                let side = |t: &str| t.trim().parse::<u64>().ok().filter(|n| (200..=2000).contains(n));
                let (Some(width), Some(height)) = (side(w), side(h)) else {
                    return Err("Each side has 200 to 2000 pixels.".to_owned().into());
                };
                let size = json!({ "width": width, "height": height, "deviceScaleFactor": 1, "mobile": width < 600 });
                self.call("Emulation.setDeviceMetricsOverride", size).map(drop)
            }
        }
    }
    /// Where something is, by its number from the last look, its name, or a selector.
    fn find(&mut self, on: &str, to: &str) -> Result<Value> {
        let at = self.said("find", &json!([on, to]))?;
        if at.is_null() {
            return Err(format!("Nothing here is called \"{on}\".").into());
        }
        Ok(at)
    }
    fn click(&mut self, at: &Value) -> Result<()> {
        for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
            let n = u8::from(kind != "mouseMoved");
            let button = if n == 0 { "none" } else { "left" };
            let e = json!({ "type": kind, "x": at["x"], "y": at["y"], "button": button, "clickCount": n });
            self.call("Input.dispatchMouseEvent", e)?;
        }
        Ok(())
    }
    fn press(&mut self, key: &str) -> Result<()> {
        let code = match key {
            "Enter" => 13,
            "Tab" => 9,
            "Escape" => 27,
            "Backspace" => 8,
            "Delete" => 46,
            "Space" => 32,
            "ArrowLeft" => 37,
            "ArrowUp" => 38,
            "ArrowRight" => 39,
            "ArrowDown" => 40,
            "PageUp" => 33,
            "PageDown" => 34,
            "Home" => 36,
            "End" => 35,
            _ => {
                return Err(format!(
                    "There is no key {key} here. Use Enter, Tab, Escape, Backspace, Delete, Space, an arrow such as ArrowDown, PageUp, PageDown, Home or End."
                )
                .into());
            }
        };
        let (name, text) = match key {
            "Enter" => ("Enter", "\r"),
            "Space" => (" ", " "),
            other => (other, ""),
        };
        for kind in ["keyDown", "keyUp"] {
            let mut e = json!({ "type": kind, "key": name, "code": key, "windowsVirtualKeyCode": code });
            if kind == "keyDown" && !text.is_empty() {
                e["text"] = text.into();
            }
            self.call("Input.dispatchKeyEvent", e)?;
        }
        Ok(())
    }

    /// Waits until the page has loaded, and a little longer for what it does then.
    fn settle(&mut self, go_on: &dyn Fn() -> bool) -> Result<()> {
        let until = Instant::now() + STEP;
        std::thread::sleep(Duration::from_millis(150));
        // While it changes pages, nobody answers.
        while self.said("quiet", &json!([])).unwrap_or(Value::Null) != json!(true) && Instant::now() < until {
            if !go_on() {
                return Err(Trouble::Stopped);
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        Ok(())
    }
    fn page(&mut self) -> Result<String> {
        let p = self.said("look", &json!([THINGS, TEXT]))?;
        let of = |k: &str| p[k].as_str().unwrap_or_default().to_owned();
        let mut out = format!("{}\n{}\n", of("title"), of("address"));
        let things = p["things"].as_array().cloned().unwrap_or_default();
        if !things.is_empty() {
            out += "\nWhat can be used here:\n";
        }
        for (n, t) in things.iter().enumerate() {
            let _ = writeln!(out, "[{}] {}", n + 1, t.as_str().unwrap_or_default());
        }
        if let Some(more) = p["more"].as_u64().filter(|m| *m > 0) {
            let _ = writeln!(out, "({more} more)");
        }
        let _ = write!(out, "\nText:\n{}", of("text"));
        Ok(out)
    }
    fn picture(&mut self) -> Result<Option<Picture>> {
        let shot = self.call("Page.captureScreenshot", json!({ "format": "jpeg", "quality": 70 }))?;
        let data = shot["data"].as_str().unwrap_or_default().to_owned();
        let fits = !data.is_empty() && data.len() <= PICTURE;
        Ok(fits.then(|| Picture { media: "image/jpeg".into(), data }))
    }

    /// Asks one of the functions of our script in the page.
    fn said(&mut self, name: &str, input: &Value) -> Result<Value> {
        let input: Vec<String> = input.as_array().into_iter().flatten().map(Value::to_string).collect();
        let text = format!("({SCRIPT})().{name}({})", input.join(","));
        let r = self.call("Runtime.evaluate", json!({ "expression": text, "returnByValue": true }))?;
        if r["exceptionDetails"].is_object() {
            return Err("The page changed meanwhile. Look again.".to_owned().into());
        }
        Ok(r["result"]["value"].clone())
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.asked += 1;
        let id = self.asked;
        let ask = json!({ "id": id, "method": method, "params": params }).to_string();
        let (line, errors) = (&mut self.line, &mut self.errors);
        let gone = || Trouble::Failed("The browser ended. It starts anew when you use it again.".into());
        self.runtime.block_on(async {
            let answer = async {
                line.send(Message::Text(ask.into())).await.map_err(|_| gone())?;
                loop {
                    let m = line.next().await.ok_or_else(gone)?.map_err(|_| gone())?;
                    let Message::Text(t) = m else { continue };
                    let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
                    if v["id"] == id {
                        return match v["error"]["message"].as_str() {
                            Some(why) => Err(Trouble::Failed(format!("The browser said: {why}."))),
                            None => Ok(v["result"].clone()),
                        };
                    }
                    if v["method"] == "Page.javascriptDialogOpening" {
                        // It would keep everything else waiting.
                        let p =
                            json!({ "id": 0, "method": "Page.handleJavaScriptDialog", "params": { "accept": true } });
                        line.send(Message::Text(p.to_string().into())).await.map_err(|_| gone())?;
                    }
                    if let Some(e) = reported(&v)
                        && errors.len() < 20
                    {
                        errors.push(e);
                    }
                }
            };
            tokio::time::timeout(STEP, answer).await.map_err(|_| Trouble::Failed("The page does not answer.".into()))?
        })
    }
}

/// What a person would see in the browser's console as an error, or in a box over the page.
fn reported(v: &Value) -> Option<String> {
    let p = &v["params"];
    let text = match v["method"].as_str()? {
        "Runtime.exceptionThrown" => {
            let d = &p["exceptionDetails"];
            d["exception"]["description"].as_str().or(d["text"].as_str())?
        }
        "Log.entryAdded" if p["entry"]["level"] == "error" => p["entry"]["text"].as_str()?,
        "Page.javascriptDialogOpening" => {
            return Some(format!("A box said \"{}\", and OK was pressed.", cut(p["message"].as_str()?, 300)));
        }
        _ => return None,
    };
    Some(cut(text.lines().next()?, 300))
}
fn cut(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

/// A line to the page that the browser opened when it started.
async fn open(folder: &File) -> Result<Socket> {
    let doing = "Talking to the browser";
    let connect = || UnixStream::connect(proxy::short(folder));
    let mut s = connect().await.while_(doing)?;
    let ask = format!("GET /json/list HTTP/1.1\r\nHost: localhost:{TOOLS}\r\nConnection: close\r\n\r\n");
    s.write_all(ask.as_bytes()).await.while_(doing)?;
    // It may keep the line open all the same, so this reads until the list is whole.
    let (mut all, mut part) = (Vec::new(), vec![0; 16 << 10]);
    let page = loop {
        let n = s.read(&mut part).await.while_(doing)?;
        all.extend_from_slice(&part[..n]);
        let text = String::from_utf8_lossy(&all);
        let list =
            text.split_once("\r\n\r\n").and_then(|(_, body)| serde_json::from_str::<Vec<Value>>(body.trim()).ok());
        if let Some(l) = list {
            break l.into_iter().find(|p| p["type"] == "page").and_then(|p| p["id"].as_str().map(str::to_owned));
        }
        if n == 0 || all.len() > 1 << 20 {
            break None;
        }
    };
    let page = page.ok_or_else(|| Trouble::Failed("The browser has no page.".into()))?;
    let address = format!("ws://localhost:{TOOLS}/devtools/page/{page}");
    let request = address.into_client_request().map_err(|e| Trouble::Failed(e.to_string()))?;
    let s = connect().await.while_(doing)?;
    let (line, _) = tokio_tungstenite::client_async(request, s)
        .await
        .map_err(|e| Trouble::Failed(format!("{doing} failed: {e}")))?;
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_page_reports_is_told_in_short() {
        let e = json!({ "method": "Runtime.exceptionThrown", "params": { "exceptionDetails": {
            "text": "Uncaught", "exception": { "description": "TypeError: x is not a function\n    at main" } } } });
        assert_eq!(reported(&e).unwrap(), "TypeError: x is not a function");
        let e = json!({ "method": "Log.entryAdded", "params": { "entry": { "level": "warning", "text": "old" } } });
        assert_eq!(reported(&e), None);
        let e = json!({ "method": "Page.javascriptDialogOpening", "params": { "message": "Sure?" } });
        assert_eq!(reported(&e).unwrap(), "A box said \"Sure?\", and OK was pressed.");
    }
}
