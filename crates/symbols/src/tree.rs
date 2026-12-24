//! Languages with a grammar.

use crate::{Kind, Language, Mention, Symbol};
use tree_sitter::{Node, Parser, Tree};

pub fn parse(l: Language, text: &str) -> Option<Tree> {
    let grammar = match l {
        Language::Rust => tree_sitter_rust::LANGUAGE,
        Language::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        Language::Tsx => tree_sitter_typescript::LANGUAGE_TSX,
        Language::JavaScript => tree_sitter_javascript::LANGUAGE,
        Language::Python => tree_sitter_python::LANGUAGE,
        Language::Go => tree_sitter_go::LANGUAGE,
        Language::Java => tree_sitter_java::LANGUAGE,
        Language::Lean => return None,
    };
    let mut p = Parser::new();
    p.set_language(&grammar.into()).ok()?;
    p.parse(text, None)
}

fn up<'a>(n: Node<'a>) -> &'a str {
    n.parent().map_or("", |p| p.kind())
}
/// What a node defines, if it defines something.
fn defines(l: Language, n: Node) -> Option<Kind> {
    use Kind::{Alias, Constant, Field, Function, Interface, Macro, Method, Module, Type, Variable};
    Some(match (l, n.kind()) {
        (Language::Rust, k) => match k {
            "function_item" | "function_signature_item" => {
                let owner = n.parent().filter(|p| p.kind() == "declaration_list").map(|p| up(p));
                if matches!(owner, Some("impl_item" | "trait_item")) { Method } else { Function }
            }
            "struct_item" | "enum_item" | "union_item" => Type,
            "trait_item" => Interface,
            "type_item" | "associated_type" => Alias,
            "mod_item" => Module,
            "const_item" | "static_item" | "enum_variant" => Constant,
            "field_declaration" => Field,
            "macro_definition" => Macro,
            _ => return None,
        },
        (Language::Python, "function_definition") => {
            let holder = if up(n) == "decorated_definition" { n.parent()? } else { n };
            if holder.parent().is_some_and(|b| b.kind() == "block" && up(b) == "class_definition") {
                Method
            } else {
                Function
            }
        }
        (Language::Python, "class_definition") => Type,
        (Language::Python, "assignment") if n.child_by_field_name("left")?.kind() == "identifier" => {
            let around = n.parent()?.parent()?;
            match around.kind() {
                "module" => Variable,
                "block" if up(around) == "class_definition" => Field,
                _ => return None,
            }
        }
        (Language::Go, k) => match k {
            "function_declaration" => Function,
            "method_declaration" | "method_elem" => Method,
            "type_spec" => match n.child_by_field_name("type")?.kind() {
                "interface_type" => Interface,
                _ => Type,
            },
            "type_alias" => Alias,
            "const_spec" => Constant,
            "var_spec" if n.parent()?.parent()?.kind() == "source_file" || up(n.parent()?) == "source_file" => Variable,
            "field_declaration" => Field,
            _ => return None,
        },
        (Language::Java, k) => match k {
            "class_declaration" | "enum_declaration" | "record_declaration" => Type,
            "interface_declaration" | "annotation_type_declaration" => Interface,
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => Method,
            "enum_constant" => Constant,
            "variable_declarator" if matches!(up(n), "field_declaration" | "constant_declaration") => Field,
            _ => return None,
        },
        (Language::TypeScript | Language::Tsx | Language::JavaScript, k) => match k {
            "function_declaration" | "generator_function_declaration" | "function_signature" => Function,
            "class_declaration" | "abstract_class_declaration" | "class" | "enum_declaration" => Type,
            "interface_declaration" => Interface,
            "type_alias_declaration" => Alias,
            "internal_module" | "module" => Module,
            "method_definition" | "method_signature" | "abstract_method_signature" => Method,
            "public_field_definition" | "field_definition" | "property_signature" => Field,
            "variable_declarator" => {
                let is = |k: &str| matches!(k, "arrow_function" | "function_expression" | "function" | "class");
                let made = n.child_by_field_name("value").is_some_and(|v| is(v.kind()));
                let place = n.parent()?.parent()?.kind();
                match (made, place) {
                    (true, _) => Function,
                    (_, "program" | "export_statement") => Variable,
                    _ => return None,
                }
            }
            _ => return None,
        },
        _ => return None,
    })
}

