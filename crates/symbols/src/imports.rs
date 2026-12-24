//! What a file names of other files and packages, as it is written there.

use crate::tree::{parse, row, walk};
use crate::{Import, LARGEST, Language, lean};
use tree_sitter::Node;

/// What a file asks for from elsewhere, each thing once, with the first line that does.
pub fn imports(path: &str, text: &str) -> Vec<Import> {
    let Some(l) = Language::of(path).filter(|_| text.len() <= LARGEST) else { return vec![] };
    let mut out: Vec<Import> = Vec::new();
    let mut add = |line: u32, name: &str| {
        let name: String = name.chars().filter(|c| !c.is_whitespace()).collect();
        if !name.is_empty() && !out.iter().any(|i| i.name == name) {
            out.push(Import { name, line });
        }
    };
    if l == Language::Lean {
        for (n, line) in (1..).zip(lean::code_only(text).lines()) {
            let line = line.trim_start().trim_start_matches("public ").trim_start_matches("meta ");
            if let Some(names) = line.strip_prefix("import ") {
                names.split_whitespace().filter(|n| *n != "all").for_each(|name| add(n, name));
            }
        }
        return out;
    }
    let Some(tree) = parse(l, text) else { return vec![] };
    let of = |n: Node| &text[n.byte_range()];
    walk(&tree, |n, _| {
        let line = row(n.start_position().row);
        match (l, n.kind()) {
            (Language::Rust, "use_declaration") => {
                if let Some(a) = n.child_by_field_name("argument") {
                    spread("", of(a), &mut |name| add(line, name));
                }
            }
            // A path written where it is used, such as `search::merge(…)`.
            (Language::Rust, "scoped_identifier" | "scoped_type_identifier") => {
                let part_of_another = n.parent().is_some_and(|p| {
                    p.kind().starts_with("scoped_")
                        || matches!(p.kind(), "use_declaration" | "use_list" | "use_as_clause")
                });
                if !part_of_another {
                    add(line, of(n).split('<').next().unwrap_or_default().trim_end_matches(':'));
                }
            }
            (Language::TypeScript | Language::Tsx | Language::JavaScript, "import_statement" | "export_statement") => {
                if let Some(s) = n.child_by_field_name("source") {
                    add(line, of(s).trim_matches(['"', '\'']));
                }
            }
            // `import("…")` and `require("…")`.
            (Language::TypeScript | Language::Tsx | Language::JavaScript, "call_expression") => {
                let called = n.child_by_field_name("function").map(of);
                let first = n.child_by_field_name("arguments").and_then(|a| a.named_child(0));
                if let (Some("import" | "require"), Some(s)) = (called, first.filter(|s| s.kind() == "string")) {
                    add(line, of(s).trim_matches(['"', '\'']));
                }
            }
            (Language::Python, "import_statement") => {
                for part in of(n).trim_start_matches("import").split(',') {
                    add(line, part.split(" as ").next().unwrap_or_default());
                }
            }
            (Language::Python, "import_from_statement") => {
                let Some(from) = n.child_by_field_name("module_name") else { return };
                let base = of(from);
                let mut c = n.walk();
                let mut any = false;
                for name in n.children_by_field_name("name", &mut c) {
                    any = true;
                    let name = name.child_by_field_name("name").unwrap_or(name);
                    let between = if base.ends_with('.') { "" } else { "." };
                    add(line, &format!("{base}{between}{}", of(name)));
                }
                if !any {
                    add(line, base);
                }
            }
            (Language::Go, "import_spec") => {
                if let Some(p) = n.child_by_field_name("path") {
                    add(line, of(p).trim_matches(['"', '`']));
                }
            }
            (Language::Java, "import_declaration") => {
                let what = of(n).trim_start_matches("import").trim().trim_start_matches("static ");
                add(line, what.trim_end_matches(';').trim_end_matches(".*"));
            }
            _ => {}
        }
    });
    out
}

/// Each path in a `use` with lists in it: `a::{b, c::{d, e}}` is `a::b`, `a::c::d` and `a::c::e`.
fn spread(before: &str, text: &str, add: &mut dyn FnMut(&str)) {
    let text = text.trim().trim_start_matches("::");
    let Some((head, rest)) = text.split_once('{') else {
        let name = text.split(" as ").next().unwrap_or_default().trim_end_matches("::*").trim_end_matches("::self");
        let bare = matches!(name, "*" | "self" | "");
        let whole = if bare { before.trim_end_matches("::").to_owned() } else { format!("{before}{name}") };
        return add(&whole);
    };
    let before = format!("{before}{}", head.trim());
    let rest = rest.trim_end().strip_suffix('}').unwrap_or(rest);
    let (mut deep, mut from) = (0_usize, 0);
    for (i, c) in rest.char_indices() {
        match c {
            '{' => deep += 1,
            '}' => deep = deep.saturating_sub(1),
            ',' if deep == 0 => {
                spread(&before, &rest[from..i], add);
                from = i + 1;
            }
            _ => {}
        }
    }
    if !rest[from..].trim().is_empty() {
        spread(&before, &rest[from..], add);
    }
}
