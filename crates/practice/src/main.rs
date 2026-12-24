//! The practice model as a program. See [`practice`].

use practice::part;
use practice::wire::{Provider, router};
use std::process::ExitCode;
use std::time::Duration;

const HELP: &str = "\
practice serve [--listen ADDRESS] [--parts DIR] [--thinks MILLISECONDS]

Serves a model that needs no key and has prepared answers for some tasks. The address is 127.0.0.1:9100
if left out. Connect it under Agents, Models, Connect another model:

  Address  http://127.0.0.1:9100/v1
  Model    practice

It speaks the Claude API at the same address without /v1. The server that asks it needs REACH_INSIDE=127.0.0.1.
The models practice-busy, practice-refuses and practice-cut-off go wrong in the ways that providers do.

--parts DIR   More prepared answers, tried before those that come with it. crates/practice/parts shows how they look.
--thinks N    How long it waits before each answer, so that people can follow. 0 if left out.

PRACTICE_KEY is the only key it accepts. If it is not set, it accepts any, and none.
Open its address in a browser to see what it has answers for.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["serve", ref rest @ ..] => serve(rest),
        _ => {
            println!("{HELP}");
            return if args == ["--help"] { ExitCode::SUCCESS } else { ExitCode::from(2) };
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn serve(args: &[&str]) -> Result<(), String> {
    let (mut listen, mut thinks, mut parts) = ("127.0.0.1:9100", 0, Vec::new());
    for pair in args.chunks(2) {
        match pair {
            ["--listen", at] => listen = at,
            ["--thinks", ms] => thinks = ms.parse().map_err(|_| format!("{ms} is not a number of milliseconds."))?,
            ["--parts", dir] => parts = folder(dir)?,
            _ => return Err(format!("{} is not understood.\n\n{HELP}", pair.join(" "))),
        }
    }
    parts.extend(practice::parts()?);
    let key = std::env::var("PRACTICE_KEY").unwrap_or_default();
    let provider = Provider { parts, key, thinks: Duration::from_millis(thinks) };
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let at = tokio::net::TcpListener::bind(listen).await.map_err(|e| format!("Cannot listen at {listen}: {e}"))?;
        println!("The practice model answers at http://{}.", at.local_addr().map_err(|e| e.to_string())?);
        axum::serve(at, router(provider)).await.map_err(|e| e.to_string())
    })
}

/// The parts in a folder, in the order of their names.
fn folder(dir: &str) -> Result<Vec<part::Part>, String> {
    let cannot = |e: std::io::Error| format!("Cannot read {dir}: {e}");
    let mut files = std::fs::read_dir(dir)
        .map_err(cannot)?
        .map(|f| f.map(|f| f.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(cannot)?;
    files.retain(|f| f.extension().is_some_and(|e| e == "toml"));
    files.sort();
    files
        .iter()
        .map(|f| {
            let name = f.file_stem().unwrap_or_default().to_string_lossy();
            part::read(&name, &std::fs::read_to_string(f).map_err(cannot)?)
        })
        .collect()
}
