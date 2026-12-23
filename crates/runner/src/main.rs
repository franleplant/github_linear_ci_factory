//! The runner program. See [`runner`].

#![allow(clippy::disallowed_methods)]

use runner::client::{Http, Server, call};
use runner::folder;
use runner::image::Images;
use runner::job::{self, Here};
use runner::limits::Limits;
use runner::proxy::{self, Reach, split};
use runner::sandbox::{Users, open_to, run, unprivileged};
use runner::{Result, Trouble, While};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use workflows::engine::Attempt;
use workflows::runners::{SignedIn, TakeOut, WaitingOut};

const HELP: &str = "\
runner start --server URL --org NAME --machine ID [OPTIONS]   Take work from the server and do it, until stopped.

The machine's key is read from RUNNER_KEY, or from the file given with --key-file.
Attach a machine first, on the Machines page or with machines.add.

--dir DIR          Where images and the folders of steps are kept: runner-files if left out.
--at-once N        How many steps to do at the same time. 1 if left out.
--image NAME       The container image for steps that name none.
--ca FILE          Certificates to trust instead of the public ones, also inside steps.
--inside HOSTS     Hosts in this machine's own network that workflows may reach if they name
                   them, separated by commas. They can reach none otherwise.

It needs Linux, bwrap 0.11 or newer, unshare, nsenter, skopeo, umoci, git, tar and gzip. Start it
as root, so that images find all the users they expect: a step is never root outside its own
container. As another user, images that switch users do not work, and limits on memory and
processors are only kept if that user may set them. Where unshare is older than 2.40 it also needs newuidmap, and the line
root:100000:65536 in /etc/subuid and /etc/subgid. HTTPS_PROXY and NO_PROXY are used if they are set.";

/// Has what most builds need, so that a first workflow works without choosing one.
const IMAGE: &str = "docker.io/library/buildpack-deps:bookworm";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        // These two are how it starts itself inside a step's network.
        ["forward", socket] => proxy::forward(Path::new(socket)).while_("Carrying connections"),
        ["wait", port] => port.parse().map(proxy::wait).while_("Reading a port"),
        ["start", ref rest @ ..] => start(rest),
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

fn options<'a>(args: &[&'a str]) -> Result<BTreeMap<&'a str, &'a str>> {
    let known = ["server", "org", "machine", "key-file", "dir", "at-once", "image", "ca", "inside"];
    let pair = |p: &[&'a str]| match p {
        [name, value] => name.strip_prefix("--").filter(|n| known.contains(n)).map(|n| (n, *value)),
        _ => None,
    };
    let bad = || Trouble::Failed(format!("{} is not understood.\n\n{HELP}", args.join(" ")));
    args.chunks(2).map(|p| pair(p).ok_or_else(bad)).collect()
}

/// The proxy this machine has to use, from its settings.
fn through() -> Option<((String, u16), Option<String>)> {
    use base64::Engine as _;
    let set = ["HTTPS_PROXY", "https_proxy"].iter().find_map(|v| std::env::var(v).ok()).filter(|v| !v.is_empty())?;
    let rest = set.strip_prefix("http://").unwrap_or(&set).trim_end_matches('/');
    let (key, at) = rest.rsplit_once('@').map_or((None, rest), |(k, at)| (Some(k), at));
    let key = key.map(|k| format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(k)));
    Some((split(at, 3128)?, key))
}
fn listed(text: &str) -> Vec<String> {
    text.split(',').map(|h| h.trim().to_owned()).filter(|h| !h.is_empty()).collect()
}

