//! What the runner does on Linux alone: containers, and trying a workflow without a server.

use crate::{Options, at_once, options, own_folder};
use runner::boxed::{Containers, OnDisk};
use runner::client::Http;
use runner::image::Images;
use runner::job::{Here, Within};
use runner::limits::Limits;
use runner::local::{self, Ask};
use runner::programs::{Users, open_to, run, unprivileged};
use runner::proxy::{self, Reach, split};
use runner::{Result, Trouble, While, door, inside};
use serde_json::Value;
use std::path::{Path, PathBuf};
use workflows::runners::SignedIn;

fn listed(text: &str) -> Vec<String> {
    text.split(',').map(|h| h.trim().to_owned()).filter(|h| !h.is_empty()).collect()
}

/// Has what most builds need, so that a first workflow works without choosing one.
const IMAGE: &str = "docker.io/library/buildpack-deps:bookworm";
/// Chromium without a screen, and little else. Fetched when an agent first uses it.
const BROWSER: &str = "docker.io/chromedp/headless-shell:160.0.8195.45";

pub fn knows(first: &str, rest: &[&str]) -> bool {
    match (first, rest) {
        ("forward" | "wait", [_]) | ("back", [_, _]) | ("lead", [_, ..]) | ("inside", [_, _, ..]) => true,
        ("try", [file, ..]) => !file.starts_with("--"),
        _ => false,
    }
}
pub fn other(first: &str, rest: &[&str]) -> Result<()> {
    match (first, rest) {
        // These are how it starts itself inside a step's network.
        ("forward", [socket]) => proxy::forward(Path::new(socket)).while_("Carrying connections"),
        ("wait", [port]) => port.parse().map(proxy::wait).while_("Reading a port"),
        ("back", [folder, port]) => match port.parse() {
            Ok(p) => proxy::back(Path::new(folder), p).while_("Carrying connections"),
            Err(e) => Err(e).while_("Reading a port"),
        },
        ("lead", [program, rest @ ..]) => door::lead(program, rest).while_("Starting at a terminal"),
        ("inside", [first, what, with @ ..]) => {
            let first = first.parse().while_("Reading a process")?;
            let code = inside::go(first, what, with).while_("Starting in the workbench")?;
            std::process::exit(code.into())
        }
        (_, [file, rest @ ..]) => try_it(file, rest),
        _ => Err(Trouble::Stopped),
    }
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

/// How steps get out of this machine.
fn ways(o: &Options) -> Reach {
    Reach {
        inside: listed(o.get("inside").copied().unwrap_or_default()),
        through: through(),
        directly: ["NO_PROXY", "no_proxy"].iter().find_map(|v| std::env::var(v).ok()).map_or(vec![], |v| listed(&v)),
        ..Reach::default()
    }
}

pub fn contained(
    o: &Options,
    dir: &Path,
    url: &str,
    org: &str,
    me: SignedIn,
    ca: Option<PathBuf>,
) -> Result<(Http, Here)> {
    let (port, rest) =
        url.strip_prefix("https://").map_or_else(|| (80, url.strip_prefix("http://").unwrap_or(url)), |r| (443, r));
    let server = split(rest, port).ok_or_else(|| Trouble::Failed(format!("{url} is not a server's address.")))?;
    let reach = Reach { server, ..ways(o) };
    let http = Http::new(url, org, me, ca, reach.through(&reach.server.0).cloned())?;
    let here = prepare(o, dir, url, org, reach, None)?;
    Ok((http, here))
}

/// Everything that steps need on this machine.
fn prepare(o: &Options, dir: &Path, url: &str, org: &str, reach: Reach, code: Option<OnDisk>) -> Result<Here> {
    let users = Users::find();
    let mut look = unprivileged(users, "test");
    look.arg("-x").arg(dir.join("steps"));
    if run(&mut look, "Opening the folder", &|| true).is_err() {
        let why = "Steps cannot use {}. Every folder above it has to let other users through, and this machine has to \
                   allow user namespaces, with what `runner --help` says it needs.";
        return Err(Trouble::Failed(why.replace("{}", &dir.display().to_string())));
    }
    let mut layers = unprivileged(users, "bwrap");
    layers.args(["--ro-bind", "/", "/", "--tmpfs", "/tmp", "--overlay-src"]).arg(dir.join("steps"));
    layers.args(["--tmp-overlay", "/tmp/layers", "--", "true"]);
    let why = "Trying how a step gets its container. It needs bwrap 0.11 or newer, and a machine that lets it in";
    run(&mut layers, why, &|| true)?;
    let limits = Limits::find();
    if limits == Limits::None {
        eprintln!("Steps can use all memory and processors here, because this user may not limit them.");
    }
    Ok(Here {
        within: Within::Containers(Box::new(Containers {
            code,
            program: reachable(dir)?,
            images: Images::open(&dir.join("images"), users, o.get("mirror").map(|m| (*m).to_owned()))?,
            limits,
            image: o.get("image").copied().unwrap_or(IMAGE).to_owned(),
            browser: o.get("browser").copied().unwrap_or(BROWSER).to_owned(),
            reach,
        })),
        users,
        steps: dir.join("steps"),
        ca: o.get("ca").map(PathBuf::from),
        url: url.to_owned(),
        org: org.to_owned(),
    })
}

/// Runs a workflow for the files of a folder, without a server.
fn try_it(file: &str, args: &[&str]) -> Result<()> {
    let o = options(args)?;
    let json = |name: &str| -> Result<Option<Value>> {
        let Some(at) = o.get(name) else { return Ok(None) };
        let text = std::fs::read_to_string(at).while_(format!("Reading {at}"))?;
        serde_json::from_str(&text).while_(format!("Reading {at}"))
    };
    let mut ask = Ask {
        file: file.into(),
        only: listed(o.get("only").copied().unwrap_or_default()),
        event: json("event")?,
        keep: o.get("keep").map(PathBuf::from),
        at_once: at_once(&o)?,
        ..Ask::default()
    };
    if let Some(all) = json("results")? {
        ask.results = serde_json::from_value(all).while_("Reading the results")?;
    }
    for pair in o.get("input").iter().flat_map(|all| all.split(',')) {
        let (name, value) = pair.split_once('=').ok_or_else(|| format!("{pair} is not NAME=VALUE."))?;
        ask.inputs.insert(name.trim().into(), value.into());
    }
    // There is no server for steps to reach.
    let reach = Reach { server: ("nowhere.invalid".into(), 443), ..ways(&o) };
    let code = local::code_of(&ask.file)?;
    let (dir, _lock) = own_folder(&o, "/var/tmp/runner-local")?;
    let here = prepare(&o, &dir, "https://nowhere.invalid", "local", reach, Some(code))?;
    let files = here.steps.join("files");
    if local::run(&here, &files, &ask)? { Ok(()) } else { Err(Trouble::Stopped) }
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
