use std::io::{stderr, stdin, stdout};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut io = cli::Io {
        input: &mut stdin().lock(),
        out: &mut stdout().lock(),
        err: &mut stderr().lock(),
        env: &|name| std::env::var(name).ok().filter(|v| !v.is_empty()),
    };
    ExitCode::from(cli::run(&args, &mut io))
}