fn named<'a>(l: Language, n: Node<'a>) -> Option<Node<'a>> {
    let field = match (l, n.kind()) {
        (Language::Python, "assignment") => "left",
        (Language::JavaScript, "field_definition") => "property",
        _ => "name",
    };
    n.child_by_field_name(field).filter(|n| matches!(n.child_count(), 0) || n.kind().ends_with("identifier"))
}
/// What a node is around, for the names inside it, when it is no definition by itself.
fn holder(l: Language, n: Node, text: &str) -> Option<String> {
    let inner = match (l, n.kind()) {
        (Language::Rust, "impl_item") => n.child_by_field_name("type")?,
        _ => return None,
    };
    Some(plain(&text[inner.byte_range()]))
}
/// A type without what it is made of: `Vec<T>` is `Vec`.
fn plain(name: &str) -> String {
    let name = name.trim_start_matches(['*', '&', '(']);
    let end = name.find(['<', '[', ' ', ')']).unwrap_or(name.len());
    let name = &name[..end];
    name.rsplit([':', '.']).next().unwrap_or(name).to_owned()
}
/// The type a Go method belongs to, which is said beside its name and not around it.
fn receiver(n: Node, text: &str) -> Option<String> {
    let list = n.child_by_field_name("receiver").filter(|_| n.kind() == "method_declaration")?;
    let one = list.named_child(0)?.child_by_field_name("type")?;
    Some(plain(&text[one.byte_range()]))
}

pub const fn row(n: usize) -> u32 {
    n as u32 + 1
}

pub fn symbols(l: Language, text: &str) -> Vec<Symbol> {
    let Some(tree) = parse(l, text) else { return vec![] };
    let mut out = Vec::new();
    let mut inside: Vec<(usize, String)> = Vec::new();
    walk(&tree, |n, depth| {
        while inside.last().is_some_and(|(d, _)| *d >= depth) {
            inside.pop();
        }
        if let Some(h) = holder(l, n, text) {
            inside.push((depth, h));
        }
        let (Some(kind), Some(name)) = (defines(l, n), named(l, n)) else { return };
        let written = text[name.byte_range()].to_owned();
        let mut within: Vec<String> = inside.iter().map(|i| i.1.clone()).collect();
        within.extend(receiver(n, text));
        // What stands before a definition as part of it, such as `export` or a decorator.
        let mut whole = n;
        while let Some(p) = whole.parent()
            && matches!(
                p.kind(),
                "export_statement" | "decorated_definition" | "lexical_declaration" | "variable_declaration"
            )
            && p.named_child_count() <= 2
        {
            whole = p;
        }
        out.push(Symbol {
            name: written.clone(),
            kind,
            inside: within,
            line: row(name.start_position().row),
            from: row(whole.start_position().row),
            to: row(whole.end_position().row),
        });
        inside.push((depth, written));
    });
    out
}

pub fn mentions(l: Language, text: &str, name: &str) -> Vec<Mention> {
    // Most files do not have it at all, and reading them is what takes time.
    if !text.contains(name) {
        return vec![];
    }
    let Some(tree) = parse(l, text) else { return vec![] };
    let mut out = Vec::new();
    walk(&tree, |n, _| {
        if n.child_count() == 0 && n.kind().ends_with("identifier") && &text[n.byte_range()] == name {
            let start = n.start_byte() - n.start_position().column;
            let column = text[start..n.start_byte()].chars().count() as u32;
            out.push(Mention { line: row(n.start_position().row), column });
        }
    });
    out
}

/// Every node, each before what is inside it. Code can be nested deeper than a program's own
/// calls, so this keeps no trail of them.
pub fn walk(tree: &Tree, mut see: impl FnMut(Node, usize)) {
    let mut c = tree.walk();
    let mut depth = 0;
    loop {
        see(c.node(), depth);
        if c.goto_first_child() {
            depth += 1;
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                return;
            }
            depth -= 1;
        }
    }
}
