//! Does what an agent wants done, one thing after another, in one container that lives as long as
//! the agent works (FAC-3, FAC-15).
//!
//! In the container, a small shell script waits for commands and starts each as a process of its
//! own, so that a server can go on running while the agent does something else. Files are read and
//! written from outside, without following links that the step may have made.

use crate::boxed::Containers;
use crate::browser::Browser;
use crate::client::call;
use crate::door::{Open, Terminal};
use crate::image::Image;
use crate::job::Step;
use crate::limits::Group;
use crate::log::Written;
use crate::programs::{OURS, Running, WORK};
use crate::proxy::PORT;
use crate::sandbox::{At, Pod, Program};
use crate::{Result, Trouble, While, folder};
use base64::Engine as _;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use workflows::hands::{Browsing, Came, DidOut, NextOut, Numbered, PICTURE, Picture, What};
use workflows::hide::Hider;

/// Reads the numbers of commands and starts each, or ends the processes it is given.
const LOOP: &str = r#"exec 3<>/.step/next
while read -r what rest <&3; do
  case $what in
    do) (
      cd /work
      if command -v bash >/dev/null 2>&1; then bash -o pipefail "/.step/do/$rest"; else sh "/.step/do/$rest"; fi \
        </dev/null >"/.step/said/$rest" 2>&1 3>&-
      echo $? >"/.step/ended/$rest.new" && mv "/.step/ended/$rest.new" "/.step/ended/$rest"
    ) & ;;
    end) kill -9 $rest 2>/dev/null ;;
  esac
done
"#;
/// The most text of one answer. The rest of what a command wrote stays in its file.
const SHOWN: usize = 28_000;
/// A command that writes more than this is ended, before it fills the disk.
const WRITTEN: u64 = 200 << 20;
/// The largest file that is read as text.
const FILE: u64 = 20 << 20;
/// Setting up an environment is held to the step's own time limit, which ends it sooner.
const HOUR: u64 = 3600;
/// How many lines of a file, or places where a text is, are shown at once.
const LINES: usize = 2000;
const PLACES: usize = 200;

pub struct Hands<'a> {
    pub step: &'a Step<'a>,
    pub c: &'a Containers,
    pub pod: &'a Pod,
    pub room: &'a Path,
    pub visit: RefCell<Visiting>,
    pub browser: RefCell<Option<Browser>>,
    /// For how long in all it held still, which does not count for how long a command may take.
    pub stood: Cell<Duration>,
}
/// Everything in a step goes on when this is dropped, however that comes. What does not go on cannot be ended.
struct Still<'a>(&'a Group);
impl Still<'_> {
    fn new(group: &Group) -> Result<Still<'_>> {
        group.hold_still(true).while_("Holding the machine still")?;
        Ok(Still(group))
    }
}
impl Drop for Still<'_> {
    fn drop(&mut self) {
        if let Err(e) = self.0.hold_still(false) {
            eprintln!("Cannot let a step go on: {e}");
        }
    }
}
/// How often it is asked while a command runs whether somebody wants to be at the machine.
const LOOK: Duration = Duration::from_secs(2);
/// A person at the machine while the agent waits (FAC-7). What they start is ended when they go.
#[derive(Default)]
pub struct Visiting {
    here: Option<Visit>,
    /// How many shells were started for people.
    count: u64,
    looked: Option<Instant>,
}
struct Visit {
    open: Open,
    shell: Running,
    reader: JoinHandle<()>,
    since: Instant,
}
impl Visit {
    /// Nobody new gets in, and then what they started is ended.
    fn end(self) {
        drop(self.open);
        drop(self.shell);
        let _ = self.reader.join();
    }
}
/// What a person's shell is started with.
struct Inside<'a> {
    image: &'a Image,
    env: Vec<(String, String)>,
    folders: Vec<(PathBuf, String)>,
}

/// What commands are told to, and the container that they run in.
pub struct AtWork<'a> {
    tell: File,
    inside: Running,
    theirs: Inside<'a>,
}
/// What came of looking whether anything is wanted.
pub enum Next {
    Did,
    Nothing,
    /// The agent is done.
    Done,
}

