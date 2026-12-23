//! Lists the pages in `docs/guide` and `docs/reference`, so that adding a file is all it takes.

use std::fmt::Write;
use std::path::Path;

fn main() -> std::io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs").canonicalize()?;
    let mut out = "pub const PAGES: &[(&str, &str)] = &[\n".to_owned();
    for part in ["guide", "reference"] {
        println!("cargo::rerun-if-changed={}", root.join(part).display());
        let mut files: Vec<_> = std::fs::read_dir(root.join(part))?.collect::<Result<Vec<_>, _>>()?;
        files.sort_by_key(std::fs::DirEntry::file_name);
        for f in files {
            let (path, name) = (f.path(), f.file_name());
            if let Some(name) = name.to_string_lossy().strip_suffix(".md") {
                let _ = writeln!(out, "    ({:?}, include_str!({path:?})),", format!("{part}/{name}"));
            }
        }
    }
    out.push_str("];\n");
    let to = std::env::var("OUT_DIR").map_err(std::io::Error::other)?;
    std::fs::write(Path::new(&to).join("pages.rs"), out)
}