fn start(args: &[&str]) -> Result<()> {
    let o = options(args)?;
    let need = |n: &str| o.get(n).copied().ok_or_else(|| Trouble::Failed(format!("--{n} is missing.\n\n{HELP}")));
    let key = match o.get("key-file") {
        Some(f) => std::fs::read_to_string(f).while_(format!("Reading {f}"))?,
        None => {
            std::env::var("RUNNER_KEY").map_err(|_| Trouble::Failed(format!("RUNNER_KEY is not set.\n\n{HELP}")))?
        }
    };
    let url = need("server")?.trim_end_matches('/').to_owned();
    let (port, rest) = match (url.strip_prefix("https://"), url.strip_prefix("http://")) {
        (Some(r), _) => (443, r),
        (_, Some(r)) => (80, r),
        _ => return Err(Trouble::Failed("The server's address starts with https://.".into())),
    };
    let server = split(rest, port).ok_or_else(|| Trouble::Failed(format!("{url} is not a server's address.")))?;
    let me = SignedIn { machine: need("machine")?.into(), key: key.trim().into() };
    let ca = o.get("ca").map(PathBuf::from);
    let http = Http::new(&url, need("org")?, me, ca.as_deref())?;
    let dir = o.get("dir").copied().unwrap_or("runner-files");
    std::fs::create_dir_all(dir).while_(format!("Making {dir}"))?;
    let dir = std::fs::canonicalize(dir).while_(format!("Opening {dir}"))?;
    open_to(&dir)?;
    // Two runners in one folder would remove each other's files.
    let lock = std::fs::File::create(dir.join("lock")).while_("Locking the folder")?;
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

    let users = Users::find();
    let mut look = unprivileged(users);
    look.args(["test", "-x"]).arg(&steps);
    if run(&mut look, "Opening the folder", &|| true).is_err() {
        let why = "Steps cannot use {}. Every folder above it has to let other users through, and this machine has to \
                   allow user namespaces, with what `runner --help` says it needs.";
        return Err(Trouble::Failed(why.replace("{}", &dir.display().to_string())));
    }
    let mut layers = unprivileged(users);
    layers.args(["bwrap", "--ro-bind", "/", "/", "--tmpfs", "/tmp", "--overlay-src"]).arg(&steps);
    layers.args(["--tmp-overlay", "/tmp/layers", "--", "true"]);
    let why = "Trying how a step gets its container. It needs bwrap 0.11 or newer, and a machine that lets it in";
    run(&mut layers, why, &|| true)?;
    let limits = Limits::find();
    if limits == Limits::None {
        eprintln!("Steps can use all memory and processors here, because this user may not limit them.");
    }
    let here = Here {
        program: reachable(&dir)?,
        users,
        images: Images::open(&dir.join("images"), users)?,
        limits,
        steps,
        image: o.get("image").copied().unwrap_or(IMAGE).to_owned(),
        ca,
        url,
        org: http.org.clone(),
        reach: Reach {
            hosts: Vec::new(),
            server,
            inside: listed(o.get("inside").copied().unwrap_or_default()),
            through: through(),
            directly: ["NO_PROXY", "no_proxy"]
                .iter()
                .find_map(|v| std::env::var(v).ok())
                .map_or(vec![], |v| listed(&v)),
        },
    };
    let at_once: usize = match o.get("at-once") {
        Some(n) => {
            n.parse().ok().filter(|n| (1..=64).contains(n)).ok_or("--at-once is a number from 1 to 64.".to_owned())?
        }
        None => 1,
    };
    // Says at once if the key is wrong.
    call::<WaitingOut>(&http, "machines.waiting", &json!({}), || true)?;
    println!("Ready for work from {}.", http.url);
    let doing = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        let all: Vec<_> = (0..at_once).map(|_| s.spawn(|| turns(&here, &http, &doing))).collect();
        // One that ends has a reason that holds for all.
        all.into_iter().filter_map(|t| t.join().ok()).find(Result::is_err).unwrap_or(Ok(()))
    })
}

/// A copy of this program that steps can start. The original may be in a folder that is closed to
/// them, such as someone's home.
fn reachable(dir: &Path) -> Result<PathBuf> {
    let doing = "Copying this program to where steps can start it";
    let (new, to) = (dir.join(format!("program.{}", std::process::id())), dir.join("program"));
    std::fs::copy(std::env::current_exe().while_(doing)?, &new).while_(doing)?;
    open_to(&new)?;
    // In one move, because another runner may have the old one open.
    std::fs::rename(&new, &to).while_(doing)?;
    Ok(to)
}

/// Does one step after another.
fn turns(here: &Here, s: &dyn Server, doing: &Mutex<Vec<Attempt>>) -> Result<()> {
    let mut tidied = Instant::now();
    loop {
        let waiting: WaitingOut = call(s, "machines.waiting", &json!({}), || true)?;
        if !waiting.work {
            let now = doing.lock().unwrap_or_else(PoisonError::into_inner);
            if now.is_empty() && tidied.elapsed() > Duration::from_secs(3600) {
                here.images.tidy();
                tidied = Instant::now();
            }
            drop(now);
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        let token = runner::random()?;
        let work = {
            // Locked until the answer is here. A step that is held and not listed is given again,
            // in case the answer was lost, and must not go to a neighbour.
            let mut all = doing.lock().unwrap_or_else(PoisonError::into_inner);
            let ask = json!({ "doing": &*all, "token_hash": kernel::log::sha256_hex(token.as_bytes()) });
            let Some(work) = call::<TakeOut>(s, "machines.take", &ask, || true)?.work else { continue };
            all.push(work.attempt.clone());
            work
        };
        println!("Starting {} of {}", work.name, work.workflow);
        job::work(here, s, &work, &token);
        println!("Done with {} of {}", work.name, work.workflow);
        doing.lock().unwrap_or_else(PoisonError::into_inner).retain(|a| *a != work.attempt);
    }
}