impl Hands<'_> {
    /// Works for the agent until it is done.
    pub fn work(&self, image: &Image, env: Vec<(String, String)>, folders: Vec<(PathBuf, String)>) -> Result<()> {
        let mut at_work = self.begin(image, env, folders)?;
        if self.set_up(&mut at_work)?.is_some_and(|done| done.failed) {
            return Err(Trouble::Failed("Setting up the environment failed. Its last lines say why.".into()));
        }
        self.step.note("The machine is ready for the agent");
        let mut idle = Instant::now();
        loop {
            match self.next(&mut at_work, "")? {
                Next::Done => return Ok(()),
                Next::Did => idle = Instant::now(),
                Next::Nothing => self.wait(idle),
            }
        }
    }
    /// An agent mostly thinks for some seconds, and sometimes for minutes.
    pub fn wait(&self, idle: Instant) {
        let pause = if idle.elapsed() < Duration::from_secs(20) { 150 } else { 600 };
        std::thread::sleep(Duration::from_millis(pause));
    }
    /// Starts what waits for commands in the container.
    pub fn begin<'i>(
        &self,
        image: &'i Image,
        env: Vec<(String, String)>,
        folders: Vec<(PathBuf, String)>,
    ) -> Result<AtWork<'i>> {
        let doing = "Preparing the agent's machine";
        let ours = self.room.join("ours");
        let root = self.step.here.users.root();
        fs::write(ours.join("loop"), LOOP).while_(doing)?;
        for d in ["do", "said", "ended"] {
            folder::make(&ours, d, root).while_(doing)?;
        }
        let next = ours.join("next");
        let made = Command::new("mkfifo").arg("--").arg(&next).status().while_(doing)?;
        if !made.success() {
            return Err(Trouble::Failed(format!("{doing} failed: mkfifo does not work here.")));
        }
        folder::own(&next, root).while_(doing)?;
        // Opened before anything in the container can put something else in its place, and both ways,
        // so that this never waits for the other side.
        let tell = OpenOptions::new().read(true).write(true).open(&next).while_(doing)?;
        let output = File::create(self.room.join("loop")).while_(doing)?;
        let command = vec!["sh".into(), format!("{OURS}/loop")];
        let theirs = self.for_people(image, &env, &folders)?;
        let inside = self.pod.start(
            "agent",
            image,
            &Program { command, at: WORK.into(), env, folders, output: At::File(&output) },
        )?;
        Ok(AtWork { tell, inside, theirs })
    }
    /// Gets the environment ready as the step says. The agent's own commands count from 1.
    pub fn set_up(&self, w: &mut AtWork) -> Result<Option<Came>> {
        let setup = self.step.w.setup.as_ref();
        setup.map(|s| self.run(w, 0, &format!("set -e\n{s}"), HOUR)).transpose()
    }
    /// Does the next thing that is wanted, if there is one. `before` is said ahead of what came of it.
    pub fn next(&self, w: &mut AtWork, before: &str) -> Result<Next> {
        if !(self.step.go_on)() {
            return Err(Trouble::Stopped);
        }
        if w.inside.ended() {
            let said = fs::read_to_string(self.room.join("loop")).unwrap_or_default();
            let said = said.lines().last().unwrap_or("the image may have no shell");
            return Err(Trouble::Failed(format!("The agent's machine ended by itself: {said}.")));
        }
        let next = self.look(&w.theirs)?;
        if next.done {
            return Ok(Next::Done);
        }
        let Some(Numbered { number, what }) = next.errand else { return Ok(Next::Nothing) };
        let came = match self.errand(w, number, &what) {
            Ok(c) => c,
            Err(Trouble::Stopped) => return Err(Trouble::Stopped),
            Err(Trouble::Failed(text) | Trouble::Command(text)) => Came { text, failed: true, picture: None },
        };
        let text = Hider::text(&self.step.hide(), &format!("{before}{}", came.text))?;
        let input = json!({
            "attempt": self.step.w.attempt, "number": number, "text": text, "failed": came.failed,
            "picture": came.picture,
        });
        call::<DidOut>(self.step.s, "machines.errand_done", &input, self.step.go_on).map_err(|_| Trouble::Stopped)?;
        Ok(Next::Did)
    }

    /// Asks what is wanted next, and lets a person in or out.
    fn look(&self, theirs: &Inside) -> Result<NextOut> {
        let asked = json!({ "attempt": self.step.w.attempt });
        // Refused only when the step is no longer this machine's.
        let next: NextOut =
            call(self.step.s, "machines.errand", &asked, self.step.go_on).map_err(|_| Trouble::Stopped)?;
        if next.still {
            return self.hold_still(theirs);
        }
        let mut v = self.visit.borrow_mut();
        v.looked = Some(Instant::now());
        if !next.taken {
            if let Some(gone) = v.here.take() {
                gone.end();
                self.step.note("The machine is the agent's again");
            }
        } else if v.here.as_mut().is_none_or(|h| h.shell.ended() && h.since.elapsed() > LOOK) {
            // Whoever leaves the shell gets a new one, until they hand the machine back.
            if let Some(left) = v.here.take() {
                left.end();
            }
            v.count += 1;
            v.here = Some(self.let_in(theirs, v.count)?);
        }
        Ok(next)
    }
    /// Its run is paused. Nothing on the machine goes on until that is over, or until a person wants to be there.
    fn hold_still(&self, theirs: &Inside) -> Result<NextOut> {
        if let Some(gone) = self.visit.borrow_mut().here.take() {
            gone.end();
        }
        let since = Instant::now();
        let held = Still::new(&self.pod.group)?;
        self.step.note("The run is paused. This machine holds still, with everything on it");
        let asked = json!({ "attempt": self.step.w.attempt });
        let next = loop {
            std::thread::sleep(LOOK);
            match call::<NextOut>(self.step.s, "machines.errand", &asked, self.step.go_on) {
                Ok(next) if !next.still => break next,
                Ok(_) if (self.step.go_on)() => {}
                _ => {
                    // Nothing goes on for even a moment.
                    self.pod.group.end();
                    return Err(Trouble::Stopped);
                }
            }
        };
        drop(held);
        self.stood.set(self.stood.get() + since.elapsed());
        self.step.note("The machine goes on");
        if next.taken { self.look(theirs) } else { Ok(next) }
    }
    /// The agent's files and network, and nothing that lets anyone act as the agent.
    fn for_people<'i>(
        &self,
        image: &'i Image,
        env: &[(String, String)],
        folders: &[(PathBuf, String)],
    ) -> Result<Inside<'i>> {
        let doing = "Preparing the agent's machine";
        let hide = self.step.hide();
        let secret = |k: &str, v: &str| {
            k == "FORGE_TOKEN" || k.starts_with("GIT_") || hide.iter().any(|h| !h.is_empty() && v.contains(h))
        };
        let mut env: Vec<_> = env.iter().filter(|(k, v)| !secret(k, v)).cloned().collect();
        env.push(("TERM".into(), "xterm-256color".into()));
        // Of Plumbline's own files only this one is for them. The others can hold the agent's access, or proofs
        // of who the step is.
        let ours = folder::make(self.room, "theirs", self.step.here.users.root()).while_(doing)?;
        let ca = self.room.join("ours/ca.pem");
        if ca.exists() {
            fs::copy(&ca, ours.join("ca.pem")).while_(doing)?;
        }
        let mut folders: Vec<_> = folders.iter().filter(|(_, to)| !to.starts_with(OURS)).cloned().collect();
        folders.push((ours, OURS.to_owned()));
        Ok(Inside { image, env, folders })
    }
    fn let_in(&self, i: &Inside, count: u64) -> Result<Visit> {
        let doing = "Letting someone in";
        let here = self.step.here;
        self.step.note("Someone took over the machine");
        let shell = "echo \"You are on the agent's machine, in its folder. The agent waits until you hand it back.\"; \
                     if command -v bash >/dev/null 2>&1; then exec bash; fi; exec sh";
        let (terminal, theirs) = Terminal::new(self.step.signs.clone())?;
        folder::own_open(&theirs, here.users.root()).while_(doing)?;
        let p = Program {
            command: vec!["sh".into(), "-c".into(), shell.into()],
            at: WORK.into(),
            env: i.env.clone(),
            folders: i.folders.clone(),
            output: At::Terminal(&theirs, &self.c.program),
        };
        let shell = self.pod.start(&format!("person-{count}"), i.image, &p)?;
        drop(theirs);
        let reader = std::thread::spawn(terminal.show(Some(&self.step.log))?);
        let open = terminal.open(self.step.s, &self.step.w.attempt, None, self.step.go_on)?;
        Ok(Visit { open, shell, reader, since: Instant::now() })
    }

    fn errand(&self, w: &mut AtWork, number: u64, what: &What) -> Result<Came> {
        let work = self.room.join("work");
        let good = |text: String| Ok(Came { text, failed: false, picture: None });
        match what {
            What::Run { command, seconds } => self.run(w, number, command, *seconds),
            What::Read { path, from, lines } => read(&work, path, *from, *lines),
            What::Search { text, files } => good(search(&work, text, files)?),
            What::Write { path, text } => {
                let new = self.write(&work, path, text.as_bytes())?;
                self.step.note(&format!("{} {path}", if new { "Made" } else { "Changed" }));
                good(format!("{} {path}, {} lines.", if new { "Made" } else { "Replaced" }, text.lines().count()))
            }
            What::Browse { steps, save } => {
                let came = self.browse(steps)?;
                if let (Some(path), Some(p)) = (save, &came.picture) {
                    let bytes = base64::engine::general_purpose::STANDARD.decode(&p.data);
                    let bytes = bytes.map_err(|_| Trouble::Failed("The browser made no usable picture.".into()))?;
                    self.write(&work, path, &bytes)?;
                    self.step.note(&format!("Kept a picture of the page in {path}"));
                }
                Ok(came)
            }
            What::Program { command, task, system, model, seconds } => {
                let ours = self.room.join("ours");
                for (name, text) in [("task", task), ("system", system)] {
                    let at = folder::inside(&ours, name).while_("Writing the task")?;
                    fs::write(at, text).while_("Writing the task")?;
                }
                // Its model is at the step's own way out, and needs no key there. An answer can wait for hours
                // until a person gives the agent more, and Claude Code would give up after ten minutes.
                let way = format!("http://127.0.0.1:{PORT}");
                let start = format!(
                    "export TASK_FILE={OURS}/task SYSTEM_FILE={OURS}/system MCP_FILE={OURS}/mcp.json MODEL='{}'\n\
                     export MODEL_URL={way} ANTHROPIC_BASE_URL={way} OPENAI_BASE_URL={way}/v1\n\
                     export ANTHROPIC_API_KEY=none OPENAI_API_KEY=none IS_SANDBOX=1 DISABLE_AUTOUPDATER=1\n\
                     export API_TIMEOUT_MS=10800000\n\
                     (umask 077; printf '{{\"mcpServers\":{{\"plumbline\":{{\"type\":\"http\",\"url\":\"%s\",\"headers\":{{\"Authorization\":\"Bearer %s\"}}}}}}}}' \
                     \"$FORGE_URL/mcp/$FORGE_ORG\" \"$FORGE_TOKEN\" >\"$MCP_FILE\")\n{command}",
                    model.replace('\'', ""),
                );
                self.run(w, number, &start, *seconds)
            }
            What::Edit { path, old, new, all } => {
                let was = text_of(&work, path)?;
                let count = if old.is_empty() { 0 } else { was.matches(old.as_str()).count() };
                match count {
                    0 => return Err(format!("{path} does not contain this text. Read it again.").into()),
                    2.. if !all => {
                        return Err(format!(
                            "{path} contains this text {count} times. Give more of what is around it, or set all."
                        )
                        .into());
                    }
                    _ => {}
                }
                self.write(&work, path, was.replace(old.as_str(), new).as_bytes())?;
                self.step.note(&format!("Changed {path}"));
                good(format!("Changed {path} in {count} {}.", if count == 1 { "place" } else { "places" }))
            }
        }
    }

    /// The browser starts when it is first used, and anew if it ended. What it keeps, such as being signed
    /// in somewhere, lasts as long as it does.
    fn browse(&self, steps: &[Browsing]) -> Result<Came> {
        for s in steps {
            self.step.note(&format!("Browser: {:?} {}", s.act, s.on).to_lowercase().replacen('b', "B", 1));
        }
        let mut b = self.browser.borrow_mut();
        if b.as_mut().is_none_or(Browser::ended) {
            *b = None;
            let image = self.c.images.get(&self.c.browser, self.step.go_on)?;
            self.step.note(&format!("Image {}, {}", self.c.browser, image.digest));
            *b = Some(Browser::start(self.pod, &image, self.room, &self.c.program, self.step.go_on)?);
        }
        match b.as_mut() {
            Some(b) => b.browse(steps, self.step.go_on),
            None => Err(Trouble::Failed("The browser did not start.".into())),
        }
    }

    /// Whether the file is new.
    fn write(&self, work: &Path, path: &str, text: &[u8]) -> Result<bool> {
        let doing = format!("Writing {path}");
        let root = self.step.here.users.root();
        let name = local(path)?;
        if let Some((above, _)) = name.rsplit_once('/') {
            folder::make(work, above, root).while_(&doing)?;
        }
        let at = folder::inside(work, name).while_(&doing)?;
        let new = !at.exists();
        let mut f = folder::write(&at).while_(&doing)?;
        f.write_all(text).while_(&doing)?;
        if new {
            folder::own(&at, root).while_(&doing)?;
        }
        Ok(new)
    }

    fn run(&self, w: &mut AtWork, number: u64, command: &str, seconds: u64) -> Result<Came> {
        let AtWork { tell, inside, theirs } = w;
        let doing = "Starting the command";
        let ours = self.room.join("ours");
        // A number that was used before on this machine would find what that one left.
        fs::write(folder::inside(&ours, &format!("do/{number}")).while_(doing)?, command).while_(doing)?;
        self.step.note(&format!("$ {}", command.trim().replace('\n', "\n  ")));
        writeln!(tell, "do {number}").while_(doing)?;
        let (said, ended) = (format!("said/{number}"), format!("ended/{number}"));
        let (until, stood) = (Instant::now() + Duration::from_secs(seconds), self.stood.get());
        let (mut shown, mut pause) = (0, Duration::from_millis(10));
        let mut stopped = None;
        let code = loop {
            let code = folder::inside(&ours, &ended).ok().and_then(|p| read_all(&p, 100).ok());
            self.show(&ours, &said, &mut shown);
            if let Some(c) = code {
                break String::from_utf8_lossy(&c).trim().to_owned();
            }
            if !(self.step.go_on)() {
                return Err(Trouble::Stopped);
            }
            if inside.ended() {
                return Err("The machine ended while this ran.".to_owned().into());
            }
            // Someone may want to be here before this has ended.
            if self.visit.borrow().looked.is_none_or(|l| l.elapsed() > LOOK) {
                self.look(theirs)?;
            }
            if self.step.w.door.as_ref().is_some_and(|d| d.agent) && self.step.signs.has_to_close() {
                return Err("The workbench was closed while this ran.".to_owned().into());
            }
            self.step.signs.is_used();
            let why = if Instant::now() > until + self.stood.get().saturating_sub(stood) {
                Some(format!(
                    "It still ran after {seconds} seconds and was ended. Start what goes on running with & at the end, and its output sent to a file."
                ))
            } else if shown > WRITTEN {
                Some("It wrote more than 200 MB and was ended.".to_owned())
            } else {
                None
            };
            if let Some(why) = why {
                end(inside, number, tell).while_("Ending the command")?;
                // When it cannot be ended, it is left alone.
                if stopped.is_some() {
                    break String::new();
                }
                stopped = Some(why);
                std::thread::sleep(Duration::from_millis(300));
            }
            std::thread::sleep(pause);
            pause = (pause * 2).min(Duration::from_millis(200));
        };
        let at = folder::inside(&ours, &said).while_("Reading what it wrote")?;
        let mut text = ends(&at, &format!("{OURS}/{said}")).while_("Reading what it wrote")?;
        if text.trim().is_empty() {
            text = "(It wrote nothing.)".into();
        }
        let failed = stopped.is_some() || code != "0";
        if let Some(why) = stopped {
            let _ = write!(text, "\n({why})");
        } else if code != "0" {
            let _ = write!(text, "\n(It ended with code {code}.)");
        }
        if failed && self.pod.group.ran_out() {
            text += "\n(Something on this machine was ended because the memory was used up.)";
        }
        Ok(Came { text, failed, picture: None })
    }
    /// Puts what a command wrote since the last time into the step's log.
    fn show(&self, ours: &Path, said: &str, shown: &mut u64) {
        let Ok(at) = folder::inside(ours, said) else { return };
        let Ok(mut f) = folder::open(&at) else { return };
        if f.seek(SeekFrom::Start(*shown)).is_err() {
            return;
        }
        let mut new = Vec::new();
        if f.take(4 << 20).read_to_end(&mut new).is_ok() && !new.is_empty() {
            *shown += new.len() as u64;
            let _ = self.step.log.send(Written::Bytes(new));
        }
    }
}

