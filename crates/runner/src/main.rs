//! The runner program. See [`runner`].

#![allow(clippy::disallowed_methods)]

use runner::client::{Http, call};
use runner::folder;
use runner::job::{Here, Within};
use runner::plain::Shell;
use runner::programs::{KEY, Users, open_to};
use runner::{Result, Trouble, While, report, this_machine, turns};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::File;
#[cfg(not(target_os = "linux"))]
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Mutex;
use workflows::runners::{SignedIn, WaitingOut};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::contained;

const HELP: &str = "\
runner start --server URL --org NAME --machine ID [OPTIONS]   Take work from the server and do it, until stopped.

runner try FILE [OPTIONS]   On Linux: run a workflow here, for the files of its folder as they are now.

The machine's key is read from RUNNER_KEY, or from the file given with --key-file.
Attach a machine first, on the Machines page or with machines.add.

On Linux every step gets a container of its own. On macOS and Windows there are none, and steps run
directly, as the user who started the runner. Nothing shuts them in there: they can do whatever
that user can, read the machine's key, and leave things behind. Only workflows get there that may
run directly. Give the runner a user of its own, on a machine that has nothing else.

--directly yes     Run steps directly on Linux too, such as for a graphics processor.
--shell NAME       What reads the commands of steps that run directly: bash, powershell or cmd.
                   PowerShell on Windows and bash elsewhere if left out.
--memory GB        How much memory this machine has, if the runner cannot find out.

--dir DIR          Where images and the folders of steps are kept: runner-files if left out.
--at-once N        How many steps to do at the same time. 1 if left out.
--image NAME       The container image for steps that name none.
--browser NAME     The container image with Chromium, for agents that may use a browser.
--mirror HOST      Where to look first for images of Docker Hub, such as mirror.gcr.io.
--ca FILE          Certificates to trust instead of the public ones, also inside steps.
--inside HOSTS     Hosts in this machine's own network that workflows may reach if they name
                   them, separated by commas. They can reach none otherwise.

With try, nothing leaves this machine but what steps fetch. Commands run in the same containers as
on a server. Steps that would act in Plumbline, or call others, only say what they would do. Secrets come
from your environment, by their names. Files that Git ignores are left out.

--only IDS         The commands to run, separated by commas. The others only say what they would do.
--input NAME=VALUE Inputs of the workflow, separated by commas.
--event FILE       What starts it, as JSON: kind, subject and data. Started by hand if left out.
--results FILE     Outputs of steps that are not to be done, as JSON, by the step's id.
--keep DIR         Where to put the files that steps keep.

For containers it needs bwrap 0.11 or newer, unshare, nsenter, skopeo, umoci, git, tar and gzip. Start it
as root, so that images find all the users they expect: a step is never root outside its own
container. As another user, images that switch users do not work, and limits on memory and
processors are only kept if that user may set them. Where unshare is older than 2.40 it also needs newuidmap, and the line
root:100000:65536 in /etc/subuid and /etc/subgid. HTTPS_PROXY and NO_PROXY are used if they are set.

To run steps directly it needs git and tar, and the shell.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["start", ref rest @ ..] => start(rest),
        #[cfg(target_os = "linux")]
        [first, ref rest @ ..] if linux::knows(first, rest) => linux::other(first, rest),
        _ => {
            println!("{HELP}");
            return if args == ["--help"] { ExitCode::SUCCESS } else { ExitCode::from(2) };
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(Trouble::Failed(why) | Trouble::Command(why)) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
        Err(Trouble::Stopped) => ExitCode::FAILURE,
    }
}

type Options<'a> = BTreeMap<&'a str, &'a str>;
fn options<'a>(args: &[&'a str]) -> Result<Options<'a>> {
    let known = [
        "server", "org", "machine", "key-file", "dir", "at-once", "image", "browser", "mirror", "ca", "inside", "only",
        "input", "event", "results", "keep", "directly", "shell", "memory",
    ];
    let pair = |p: &[&'a str]| match p {
        [name, value] => name.strip_prefix("--").filter(|n| known.contains(n)).map(|n| (n, *value)),
        _ => None,
    };
    let bad = || Trouble::Failed(format!("{} is not understood.\n\n{HELP}", args.join(" ")));
    args.chunks(2).map(|p| pair(p).ok_or_else(bad)).collect()
}

