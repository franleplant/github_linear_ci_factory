//! Repository tasks: `cargo xtask generate [--check]` and `cargo xtask evidence [--complete]`.

mod evidence;
mod typescript;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes files that come from the registry, or with `check` says which are out of date.
fn generate(check: bool) -> Result<String, String> {
    let path = root().join("web/src/api/ops.gen.ts");
    let new = typescript::client(&keel_app::registry())?;
    if read(&path).ok().as_ref() == Some(&new) {
        return Ok("Generated files are up to date.".into());
    }
    if check {
        return Err("web/src/api/ops.gen.ts is out of date. Run `cargo xtask generate` and commit it.".into());
    }
    std::fs::write(&path, new).map_err(|e| e.to_string())?;
    Ok("Wrote web/src/api/ops.gen.ts.".into())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let result = match args.first().map(String::as_str) {
        Some("generate") => generate(has("--check")),
        Some("evidence") => evidence::check(has("--complete")),
        _ => Err("cargo xtask generate [--check] | evidence [--complete]".into()),
    };
    match result {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