/// Where a path is, seen from the step's folder.
fn local(path: &str) -> Result<&str> {
    let p = path.strip_prefix(WORK).filter(|r| r.is_empty() || r.starts_with('/')).unwrap_or(path);
    let name = p.trim_start_matches('/');
    if path.starts_with('/') && p == path {
        return Err(format!("Only files under {WORK} can be opened this way. Use a command for {path}.").into());
    }
    Ok(name.trim_end_matches('/'))
}
fn read_all(at: &Path, most: u64) -> io::Result<Vec<u8>> {
    let mut all = Vec::new();
    folder::open(at)?.take(most).read_to_end(&mut all)?;
    Ok(all)
}
fn text_of(work: &Path, path: &str) -> Result<String> {
    let doing = format!("Reading {path}");
    let bytes = read_all(&folder::inside(work, local(path)?).while_(&doing)?, FILE + 1).while_(&doing)?;
    if bytes.len() as u64 > FILE {
        return Err(format!("{path} is larger than 20 MB. Use a command to look at parts of it.").into());
    }
    String::from_utf8(bytes).map_err(|_| Trouble::Failed(format!("{path} is not text.")))
}

const PICTURES: [(&str, &[u8]); 4] = [
    ("image/png", b"\x89PNG\r\n\x1a\n"),
    ("image/jpeg", b"\xff\xd8\xff"),
    ("image/gif", b"GIF8"),
    ("image/webp", b"RIFF"),
];

