//! Several steps on one machine, as the one command that a step is here.

use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum After {
    #[default]
    Success,
    Failure,
    Always,
}
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub title: String,
    /// Values as the shell reads them between double quotes.
    pub env: Vec<(String, String)>,
    pub folder: Option<String>,
    pub run: String,
    pub after: After,
    /// A command that says whether it runs.
    pub only_if: Option<String>,
    pub may_fail: bool,
    /// What later parts call its outputs by.
    pub id: Option<String>,
    /// Sets something for all parts after it.
    pub lasts: bool,
}

/// Text between double quotes, where nothing in it means anything to the shell.
pub fn quoted(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        if matches!(c, '"' | '\\' | '$' | '`') {
            out.push('\\');
        }
        out.push(c);
        out
    })
}
/// One word that the shell takes as it is.
pub fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

const FILES: &str = r#"export GITHUB_ENV=$(mktemp) GITHUB_OUTPUT=$(mktemp) GITHUB_PATH=$(mktemp) GITHUB_STEP_SUMMARY=$(mktemp)
# Takes over what a step wrote to these files, for the steps after it.
take() {
  while IFS= read -r line; do case "$line" in *=*) export "${line?}" ;; esac; done < "$GITHUB_ENV"
  while IFS= read -r line; do PATH="$line:$PATH"; done < "$GITHUB_PATH"
  while IFS= read -r line; do case "$line" in *=*)
    export "$(printf %s "OUT_$1_${line%%=*}" | tr -c 'a-zA-Z0-9' _ | tr a-z A-Z)=${line#*=}" ;;
  esac; done < "$GITHUB_OUTPUT"
  : > "$GITHUB_ENV"; : > "$GITHUB_PATH"; : > "$GITHUB_OUTPUT"
}
"#;

/// `outputs` are what the whole step gives, as the shell reads them between double quotes.
pub fn write(parts: &[Part], outputs: &[(String, String)]) -> String {
    let files = ["GITHUB_ENV", "GITHUB_OUTPUT", "GITHUB_PATH", "GITHUB_STEP_SUMMARY"];
    let takes = parts.iter().any(|p| files.iter().any(|f| p.run.contains(f)));
    // Then what comes after a failure has to run as well.
    let goes_on = parts.iter().any(|p| p.after != After::Success);
    let mut out = String::new();
    if takes {
        out.push_str(FILES);
    }
    if goes_on {
        out.push_str("status=0\n");
    }
    for p in parts {
        if !out.is_empty() {
            out.push('\n');
        }
        if !p.title.is_empty() {
            let _ = writeln!(out, "# {}", p.title.replace('\n', " "));
        }
        if p.lasts {
            let _ = writeln!(out, "{}", p.run);
            continue;
        }
        let mut inside = String::new();
        for (k, v) in &p.env {
            let _ = writeln!(inside, "export {k}=\"{v}\"");
        }
        if let Some(f) = &p.folder {
            let _ = writeln!(inside, "cd \"{f}\"");
        }
        inside.push_str(p.run.trim_end());
        inside.push('\n');
        // What it does to its shell must not reach the next one.
        let leaks = ["cd ", "exit", "set ", "export ", "trap ", "shopt ", "pushd ", "alias ", "source ", ". "];
        let alone = !p.env.is_empty()
            || p.folder.is_some()
            || p.run
                .lines()
                .any(|l| leaks.iter().any(|w| l.trim_start().starts_with(w) || l.contains(&format!("&& {w}"))));
        let text = match (goes_on || p.may_fail, alone) {
            // An `if` or `||` around it would keep it from stopping at its first failure.
            (true, _) => {
                let after = if p.may_fail { "true".to_owned() } else { "status=$((status ? status : $?))".into() };
                format!("set +e\n(\nset -e\n{inside})\n{after}\nset -e\n")
            }
            (false, true) => format!("(\n{inside})\n"),
            (false, false) => inside,
        };
        let when = match (p.after, goes_on) {
            (After::Success, true) => Some("[ \"$status\" = 0 ]".to_owned()),
            (After::Failure, _) => Some("[ \"$status\" != 0 ]".to_owned()),
            _ => None,
        };
        let when: Vec<String> = when.into_iter().chain(p.only_if.clone()).collect();
        if when.is_empty() {
            out.push_str(&text);
        } else {
            let _ = write!(out, "if {}; then\n{text}fi\n", when.join(" && "));
        }
        if takes && files.iter().any(|f| p.run.contains(f)) {
            let _ = writeln!(out, "take {}", p.id.as_deref().unwrap_or("_"));
        }
    }
    for (k, v) in outputs {
        let _ = writeln!(out, "echo \"{k}={v}\" >> \"$OUTPUT\"");
    }
    if goes_on {
        out.push_str("exit $status\n");
    }
    out
}

/// Two braces in a row stand for a value of Plumbline, also where they are for another program. The
/// shell puts them together again when there are empty quotes between them. Nothing if it cannot be
/// told how they are quoted.
pub fn braces(run: &str) -> Option<String> {
    if !run.contains("{{") {
        return Some(run.to_owned());
    }
    // What the text is in: quotes, or a command in parentheses, which starts anew.
    let mut within = vec![' '];
    let mut out = String::new();
    let mut all = run.chars().peekable();
    let mut last = '\n';
    while let Some(c) = all.next() {
        let at = *within.last()?;
        out.push(c);
        match (at, c) {
            (_, '`') if at != '\'' => return None,
            (' ' | '(' | '"', '\\') => {
                out.extend(all.next());
                last = ' ';
                continue;
            }
            ('\'', '\'') | ('"', '"') | ('(', ')') => drop(within.pop()),
            (' ' | '(', '\'' | '"') => within.push(c),
            (' ' | '(' | '"', '$') if all.peek() == Some(&'(') => {
                out.extend(all.next());
                within.push('(');
            }
            ('(', '(') => within.push('('),
            (' ' | '(', '#') if last.is_whitespace() => {
                while let Some(c) = all.next_if(|c| *c != '\n') {
                    // It is only a comment.
                    out.push(if c == '{' { '(' } else { c });
                }
            }
            // The text that follows has rules of its own.
            (' ' | '(', '<') if all.peek() == Some(&'<') => return None,
            (_, '{') if all.peek() == Some(&'{') => out.push_str(if at == '"' { "\"\"" } else { "''" }),
            _ => {}
        }
        last = c;
    }
    Some(out)
}
