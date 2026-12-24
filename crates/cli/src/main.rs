use std::io::{stderr, stdin, stdout};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    if let [first, which] = args.as_slice()
        && first == "connect"
        && !which.starts_with("--")
    {
        return ExitCode::from(cli::let_in(which, &mut stderr(), &env));
    }
    let mut io =
        cli::Io { input: &mut stdin().lock(), out: &mut stdout().lock(), err: &mut stderr().lock(), env: &env };
    ExitCode::from(cli::run(&args, &mut io))
}