fn read(work: &Path, path: &str, from: u64, lines: u64) -> Result<Came> {
    let doing = format!("Reading {path}");
    let at = folder::inside(work, local(path)?).while_(&doing)?;
    let good = |text: String| Ok(Came { text, failed: false, picture: None });
    if at.is_dir() {
        let mut names = Vec::new();
        for e in fs::read_dir(&at).while_(&doing)? {
            let e = e.while_(&doing)?;
            let end = if e.file_type().is_ok_and(|t| t.is_dir()) { "/" } else { "" };
            names.push(format!("{}{end}", e.file_name().to_string_lossy()));
        }
        names.sort();
        let more = names.len().saturating_sub(LINES);
        names.truncate(LINES);
        let mut text = if names.is_empty() { "(This folder is empty.)".into() } else { names.join("\n") };
        if more > 0 {
            let _ = write!(text, "\n({more} more)");
        }
        return good(text);
    }
    let head = read_all(&at, 16).while_(&doing)?;
    if let Some((media, _)) = PICTURES.iter().find(|(_, start)| head.starts_with(start)) {
        let bytes = read_all(&at, PICTURE as u64).while_(&doing)?;
        let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
        if data.len() > PICTURE {
            return Err(format!("{path} is too large to look at. Make it smaller first, under 3 MB.").into());
        }
        let picture = Some(Picture { media: (*media).into(), data });
        return Ok(Came { text: format!("{path}, {} KB", bytes.len().div_ceil(1024)), failed: false, picture });
    }
    let text = text_of(work, path)?;
    let all = text.lines().count();
    let first = usize::try_from(from.max(1)).unwrap_or(usize::MAX);
    let wanted = usize::try_from(lines).unwrap_or(usize::MAX).min(LINES);
    let (mut out, mut last) = (String::new(), first - 1);
    for l in text.lines().skip(first - 1).take(wanted) {
        if out.len() + l.len() > SHOWN && !out.is_empty() {
            break;
        }
        out += &cut(l, SHOWN);
        out.push('\n');
        last += 1;
    }
    if all == 0 {
        out = "(This file is empty.)".into();
    } else if first > all {
        out = format!("(It has only {all} lines.)");
    } else if first > 1 || last < all {
        let _ = write!(out, "(Lines {first} to {last} of {all}.)");
    }
    good(out)
}
fn cut(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.into();
    }
    let end = (0..=most).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
    format!("{} (cut)", &text[..end])
}

