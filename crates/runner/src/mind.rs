//! Where an agent program in a step finds its model (FAC-39): at the step's own way out, as if that were the
//! provider. Each request goes to the server, which holds the key, decides the model and counts the cost.
//! Answers come from there in one piece. A program that asked for a stream gets the same as one.

use crate::client::{Server, call};
use crate::{Result, Trouble};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{Scope, sleep};
use std::time::{Duration, Instant};
use workflows::engine::Attempt;

/// The largest request that is read.
const LARGEST: usize = 20 << 20;
/// After this long, a program that asked for a stream is told that something is still coming.
const QUIET: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, Deserialize)]
pub struct Failed {
    pub why: String,
    pub again: bool,
}
type Said = std::result::Result<Value, Failed>;
/// What a program asks, and where to say what came of it.
pub type Asked = (Value, Sender<Said>);

/// Asks the server for all that programs in this step ask, until nobody can any more.
pub fn serve<'s, 'e: 's>(
    scope: &'s Scope<'s, 'e>,
    asked: Receiver<Asked>,
    s: &'e dyn Server,
    a: &'e Attempt,
    go_on: &'e (dyn Fn() -> bool + Sync),
) {
    for (body, answer) in asked {
        scope.spawn(move || {
            let said = ask(s, a, body, go_on).unwrap_or_else(|t| {
                let why = match t {
                    Trouble::Failed(why) | Trouble::Command(why) => why,
                    Trouble::Stopped => "The step was stopped.".into(),
                };
                Err(Failed { why, again: false })
            });
            let _ = answer.send(said);
        });
    }
}
#[derive(Deserialize)]
struct Number {
    number: u64,
}
#[derive(Deserialize)]
struct Heard {
    answer: Option<Value>,
    failed: Option<Failed>,
}
fn ask(s: &dyn Server, a: &Attempt, body: Value, go_on: &dyn Fn() -> bool) -> Result<Said> {
    let Number { number } = call(s, "machines.think", &json!({ "attempt": a, "body": body }), go_on)?;
    let since = Instant::now();
    loop {
        if !go_on() {
            return Err(Trouble::Stopped);
        }
        let h: Heard = call(s, "machines.thought", &json!({ "attempt": a, "number": number }), go_on)?;
        match h {
            Heard { answer: Some(a), .. } => return Ok(Ok(a)),
            Heard { failed: Some(f), .. } => return Ok(Err(f)),
            // One that waits until a person gives it more can wait for hours.
            _ => sleep(Duration::from_millis(if since.elapsed() < Duration::from_secs(120) { 300 } else { 2000 })),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Speaks {
    Claude,
    Compatible,
}
/// Answers one request that was made to the way out itself. `head` is the lines after the first.
pub fn one(
    from: &mut (impl Read + Write),
    method: &str,
    path: &str,
    head: &[&str],
    asks: &Sender<Asked>,
) -> io::Result<()> {
    let path = path.split('?').next().unwrap_or_default();
    let speaks = if path.ends_with("/chat/completions") { Speaks::Compatible } else { Speaks::Claude };
    let counts = path.ends_with("/messages/count_tokens");
    if method != "POST" || !(speaks == Speaks::Compatible || counts || path.ends_with("/messages")) {
        return reply(from, "404 Not Found", &wrong(speaks, "not_found_error", "There is nothing here but the model."));
    }
    let Some(bytes) = body(from, head)? else {
        return reply(from, "413 Payload Too Large", &wrong(speaks, "request_too_large", "This request is too large."));
    };
    let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
        return reply(from, "400 Bad Request", &wrong(speaks, "invalid_request_error", "This is not JSON."));
    };
    if counts {
        // A guess. Nothing is decided by it here, and asking the provider would be one more request.
        return reply(from, "200 OK", &json!({ "input_tokens": bytes.len() / 4 }));
    }
    let stream = body["stream"] == true;
    let (answer, said) = channel();
    let gone = || Failed { why: "The step has ended.".into(), again: false };
    if asks.send((body, answer)).is_err() {
        return failed(from, speaks, &gone());
    }
    let mut begun = false;
    let said = loop {
        match said.recv_timeout(if stream { QUIET } else { Duration::from_secs(3600) }) {
            Ok(s) => break s,
            Err(RecvTimeoutError::Disconnected) => break Err(gone()),
            Err(RecvTimeoutError::Timeout) if stream => {
                if !begun {
                    from.write_all(STREAM.as_bytes())?;
                    begun = true;
                }
                // Fails once the program has gone away.
                from.write_all(if speaks == Speaks::Claude {
                    b"event: ping\ndata: {\"type\":\"ping\"}\n\n"
                } else {
                    b": waiting\n\n"
                })?;
                from.flush()?;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    };
    match said {
        Err(f) if begun => {
            let e = wrong(speaks, if f.again { "overloaded_error" } else { "invalid_request_error" }, &f.why);
            write!(from, "event: error\ndata: {e}\n\n")
        }
        Err(f) => failed(from, speaks, &f),
        Ok(a) if stream => {
            if !begun {
                from.write_all(STREAM.as_bytes())?;
            }
            let all = if speaks == Speaks::Claude { claude(&a) } else { compatible(&a) };
            from.write_all(all.as_bytes())
        }
        Ok(a) => reply(from, "200 OK", &a),
    }
}
const STREAM: &str =
    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n";

fn failed(to: &mut impl Write, speaks: Speaks, f: &Failed) -> io::Result<()> {
    let (status, kind) = if f.again {
        ("503 Service Unavailable", "overloaded_error")
    } else {
        ("400 Bad Request", "invalid_request_error")
    };
    reply(to, status, &wrong(speaks, kind, &f.why))
}
fn wrong(speaks: Speaks, kind: &str, why: &str) -> Value {
    match speaks {
        Speaks::Claude => json!({ "type": "error", "error": { "type": kind, "message": why } }),
        Speaks::Compatible => json!({ "error": { "type": kind, "message": why } }),
    }
}
fn reply(to: &mut impl Write, status: &str, what: &Value) -> io::Result<()> {
    let text = what.to_string();
    write!(
        to,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )
}
/// All of a request's body, or nothing if it is too large.
fn body(from: &mut (impl Read + Write), head: &[&str]) -> io::Result<Option<Vec<u8>>> {
    let field = |name: &str| {
        let is = |l: &&&str| l.split_once(':').is_some_and(|(k, _)| k.eq_ignore_ascii_case(name));
        head.iter().find(is).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim().to_ascii_lowercase())
    };
    if field("expect").is_some() {
        from.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
    }
    let mut all = Vec::new();
    if field("transfer-encoding").is_some_and(|t| t.contains("chunked")) {
        loop {
            let size = line(from)?;
            let size = usize::from_str_radix(size.split(';').next().unwrap_or_default().trim(), 16);
            let size = size.map_err(io::Error::other)?;
            if size > LARGEST || all.len() + size > LARGEST {
                return Ok(None);
            }
            from.take(size as u64).read_to_end(&mut all)?;
            line(from)?;
            if size == 0 {
                return Ok(Some(all));
            }
        }
    }
    let size: usize = field("content-length").and_then(|n| n.parse().ok()).unwrap_or(0);
    if size > LARGEST {
        return Ok(None);
    }
    from.take(size as u64).read_to_end(&mut all)?;
    if all.len() < size { Err(io::ErrorKind::UnexpectedEof.into()) } else { Ok(Some(all)) }
}
fn line(from: &mut impl Read) -> io::Result<String> {
    let mut all = Vec::new();
    let mut one = [0];
    while !all.ends_with(b"\r\n") {
        if all.len() > 1024 {
            return Err(io::Error::other("a line of the request is too long"));
        }
        from.read_exact(&mut one)?;
        all.push(one[0]);
    }
    Ok(String::from_utf8_lossy(&all).trim_end().to_owned())
}

/// A whole message as the events that would have brought it.
fn claude(m: &Value) -> String {
    let mut out = String::new();
    let mut say = |e: Value| out += &format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap_or_default());
    let mut start = m.clone();
    (start["content"], start["stop_reason"], start["stop_sequence"]) = (json!([]), Value::Null, Value::Null);
    say(json!({ "type": "message_start", "message": start }));
    for (n, b) in m["content"].as_array().into_iter().flatten().enumerate() {
        let mut first = b.clone();
        let mut parts = Vec::new();
        match b["type"].as_str() {
            Some("text") => {
                first["text"] = json!("");
                parts.push(json!({ "type": "text_delta", "text": b["text"] }));
            }
            Some("thinking") => {
                (first["thinking"], first["signature"]) = (json!(""), json!(""));
                parts.push(json!({ "type": "thinking_delta", "thinking": b["thinking"] }));
                parts.push(json!({ "type": "signature_delta", "signature": b["signature"] }));
            }
            Some("tool_use") => {
                first["input"] = json!({});
                parts.push(json!({ "type": "input_json_delta", "partial_json": b["input"].to_string() }));
            }
            // Whatever else there is comes whole.
            _ => {}
        }
        say(json!({ "type": "content_block_start", "index": n, "content_block": first }));
        for delta in parts {
            say(json!({ "type": "content_block_delta", "index": n, "delta": delta }));
        }
        say(json!({ "type": "content_block_stop", "index": n }));
    }
    let delta = json!({ "stop_reason": m["stop_reason"], "stop_sequence": m["stop_sequence"] });
    say(json!({ "type": "message_delta", "delta": delta, "usage": m["usage"] }));
    say(json!({ "type": "message_stop" }));
    out
}
fn compatible(m: &Value) -> String {
    let choice = &m["choices"][0];
    let mut delta = choice["message"].clone();
    if let Some(calls) = delta["tool_calls"].as_array_mut() {
        for (n, c) in calls.iter_mut().enumerate() {
            c["index"] = json!(n);
        }
    }
    let part = |choices: Value, usage: &Value| {
        let c = json!({ "id": m["id"], "object": "chat.completion.chunk", "created": m["created"], "model": m["model"], "choices": choices, "usage": usage });
        format!("data: {c}\n\n")
    };
    part(json!([{ "index": 0, "delta": delta, "finish_reason": null }]), &Value::Null)
        + &part(json!([{ "index": 0, "delta": {}, "finish_reason": choice["finish_reason"] }]), &Value::Null)
        + &part(json!([]), &m["usage"])
        + "data: [DONE]\n\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Both(io::Cursor<Vec<u8>>, Vec<u8>);
    impl Read for Both {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.0.read(b)
        }
    }
    impl Write for Both {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.1.write(b)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    fn asked(path: &str, head: &[&str], body: &str, says: Said) -> (Option<Value>, String) {
        let (asks, heard) = channel::<Asked>();
        let mut both = Both(io::Cursor::new(body.as_bytes().to_vec()), Vec::new());
        let got = std::thread::scope(|s| {
            let got = s.spawn(move || {
                heard.recv().ok().map(|(b, a)| {
                    a.send(says).unwrap();
                    b
                })
            });
            one(&mut both, "POST", path, head, &asks).unwrap();
            drop(asks);
            got.join().unwrap()
        });
        (got, String::from_utf8(both.1).unwrap())
    }

    #[test]
    fn a_program_hears_a_whole_answer_as_the_stream_it_asked_for() {
        let answer = json!({
            "id": "m", "type": "message", "role": "assistant", "model": "x", "stop_reason": "tool_use", "stop_sequence": null,
            "content": [{ "type": "text", "text": "Look." }, { "type": "tool_use", "id": "t", "name": "run", "input": { "a": 1 } }],
            "usage": { "input_tokens": 1, "output_tokens": 2 },
        });
        let ask = json!({ "stream": true, "messages": [] }).to_string();
        let chunked = format!("{:x}\r\n{ask}\r\n0\r\n\r\n", ask.len());
        let (got, said) =
            asked("/v1/messages?beta=true", &["Transfer-Encoding: chunked"], &chunked, Ok(answer.clone()));
        assert_eq!(got.unwrap()["stream"], true);
        let events: Vec<Value> =
            said.lines().filter_map(|l| l.strip_prefix("data: ")).map(|d| serde_json::from_str(d).unwrap()).collect();
        let kinds: Vec<&str> = events.iter().map(|e| e["type"].as_str().unwrap()).collect();
        assert_eq!(
            kinds,
            [
                "message_start",
                "content_block_start",
                "content_block_delta",
                "content_block_stop",
                "content_block_start",
                "content_block_delta",
                "content_block_stop",
                "message_delta",
                "message_stop",
            ]
        );
        assert_eq!(events[5]["delta"]["partial_json"], "{\"a\":1}");
        assert_eq!(events[7]["delta"]["stop_reason"], "tool_use");

        let ask = "{}";
        let (_, whole) = asked("/v1/messages", &["content-length: 2"], ask, Ok(answer));
        assert!(whole.starts_with("HTTP/1.1 200 OK") && whole.contains("\"Look.\""), "{whole}");
    }
    #[test]
    fn a_refusal_reaches_the_program_and_nothing_else_is_there() {
        let no = Err(Failed { why: "A budget cannot cover this.".into(), again: false });
        let (_, said) = asked("/v1/chat/completions", &["content-length: 2"], "{}", no);
        assert!(said.starts_with("HTTP/1.1 400") && said.contains("A budget"), "{said}");
        let (got, said) = asked("/v1/files", &["content-length: 2"], "{}", Ok(json!({})));
        assert!(got.is_none() && said.starts_with("HTTP/1.1 404"), "{said}");
    }
}
