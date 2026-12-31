//! A place to work (CI-20): a branch of the repository with its history, a terminal that stays until
//! the workbench is closed, and what is not pushed sent to the server again and again.
//!
//! What is not pushed is sent as a Git bundle, which any Git can read. It has a commit of the files as
//! they are, whose parents are all commits and stashes that the server does not have where they are
//! now, and whose message says what they were.

use crate::boxed::{Containers, Given};
use crate::client::{again, call};
use crate::door::Terminal;
use crate::hands::{Hands, Next};
use crate::image::Image;
use crate::inside::Entrance;
use crate::job::Step;
use crate::programs::{OURS, WORK, confined, run};
use crate::proxy::BACK;
use crate::sandbox::{At, Pod, Program};
use crate::ssh::Site;
use crate::{Result, Trouble, While, folder};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::ExitStatus;
use std::time::{Duration, Instant};
use workflows::ops::Done;
use workflows::runners::LetIn;

/// How often it is looked at what is not pushed.
const LOOK: Duration = Duration::from_secs(60);
/// The folder for keeping it, beside the one people work in, where nothing in the workbench gets to.
const KEEPING: &str = "keeping";
const UNPUSHED: &str = "refs/unpushed";
const ORIGIN: &str = "refs/remotes/origin/";

type Refs = BTreeMap<String, String>;

/// Where Git is in a repository, read without Git, because its settings can name programs to run.
#[derive(Clone, Debug, Default, PartialEq)]
struct State {
    /// The full name of the branch, unless it is detached.
    on: Option<String>,
    at: Option<String>,
    refs: Refs,
    /// The oldest first.
    stashes: Vec<String>,
}
fn is_oid(t: &str) -> bool {
    t.len() == 40 && t.bytes().all(|b| b.is_ascii_hexdigit())
}
impl State {
    fn read(git: &Path) -> std::io::Result<State> {
        let text = |name: &str| -> std::io::Result<String> {
            let at = folder::inside(git, name)?;
            if !at.exists() {
                return Ok(String::new());
            }
            let mut text = String::new();
            folder::open(&at)?.read_to_string(&mut text)?;
            Ok(text)
        };
        let mut s = State::default();
        if !git.is_dir() {
            return Ok(s);
        }
        for line in text("packed-refs")?.lines() {
            if let Some((oid, name)) = line.split_once(' ').filter(|(oid, _)| is_oid(oid)) {
                s.refs.insert(name.to_owned(), oid.to_owned());
            }
        }
        for name in folder::find(git, "refs")? {
            let oid = text(&name)?.trim().to_owned();
            if is_oid(&oid) && !name.ends_with(".lock") {
                s.refs.insert(name, oid);
            }
        }
        let head = text("HEAD")?;
        let head = head.trim();
        match head.strip_prefix("ref: ") {
            Some(name) => (s.on, s.at) = (Some(name.to_owned()), s.refs.get(name).cloned()),
            None => s.at = Some(head.to_owned()).filter(|h| is_oid(h)),
        }
        if s.refs.remove("refs/stash").is_some() {
            let log = text("logs/refs/stash")?;
            s.stashes = log.lines().filter_map(|l| l.split(' ').nth(1)).filter(|o| is_oid(o)).map(Into::into).collect();
        }
        Ok(s)
    }
    /// What the server has, as far as this repository knows.
    fn there(&self) -> impl Iterator<Item = (&str, &String)> {
        self.refs.iter().filter_map(|(name, oid)| Some((name.strip_prefix(ORIGIN)?, oid)))
    }
    /// Its branches and tags that the server does not have like this.
    fn own(&self, tags: &Refs) -> Vec<(&String, &String)> {
        let there: BTreeMap<&str, &String> = self.there().collect();
        let own = |(name, oid): &(&String, &String)| match name.strip_prefix("refs/heads/") {
            Some(branch) => there.get(branch) != Some(oid),
            None => name.starts_with("refs/tags/") && tags.get(*name) != Some(*oid),
        };
        self.refs.iter().filter(own).collect()
    }
    /// Whether the server has every commit in it.
    fn is_pushed(&self, tags: &Refs) -> bool {
        let known = |at: &String| self.there().any(|(_, oid)| oid == at);
        self.own(tags).is_empty() && self.stashes.is_empty() && self.at.as_ref().is_some_and(known)
    }
    /// How it is written in the message of what is kept.
    fn told(&self, tags: &Refs, pushed: bool) -> String {
        let mut t = "What was not pushed from a workbench\n\n".to_owned();
        let mut line = |what: &str, value: &str| t = format!("{t}{what} {value}\n");
        if pushed {
            line("nothing", "is missing on the server");
        }
        self.on.iter().for_each(|on| line("on", on));
        self.at.iter().for_each(|at| line("at", at));
        self.own(tags).iter().for_each(|(name, oid)| line("ref", &format!("{oid} {name}")));
        self.stashes.iter().for_each(|oid| line("stash", oid));
        t
    }
    /// Reads that again. Gives nothing if there is nothing to put back.
    fn from(message: &str) -> Option<State> {
        let mut s = State::default();
        for (what, value) in message.lines().filter_map(|l| l.split_once(' ')) {
            match what {
                "nothing" => return None,
                "on" => s.on = Some(value.into()),
                "at" if is_oid(value) => s.at = Some(value.into()),
                "stash" if is_oid(value) => s.stashes.push(value.into()),
                "ref" => {
                    let (oid, name) = value.split_once(' ')?;
                    s.refs.insert(name.into(), oid.into());
                }
                _ => {}
            }
        }
        Some(s)
    }
}