fn start(args: &[&str]) -> Result<()> {
    let o = options(args)?;
    let need = |n: &str| o.get(n).copied().ok_or_else(|| Trouble::Failed(format!("--{n} is missing.\n\n{HELP}")));
    let key = match o.get("key-file") {
        Some(f) => std::fs::read_to_string(f).while_(format!("Reading {f}"))?,
        None => std::env::var(KEY).map_err(|_| Trouble::Failed(format!("RUNNER_KEY is not set.\n\n{HELP}")))?,
    };
    let url = need("server")?.trim_end_matches('/').to_owned();
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(Trouble::Failed("The server's address starts with https://.".into()));
    }
    let me = SignedIn { machine: need("machine")?.into(), key: key.trim().into() };
    let ca = o.get("ca").map(PathBuf::from);
    let yes = o.get("directly").map(|v| match *v {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err("--directly is yes or no.".to_owned()),
    });
    let bare = yes.transpose()?.unwrap_or(!cfg!(target_os = "linux"));
    let (dir, lock) = own_folder(&o, "runner-files")?;
    let org = need("org")?;
    let (http, here) = if bare {
        let shell = match o.get("shell") {
            Some(s) => Shell::named(s).ok_or("--shell is bash, powershell or cmd.".to_owned())?,
            None => Shell::USUAL,
        };
        let here = Here {
            within: Within::Nothing(shell),
            users: Users::Outside,
            steps: dir.join("steps"),
            ca: ca.as_ref().map(std::path::absolute).transpose().while_("Finding the certificates")?,
            url: url.clone(),
            org: org.to_owned(),
        };
        (Http::new(&url, org, me, ca, None)?, here)
    } else {
        contained(&o, &dir, &url, org, me, ca)?
    };
    let at_once = at_once(&o)?;
    // Says at once if the key is wrong.
    call::<WaitingOut>(&http, "machines.waiting", &json!({}), || true)?;
    let gigabytes = o.get("memory").map(|n| n.parse::<u64>().map_err(|_| "--memory is a number of GB.".to_owned()));
    let is = this_machine(bare, gigabytes.transpose()?)?;
    // Before any work, so that it gets only what it can do.
    call::<Value>(&http, "machines.report", &json!({ "is": is }), || true)?;
    println!("Ready for work from {}, as {}.", http.url, is.kind());
    if bare {
        println!("Steps run directly here, as this user, and nothing shuts them in.");
    }
    let doing = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        let mut all: Vec<_> = (0..at_once)
            .map(|_| s.spawn(|| turns(&here, &http, &doing, &|| true, &|text| println!("{text}"))))
            .collect();
        all.push(s.spawn(|| report(&http, &|| true)));
        // One that ends has a reason that holds for all.
        all.into_iter().filter_map(|t| t.join().ok()).find(Result::is_err).unwrap_or(Ok(()))
    })?;
    drop(lock);
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn contained(_: &Options, _: &Path, _: &str, _: &str, _: SignedIn, _: Option<PathBuf>) -> Result<(Http, Here)> {
    Err(Trouble::Failed("There are no containers on this system. Leave out --directly no.".into()))
}

/// The runner's own folder, with an empty one for steps. It is ours for as long as the file is open.
fn own_folder(o: &Options, usual: &str) -> Result<(PathBuf, File)> {
    let dir = o.get("dir").copied().unwrap_or(usual);
    std::fs::create_dir_all(dir).while_(format!("Making {dir}"))?;
    // The other form of an address on Windows is one that many programs do not understand.
    let full = if cfg!(windows) { std::path::absolute(dir) } else { std::fs::canonicalize(dir) };
    let dir = full.while_(format!("Opening {dir}"))?;
    open_to(&dir)?;
    // Two runners in one folder would remove each other's files.
    let lock = File::create(dir.join("lock")).while_("Locking the folder")?;
    if lock.try_lock().is_err() {
        return Err(Trouble::Failed(format!("Another runner uses {}. Give this one its own --dir.", dir.display())));
    }
    let steps = dir.join("steps");
    // Left over from a runner that was ended in the middle.
    if steps.exists() {
        folder::remove(&steps).while_("Removing the folders of old steps")?;
    }
    std::fs::create_dir(&steps).while_("Making a folder for steps")?;
    open_to(&steps)?;
    Ok((dir, lock))
}
fn at_once(o: &Options) -> Result<usize> {
    Ok(match o.get("at-once") {
        Some(n) => {
            n.parse().ok().filter(|n| (1..=64).contains(n)).ok_or("--at-once is a number from 1 to 64.".to_owned())?
        }
        None => 1,
    })
}
