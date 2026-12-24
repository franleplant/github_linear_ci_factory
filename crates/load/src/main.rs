//! Fills an installation to a size and measures how fast it answers there (QUAL-1 to QUAL-3).
//! `docs/MEASUREMENTS.md` says how to run it and what came out.
//!
//! Everything is made by the operations people and agents use, so what is measured is what they
//! would have. Filling can be repeated with larger numbers, and only adds what is missing.

// A tool that measures time. Stopping loudly is right for it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

mod fill;
mod measure;
mod runs;

use std::collections::BTreeMap;

#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

const HELP: &str = "\
load fill [--people N] [--agents N] [--teams N] [--repositories N] [--channels N] [--tickets N] [--messages N]
    Adds what is missing to the organization `load` in the database at DATABASE_URL.
load measure --url ADDRESS,ADDRESS [--pages N] [--rate N] [--seconds N]
    Opens pages on running servers and asks N things a second, as people and agents do. Prints how many
    milliseconds the answers took.
load runs --url ADDRESS,ADDRESS [--runs N] [--seconds N] [--rate N]
    Starts N runs of a workflow with N events a second, and does what machines do, for so many seconds each.";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options: BTreeMap<String, String> =
        args.iter().skip(1).zip(args.iter().skip(2)).step_by(2).map(|(k, v)| (k.clone(), v.clone())).collect();
    let number = |name: &str, otherwise: usize| {
        options.get(name).map_or(otherwise, |v| v.parse().unwrap_or_else(|_| panic!("{name} is a number")))
    };
    let servers =
        || options.get("--url").expect("--url says which servers").split(',').map(str::to_owned).collect::<Vec<_>>();
    match args.first().map(String::as_str) {
        Some("fill") => fill::fill(&fill::Size {
            people: number("--people", 1000),
            agents: number("--agents", 5000),
            teams: number("--teams", 50),
            repositories: number("--repositories", 2000),
            channels: number("--channels", 500),
            tickets: number("--tickets", 0),
            messages: number("--messages", 0),
        }),
        Some("measure") => measure::measure(&measure::Plan {
            servers: servers(),
            pages: number("--pages", 1000),
            rate: number("--rate", 100),
            seconds: number("--seconds", 20),
        }),
        Some("runs") => runs::measure(&runs::Plan {
            servers: servers(),
            runs: number("--runs", 500),
            seconds: number("--seconds", 60),
            rate: number("--rate", 20),
        }),
        _ => println!("{HELP}"),
    }
}

pub const ORG: &str = "load";

/// The secret of the nth person or agent. This is for measuring and guards nothing.
pub fn secret(kind: &str, n: usize) -> String {
    format!("{kind}-{n}-{}", "0".repeat(40))
}

/// Words with the uneven frequencies that real text has. The same for the same `seed`.
pub fn words(seed: usize, count: usize) -> String {
    const START: [&str; 16] = [
        "pay", "log", "sign", "queue", "test", "build", "merge", "chat", "run", "plan", "read", "note", "deploy",
        "file", "mail", "key",
    ];
    const END: [&str; 8] = ["ing", "er", "s", "ed", " fails", " again", "", " late"];
    let mut out = Vec::new();
    let mut x = seed as u64 ^ 0x9e37_79b9_7f4a_7c15;
    for n in 0..count {
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb) ^ (n as u64);
        let r = (x >> 32) as usize;
        // Every tenth word is one of 40,000, and the others are common.
        out.push(if r.is_multiple_of(10) {
            format!("item{}", (r / 10) % 40_000)
        } else {
            format!("{}{}", START[(r / 10) % 16], END[(r / 160) % 8])
        });
    }
    out.join(" ")
}