/// What is known about what the server has of a workbench.
pub struct Keeping {
    tags: Refs,
    /// The files and where Git was when it was last looked at, and nothing before that.
    last: Option<(String, State)>,
    /// The server has something from before.
    sent: bool,
}

/// Makes the list of the files. Prints nothing if all is well.
const LOOKS: &str = r#"
cd work
git -c core.excludesFile="$ROOM/keeping/exclude" -c advice.addEmbeddedRepo=false add --all . 2> ../keeping/said || {
  cat ../keeping/said; exit 1
}
git write-tree > ../keeping/tree
"#;
/// Packs what the server does not have.
const PACKS: &str = r#"
cd keeping
rm -rf git/refs git/packed-refs
mkdir -p git/refs/heads
git update-ref --stdin < refs
set --
while read -r oid; do
  if at=$(git rev-parse --quiet --verify "$oid^{commit}"); then set -- "$@" -p "$at"; fi
done < parents
git update-ref refs/unpushed "$(git commit-tree "$@" -F message "$(cat tree)" 2> said)"
git bundle create --quiet unpushed.bundle --stdin < wanted 2> said || { cat said; exit 1; }
"#;

impl Step<'_> {
    fn keeping(&self, room: &Path, doing: &str, script: &str) -> Result<()> {
        // In the room of the workbench, and with settings that nothing in the workbench can change.
        let mut c = confined(self.here.users, room, "sh");
        c.args(["-ec", script]).env("ROOM", room);
        c.env("GIT_DIR", room.join(KEEPING).join("git")).env("GIT_WORK_TREE", room.join("work"));
        c.env("HOME", "/nonexistent").env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_NO_LAZY_FETCH", "1");
        for who in ["AUTHOR", "COMMITTER"] {
            c.env(format!("GIT_{who}_NAME"), "Workbench").env(format!("GIT_{who}_EMAIL"), "workbench@members.invalid");
        }
        run(&mut c, doing, self.go_on).map(|_| ())
    }

    /// Puts the branch in the step's folder, and on top of it what was not pushed before.
    pub fn check_out_branch(&self, room: &Path, d: &LetIn) -> Result<Keeping> {
        let (Some(c), Some(branch)) = (&self.w.contents, &d.branch) else {
            return Err(Trouble::Failed("This workbench is about no branch.".into()));
        };
        let doing = format!("Fetching {branch}");
        let root = self.here.users.root();
        let work = room.join("work");
        let git = |args: &[&str]| self.git_with_server(&work, &doing, args);
        let address = |url: &str| format!("{url}/git/{}/{}", self.here.org, c.repo);
        let (outside, name) = (address(&self.here.url), format!("refs/heads/{branch}"));
        git(&["init", "--quiet", "--initial-branch", "main"])?;
        let all = ["+refs/heads/*:refs/remotes/origin/*", "+refs/tags/*:refs/tags/*"];
        git(&["fetch", "--quiet", "--no-tags", "--", &outside, all[0], all[1]])?;
        // It may have moved since the workbench was opened.
        git(&["fetch", "--quiet", "--no-tags", "--", &outside, &c.commit])?;
        git(&["remote", "add", "origin", &address(&self.here.url_inside())])?;
        git(&["update-ref", &name, &c.commit])?;
        git(&["symbolic-ref", "HEAD", &name])?;
        git(&["reset", "--quiet", "--hard"])?;
        git(&["config", &format!("branch.{branch}.remote"), "origin"])?;
        git(&["config", &format!("branch.{branch}.merge"), &name])?;

        let mut tags = State::read(&work.join(".git")).while_(&doing)?.refs;
        tags.retain(|name, _| name.starts_with("refs/tags/"));
        let at = folder::make(room, KEEPING, root).while_(&doing)?;
        folder::allow(&at, 0o700).while_(&doing)?;
        let own = "git init --quiet --bare --initial-branch main keeping/git\n\
                   echo \"$ROOM/work/.git/objects\" > keeping/git/objects/info/alternates";
        self.keeping(room, &doing, &format!("unset GIT_DIR GIT_WORK_TREE\n{own}"))?;
        if let Some(file) = &d.unpushed {
            self.put_back(room, file)?;
        }
        let state = State::read(&work.join(".git")).while_(&doing)?;
        self.note(&match &state.on {
            Some(on) => format!("On the branch {}", on.trim_start_matches("refs/heads/")),
            None => "On no branch".to_owned(),
        });
        Ok(Keeping { tags, last: None, sent: d.unpushed.is_some() })
    }
    fn put_back(&self, room: &Path, file: &str) -> Result<()> {
        let doing = "Putting back what was not pushed";
        let work = room.join("work");
        let git = |args: &[&str]| {
            let o = self.git_with_server(&work, doing, args)?;
            Ok::<_, Trouble>(String::from_utf8_lossy(&o.stdout).trim().to_owned())
        };
        let packed = work.join(".git/unpushed.bundle");
        self.fetch(file, &packed)?;
        folder::own(&packed, self.here.users.root()).while_(doing)?;
        // The server still has the commits that it builds on, even if no branch does any more.
        let c = self.w.contents.as_ref().map(|c| c.repo.as_str()).unwrap_or_default();
        let outside = format!("{}/git/{}/{c}", self.here.url, self.here.org);
        for oid in needs(&packed).while_(doing)? {
            if git(&["cat-file", "-e", &oid]).is_err() {
                git(&["fetch", "--quiet", "--no-tags", "--", &outside, &oid])?;
            }
        }
        git(&["fetch", "--quiet", "--no-tags", "--", ".git/unpushed.bundle", "+refs/*:refs/unpushed/*"])?;
        let kept = "refs/unpushed/unpushed";
        if let Some(s) = State::from(&git(&["log", "-1", "--format=%B", kept])?) {
            for (name, oid) in &s.refs {
                git(&["update-ref", name, oid])?;
            }
            for oid in &s.stashes {
                let said = git(&["log", "-1", "--format=%s", oid])?;
                git(&["stash", "store", "--message", &said, oid])?;
            }
            match (&s.on, &s.at) {
                (Some(on), Some(at)) => {
                    git(&["update-ref", on, at])?;
                    git(&["symbolic-ref", "HEAD", on])?;
                }
                (Some(on), None) => drop(git(&["symbolic-ref", "HEAD", on])?),
                (None, Some(at)) => drop(git(&["update-ref", "--no-deref", "HEAD", at])?),
                (None, None) => {}
            }
            git(&["read-tree", "--reset", "-u", kept])?;
            if s.at.is_some() {
                // The files stay as they are, and Git shows what is different.
                git(&["reset", "--quiet"])?;
            }
            self.note("What was not pushed is back");
        }
        for name in git(&["for-each-ref", "--format=%(refname)", UNPUSHED])?.lines() {
            git(&["update-ref", "-d", name])?;
        }
        fs::remove_file(&packed).while_(doing)
    }

    /// Sends what is not pushed, if anything is different from the last time.
    pub fn keep_unpushed(&self, room: &Path, k: &mut Keeping) -> Result<()> {
        let doing = "Keeping what is not pushed";
        let (own, git) = (room.join(KEEPING), room.join("work/.git"));
        let write = |name: &str, text: String| {
            use std::io::Write as _;
            folder::write(&own.join(name)).and_then(|mut f| f.write_all(text.as_bytes())).while_(doing)
        };
        let state = State::read(&git).while_(doing)?;
        let mut hidden = String::new();
        if let Ok(mut f) = folder::inside(&git, "info/exclude").and_then(|at| folder::open(&at)) {
            f.read_to_string(&mut hidden).while_(doing)?;
        }
        write("exclude", hidden)?;
        self.keeping(room, doing, LOOKS)?;
        let tree = fs::read_to_string(own.join("tree")).while_(doing)?.trim().to_owned();
        let now = Some((tree, state));
        let Some((tree, state)) = now.as_ref().filter(|_| now != k.last) else { return Ok(()) };
        let pushed = state.is_pushed(&k.tags) && {
            let at = state.at.as_deref().unwrap_or_default();
            self.keeping(room, doing, &format!("git rev-parse '{at}^{{tree}}' > keeping/was"))?;
            fs::read_to_string(own.join("was")).while_(doing)?.trim() == tree
        };
        if !pushed || k.sent {
            let mine = state.own(&k.tags);
            let stashes = || state.stashes.iter().enumerate();
            let refs = mine.iter().map(|(name, oid)| format!("update {name} {oid}\n"));
            let refs = refs.chain(stashes().map(|(n, oid)| format!("update refs/stashes/{n} {oid}\n")));
            write("refs", refs.collect())?;
            let parents = state.at.iter().chain(mine.iter().map(|(_, oid)| *oid)).chain(&state.stashes);
            write("parents", parents.map(|oid| format!("{oid}\n")).collect())?;
            write("message", state.told(&k.tags, pushed))?;
            let wanted = std::iter::once(format!("{UNPUSHED}\n"))
                .chain(mine.iter().map(|(name, _)| format!("{name}\n")))
                .chain(stashes().map(|(n, _)| format!("refs/stashes/{n}\n")))
                .chain(state.there().map(|(_, oid)| oid).chain(k.tags.values()).map(|oid| format!("^{oid}\n")));
            write("wanted", wanted.collect())?;
            self.keeping(room, doing, PACKS)?;
            let file = own.join("unpushed.bundle");
            again(self.go_on, || self.s.send(&self.w.attempt, &[("unpushed", "1")], &file))?;
            k.sent = true;
        }
        k.last = now;
        Ok(())
    }

    /// Lets whoever opened the workbench in, until it has to stop.
    pub fn workbench(
        &self,
        c: &Containers,
        pod: &Pod,
        room: &Path,
        image: &Image,
        (mut env, folders): Given,
        k: &mut Keeping,
    ) -> Result<ExitStatus> {
        let doing = "Preparing the workbench";
        // Programs that see this ask no questions, and somebody is here to answer.
        env.retain(|(name, value)| name != "CI" || value != "true");
        env.push(("TERM".into(), "xterm-256color".into()));
        let setup = if self.w.setup.is_some() {
            format!(
                "echo 'Getting ready.'; (if command -v bash >/dev/null 2>&1; then exec bash -eo pipefail {OURS}/setup; fi; \
                 exec sh -e {OURS}/setup) || echo \"[Getting ready ended with code $?. You can go on here.]\"; "
            )
        } else {
            String::new()
        };
        // Leaving the shell does not close it, because other programs may still be at work.
        let shell = format!(
            "trap : INT; {setup}echo 'What you do not push is kept when this stops, but not files that Git ignores.'; \
             while :; do if command -v bash >/dev/null 2>&1; then bash; else sh; fi; \
             echo 'This is a new shell. To stop the workbench, close it on its page.'; sleep 1; done"
        );
        let command = vec!["sh".into(), "-c".into(), shell];
        let (terminal, theirs) = Terminal::new(self.signs.clone())?;
        folder::own_open(&theirs, self.here.users.root()).while_(doing)?;
        let p = Program { command, at: WORK.into(), env, folders, output: At::Terminal(&theirs, &c.program) };
        let mut running = pod.start("command", image, &p)?;
        drop(theirs);
        // Only whoever opened it can see what is shown there, and more people can read the log.
        self.note("What happens in the workbench is not in this log");
        let reader = std::thread::spawn(terminal.show(None)?);
        let ports = pod.back(&c.program, 0)?;
        let folder = fs::File::open(room.join("net").join(BACK)).while_(doing)?;
        let site = Site::new(Entrance::find(pod, &c.program, &running)?, folder, self.signs.clone())?;
        let open = terminal.open(self.s, &self.w.attempt, Some(site), self.go_on)?;
        let mut next = Instant::now() + LOOK;
        let mut said = String::new();
        let ended = loop {
            if !(self.go_on)() {
                break Err(Trouble::Stopped);
            } else if self.signs.has_to_close() {
                break Ok(());
            } else if running.ended() {
                break Err(Trouble::Failed("Its terminal ended.".into()));
            } else if Instant::now() >= next {
                let began = Instant::now();
                match self.keep_unpushed(room, k) {
                    Err(Trouble::Failed(why) | Trouble::Command(why)) if why != said => {
                        terminal.say(&format!("\r\n[What you did not push is not kept at the moment. {why}]\r\n"));
                        said = why;
                    }
                    Ok(()) => said.clear(),
                    _ => {}
                }
                // A large one is looked at less often, so that it has time for other things.
                next = Instant::now() + LOOK.max(began.elapsed() * 10);
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        drop(open);
        drop(ports);
        drop(running);
        let _ = reader.join();
        if !matches!(ended, Err(Trouble::Stopped)) {
            self.keep_unpushed(room, k)?;
        }
        ended.map(|()| ExitStatus::default())
    }
}

impl Step<'_> {
    /// Does what the agent wants that opened the workbench, until it has to stop.
    pub fn agents_workbench(
        &self,
        c: &Containers,
        pod: &Pod,
        room: &Path,
        image: &Image,
        (env, folders): Given,
        k: &mut Keeping,
    ) -> Result<ExitStatus> {
        let hands = Hands {
            step: self,
            c,
            pod,
            room,
            visit: Default::default(),
            browser: Default::default(),
            stood: Default::default(),
        };
        let mut at_work = hands.begin(image, env, folders)?;
        // It can go on without them, as a person can, and hears about it with the first thing it wants.
        let mut news = match hands.set_up(&mut at_work)? {
            Some(came) if came.failed => {
                format!("(Getting the workbench ready failed:\n{}\nWhat you wanted:)\n", came.text)
            }
            _ => String::new(),
        };
        call::<Done>(self.s, "machines.ready", &json!({ "attempt": self.w.attempt }), self.go_on)?;
        self.note("The workbench is ready for the agent");
        let (mut idle, mut next) = (Instant::now(), Instant::now() + LOOK);
        while !self.signs.has_to_close() {
            match hands.next(&mut at_work, &news)? {
                Next::Did => {
                    self.signs.is_used();
                    idle = Instant::now();
                    news.clear();
                }
                Next::Nothing => hands.wait(idle),
                Next::Done => break,
            }
            if Instant::now() >= next {
                let began = Instant::now();
                match self.keep_unpushed(room, k) {
                    Err(Trouble::Failed(why) | Trouble::Command(why)) if news.is_empty() => {
                        news = format!("(What you did not push is not kept at the moment. {why})\n");
                    }
                    Err(Trouble::Stopped) => return Err(Trouble::Stopped),
                    _ => {}
                }
                next = Instant::now() + LOOK.max(began.elapsed() * 10);
            }
        }
        drop(at_work);
        self.keep_unpushed(room, k)?;
        Ok(ExitStatus::default())
    }
}