fn search(work: &Path, wanted: &str, files: &str) -> Result<String> {
    if wanted.is_empty() {
        return Err("Say what to search for.".to_owned().into());
    }
    let pattern = if files.is_empty() { "**" } else { local(files)? };
    let (mut out, mut count) = (String::new(), 0);
    for name in folder::find(work, pattern).while_("Searching")? {
        if name.starts_with(".git/") || name.contains("/.git/") || name.contains("node_modules/") {
            continue;
        }
        let Ok(at) = folder::inside(work, &name) else { continue };
        let Ok(bytes) = read_all(&at, 2 << 20) else { continue };
        let Ok(text) = String::from_utf8(bytes) else { continue };
        for (n, l) in (1..).zip(text.lines()) {
            if l.contains(wanted) {
                count += 1;
                if count <= PLACES && out.len() < SHOWN {
                    let _ = writeln!(out, "{name}:{n}: {}", cut(l.trim(), 300));
                }
            }
        }
    }
    let shown = out.lines().count();
    if count == 0 {
        out = "Nothing contains this text.".into();
    } else if count > shown {
        let _ = write!(out, "({} more places. Search for something longer, or in fewer files.)", count - shown);
    }
    Ok(out)
}

/// The beginning and the end of what a command wrote.
fn ends(at: &Path, name: &str) -> io::Result<String> {
    let mut f = folder::open(at)?;
    let size = f.metadata()?.len();
    let mut text = |from: u64, most: u64| {
        f.seek(SeekFrom::Start(from))?;
        let mut all = Vec::new();
        (&mut f).take(most).read_to_end(&mut all)?;
        io::Result::Ok(String::from_utf8_lossy(&all).into_owned())
    };
    let (whole, first) = (SHOWN as u64, SHOWN as u64 / 5);
    if size <= whole {
        return text(0, whole);
    }
    let last = whole - first;
    Ok(format!(
        "{}\n(Left out {} bytes here. All of it is in {name}.)\n{}",
        text(0, first)?,
        size - whole,
        text(size - last, last)?
    ))
}

