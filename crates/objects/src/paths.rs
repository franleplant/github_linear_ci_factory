//! Patterns that say which files something is for, as in `CODEOWNERS` files.

use crate::names::matches;

/// Whether a pattern covers a file, by the rules people know from `CODEOWNERS`:
///
/// - A pattern without a slash, such as `*.rs` or `docs`, covers that name at any depth.
/// - One with a slash starts at the top: `src/*.rs`, `/docs`.
/// - Naming a folder covers all that is in it. A slash at the end says that it has to be one.
/// - `docs/*` covers the files directly in `docs`, and `docs/**` all of them.
pub fn covers(pattern: &str, file: &str) -> bool {
    let folder = pattern.ends_with('/');
    let p = pattern.trim_end_matches('/');
    if p.trim_start_matches('/').is_empty() {
        return !pattern.is_empty();
    }
    let top = p.contains('/');
    let p = p.trim_start_matches('/');
    let anywhere = format!("**/{p}");
    let here = |path: &str| matches(p, path) || (!top && matches(&anywhere, path));
    if !folder && here(file) {
        return true;
    }
    // What ends in a star names what is in a folder, and not folders themselves.
    if !folder && p.rsplit('/').next().is_some_and(|last| last == "*") {
        return !top;
    }
    file.match_indices('/').any(|(i, _)| here(&file[..i]))
}

/// Why something cannot be a pattern, in words for whoever wrote it.
pub fn problem(pattern: &str) -> Option<&'static str> {
    if pattern.starts_with('!') {
        Some("Patterns that begin with ! are not supported. Put a line for the exception after this one.")
    } else if pattern.contains('[') {
        Some("Groups such as [ab] are not supported. Write one line for each.")
    } else if pattern.contains("//") {
        Some("There is an empty name between two slashes.")
    } else if pattern.split('/').any(|p| p.contains("**") && p != "**") {
        Some("** has to stand by itself between slashes, as in docs/**.")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_cover_what_the_usual_examples_say() {
        for (pattern, yes, no) in [
            ("*", "a a/b a/b/c", ""),
            ("/", "a a/b", ""),
            ("*.js", "a.js x/y/a.js", "a.ts x.js2"),
            ("/build/logs/", "build/logs/a build/logs/x/y", "build/logs x/build/logs/a"),
            ("docs/*", "docs/start.md", "docs/build/start.md x/docs/start.md"),
            ("apps/", "apps/a x/apps/a x/apps/y/z", "apps x/apps"),
            ("/docs/", "docs/a docs/b/c", "x/docs/a"),
            ("docs", "docs docs/a x/docs/a", "docs2/a"),
            ("**/logs", "logs/a build/logs/a deep/er/logs/b", "logs2"),
            ("/scripts/**", "scripts/a scripts/b/c", "x/scripts/a"),
            ("src/auth", "src/auth src/auth/a/b", "x/src/auth src/auth.rs"),
            ("src/*-web/", "src/my-web/a", "src/web/a"),
        ] {
            for f in yes.split_whitespace() {
                assert!(covers(pattern, f), "{pattern} covers {f}");
            }
            for f in no.split_whitespace() {
                assert!(!covers(pattern, f), "{pattern} does not cover {f}");
            }
        }
    }
}