/// The commits that a bundle builds on, from its first lines.
fn needs(bundle: &Path) -> std::io::Result<Vec<String>> {
    use std::io::BufRead;
    let mut needs = Vec::new();
    for line in std::io::BufReader::new(folder::open(bundle)?).split(b'\n').skip(1) {
        let line = line?;
        match line.strip_prefix(b"-") {
            Some(l) => needs
                .extend(l.get(..40).and_then(|o| std::str::from_utf8(o).ok()).filter(|o| is_oid(o)).map(Into::into)),
            None => break,
        }
    }
    Ok(needs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oid(n: u8) -> String {
        format!("{n:040x}")
    }
    fn state(refs: &[(&str, u8)], on: &str, at: u8) -> State {
        let refs = refs.iter().map(|(name, n)| ((*name).to_owned(), oid(*n))).collect();
        State { on: Some(on.into()), at: Some(oid(at)), refs, stashes: vec![] }
    }

    #[test]
    fn what_the_server_does_not_have_is_told_and_read_again() {
        let tags: Refs = [("refs/tags/v1".to_owned(), oid(9))].into();
        let there = [("refs/remotes/origin/main", 1), ("refs/tags/v1", 9), ("refs/heads/main", 1)];
        let s = state(&there, "refs/heads/main", 1);
        assert!(s.is_pushed(&tags) && s.own(&tags).is_empty());
        assert_eq!(State::from(&s.told(&tags, true)), None);

        let more = [there.as_slice(), &[("refs/heads/new", 1), ("refs/tags/v2", 1), ("refs/heads/fix", 3)]].concat();
        let mut s = state(&more, "refs/heads/fix", 3);
        s.stashes = vec![oid(4), oid(5)];
        assert!(!s.is_pushed(&tags));
        let own = [("refs/heads/fix", 3), ("refs/heads/new", 1), ("refs/tags/v2", 1)];
        let kept = State { stashes: s.stashes.clone(), ..state(&own, "refs/heads/fix", 3) };
        assert_eq!(State::from(&s.told(&tags, false)), Some(kept));
    }

    #[test]
    fn a_commit_that_no_branch_of_the_server_has_is_not_pushed() {
        let s = state(&[("refs/remotes/origin/main", 1), ("refs/heads/main", 2)], "refs/heads/main", 2);
        assert!(!s.is_pushed(&Refs::new()));
        let detached = State { on: None, at: Some(oid(7)), ..state(&[("refs/remotes/origin/main", 1)], "", 1) };
        assert!(!detached.is_pushed(&Refs::new()));
    }
}