/// Ends a command and everything it started. The container's own shell does it, so that nothing
/// outside can be hit by mistake.
fn end(inside: &Running, number: u64, tell: &mut File) -> io::Result<()> {
    let all = processes();
    let script = format!("{OURS}/do/{number}");
    let is_it = |p: u32| {
        fs::read(format!("/proc/{p}/cmdline")).is_ok_and(|c| c.split(|b| *b == 0).any(|a| a == script.as_bytes()))
    };
    let mut found: Vec<u32> = under(&all, inside.process()).into_iter().filter(|p| is_it(*p)).collect();
    let below: Vec<u32> = found.iter().flat_map(|p| under(&all, *p)).collect();
    found.extend(below);
    let names: Vec<String> = found.iter().filter_map(|p| all.get(p)).map(|(_, name)| name.clone()).collect();
    if names.is_empty() { Ok(()) } else { writeln!(tell, "end {}", names.join(" ")) }
}
/// Every process: its parent, and its number as the innermost container sees it.
fn processes() -> BTreeMap<u32, (u32, String)> {
    let Ok(all) = fs::read_dir("/proc") else { return BTreeMap::new() };
    let one = |name: String| {
        let id: u32 = name.parse().ok()?;
        let status = fs::read_to_string(format!("/proc/{id}/status")).ok()?;
        let line = |n: &str| status.lines().find_map(|l| l.strip_prefix(n)).map(str::trim);
        let inner = line("NSpid:")?.split_whitespace().last()?.to_owned();
        Some((id, (line("PPid:")?.parse().ok()?, inner)))
    };
    all.flatten().filter_map(|e| one(e.file_name().into_string().ok()?)).collect()
}
fn under(all: &BTreeMap<u32, (u32, String)>, top: u32) -> Vec<u32> {
    let mut found = vec![top];
    let mut at = 0;
    while let Some(p) = found.get(at).copied() {
        found.extend(all.iter().filter(|(id, (parent, _))| *parent == p && **id != p).map(|(id, _)| *id));
        at += 1;
    }
    found.remove(0);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let at = std::env::temp_dir().join(format!("hands-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(at.join("src")).unwrap();
        at
    }

    #[test]
    fn files_are_read_in_parts_and_never_outside_the_folder() {
        let work = temporary("read");
        fs::write(work.join("src/a.rs"), "one\ntwo\nthree\n").unwrap();
        fs::write(work.join("p.png"), b"\x89PNG\r\n\x1a\nrest").unwrap();
        std::os::unix::fs::symlink("/etc/passwd", work.join("link")).unwrap();
        let text = |p: &str, from, lines| read(&work, p, from, lines).map(|c| c.text);
        assert_eq!(text("/work/src/a.rs", 1, 10).unwrap(), "one\ntwo\nthree\n");
        assert_eq!(text("src/a.rs", 2, 1).unwrap(), "two\n(Lines 2 to 2 of 3.)");
        assert_eq!(text("src/a.rs", 9, 1).unwrap(), "(It has only 3 lines.)");
        assert_eq!(text("/work", 1, 1).unwrap(), "link\np.png\nsrc/");
        assert_eq!(read(&work, "p.png", 1, 1).unwrap().picture.unwrap().media, "image/png");
        for bad in ["link", "/etc/passwd", "../x", "/workshop", "missing"] {
            assert!(text(bad, 1, 1).is_err(), "{bad}");
        }
        assert_eq!(search(&work, "t", "").unwrap(), "src/a.rs:2: two\nsrc/a.rs:3: three\n");
        assert_eq!(search(&work, "zebra", "**/*.rs").unwrap(), "Nothing contains this text.");
        fs::remove_dir_all(&work).unwrap();
    }

    #[test]
    fn long_output_keeps_its_beginning_and_its_end() {
        let work = temporary("ends");
        let all = format!("first\n{}last\n", "x\n".repeat(SHOWN));
        fs::write(work.join("said"), &all).unwrap();
        let text = ends(&work.join("said"), "/.step/said/1").unwrap();
        assert!(text.starts_with("first\n") && text.ends_with("last\n") && text.contains("/.step/said/1"));
        assert!(text.len() < SHOWN + 200);
        fs::remove_dir_all(&work).unwrap();
    }
}
