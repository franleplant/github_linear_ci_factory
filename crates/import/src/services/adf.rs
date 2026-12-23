//! The document format of Atlassian, as Markdown.

use serde_json::Value;

pub fn markdown(doc: &Value) -> String {
    // Older texts are plain.
    if let Some(s) = doc.as_str() {
        return s.trim().to_owned();
    }
    blocks(&doc["content"]).trim().to_owned()
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn blocks(content: &Value) -> String {
    list(content).map(block).filter(|b| !b.trim().is_empty()).collect::<Vec<_>>().join("\n\n")
}
/// Every line but the first after `rest`, and the first after `first`.
fn behind(text: &str, first: &str, rest: &str) -> String {
    let lines = text.lines().enumerate();
    lines
        .map(|(i, l)| format!("{}{l}", if i == 0 { first } else { rest }).trim_end().to_owned())
        .collect::<Vec<_>>()
        .join("\n")
}
fn items(content: &Value, mark: impl Fn(usize, &Value) -> String) -> String {
    let one = |(i, item): (usize, &Value)| {
        let mark = mark(i, item);
        // Nested lists of tasks have no item around them.
        let inside = if item["type"] == "taskItem" { inline(&item["content"]) } else { tight(&item["content"]) };
        behind(&inside, &mark, &" ".repeat(mark.len()))
    };
    list(content).enumerate().map(one).collect::<Vec<_>>().join("\n")
}
/// What a list item holds: a paragraph and maybe a list, without empty lines between them.
fn tight(content: &Value) -> String {
    list(content).map(block).collect::<Vec<_>>().join("\n")
}

fn block(n: &Value) -> String {
    let inside = &n["content"];
    match n["type"].as_str().unwrap_or_default() {
        "paragraph" => inline(inside),
        "heading" => {
            let level = n["attrs"]["level"].as_u64().unwrap_or(1).clamp(1, 6) as usize;
            format!("{} {}", "#".repeat(level), inline(inside))
        }
        "bulletList" => items(inside, |_, _| "- ".into()),
        "orderedList" => {
            let from = n["attrs"]["order"].as_u64().unwrap_or(1) as usize;
            items(inside, |i, _| format!("{}. ", from + i))
        }
        "taskList" | "decisionList" => {
            items(inside, |_, t| if t["attrs"]["state"] == "DONE" { "- [x] " } else { "- [ ] " }.into())
        }
        "codeBlock" => {
            let code: String = list(inside).filter_map(|t| t["text"].as_str()).collect();
            // Longer than any row of them inside.
            let mut fence = "```".to_owned();
            while code.contains(&fence) {
                fence.push('`');
            }
            format!("{fence}{}\n{code}\n{fence}", n["attrs"]["language"].as_str().unwrap_or_default())
        }
        "blockquote" | "panel" => behind(&blocks(inside), "> ", "> "),
        "expand" | "nestedExpand" => {
            let title = n["attrs"]["title"].as_str().unwrap_or_default();
            let gap = if title.is_empty() { String::new() } else { format!("**{title}**\n\n") };
            gap + &blocks(inside)
        }
        "rule" => "---".into(),
        "table" => table(inside),
        "mediaSingle" | "mediaGroup" => list(inside).map(inline_one).collect::<Vec<_>>().join(" "),
        "text" => inline_one(n),
        _ if inside.is_array() => blocks(inside),
        _ => inline_one(n),
    }
}
fn table(rows: &Value) -> String {
    let cells = |row: &Value| -> Vec<String> {
        list(&row["content"])
            .map(|c| blocks(&c["content"]).replace("\n\n", "<br>").replace('\n', "<br>").replace('|', "\\|"))
            .collect()
    };
    let rows: Vec<Vec<String>> = list(rows).map(cells).collect();
    let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = Vec::new();
    for (i, mut row) in rows.into_iter().enumerate() {
        row.resize(wide, String::new());
        out.push(format!("| {} |", row.join(" | ")));
        if i == 0 {
            out.push(format!("|{}", " --- |".repeat(wide)));
        }
    }
    out.join("\n")
}

fn inline(content: &Value) -> String {
    list(content).map(inline_one).collect()
}
fn inline_one(n: &Value) -> String {
    let a = &n["attrs"];
    let of = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    match n["type"].as_str().unwrap_or_default() {
        "text" => marked(n),
        "hardBreak" => "\n".into(),
        "mention" => {
            let name = of(&a["text"]);
            if name.starts_with('@') { name } else { format!("@{name}") }
        }
        "emoji" => a["text"].as_str().or(a["shortName"].as_str()).unwrap_or_default().to_owned(),
        "inlineCard" | "blockCard" | "embedCard" => of(&a["url"]),
        "status" => format!("**{}**", of(&a["text"])),
        "date" => {
            let at = a["timestamp"].as_str().and_then(|t| t.parse::<i64>().ok()).unwrap_or(0);
            jiff::Timestamp::from_millisecond(at).map(|t| t.strftime("%Y-%m-%d").to_string()).unwrap_or_default()
        }
        "media" => {
            let name = a["alt"].as_str().filter(|s| !s.is_empty()).unwrap_or("file");
            format!("[{name}, in Jira]")
        }
        _ => inline(&n["content"]),
    }
}
fn marked(n: &Value) -> String {
    let text = n["text"].as_str().unwrap_or_default();
    let has = |mark: &str| list(&n["marks"]).find(|m| m["type"] == mark);
    // Spaces do not belong inside a mark: `** a**` is not bold.
    let (inner, start) = (text.trim(), text.len() - text.trim_start().len());
    if inner.is_empty() {
        return text.into();
    }
    let end = &text[start + inner.len()..];
    let mut out = inner.to_owned();
    if has("code").is_some() {
        out = if out.contains('`') { format!("`` {out} ``") } else { format!("`{out}`") };
    }
    for (mark, with) in [("strong", "**"), ("em", "_"), ("strike", "~~")] {
        if has(mark).is_some() {
            out = format!("{with}{out}{with}");
        }
    }
    if let Some(to) = has("link").and_then(|m| m["attrs"]["href"].as_str())
        && to != inner
    {
        out = format!("[{out}]({to})");
    }
    format!("{}{out}{end}", &text[..start])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_document_keeps_its_structure() {
        let t = |s: &str| json!({ "type": "text", "text": s });
        let p = |c: Value| json!({ "type": "paragraph", "content": c });
        let item = |c: Value| json!({ "type": "listItem", "content": c });
        let doc = json!({ "type": "doc", "version": 1, "content": [
            { "type": "heading", "attrs": { "level": 2 }, "content": [t("Why")] },
            p(json!([t("It is "), { "type": "text", "text": "slow ", "marks": [{ "type": "strong" }] }, t("on "),
                { "type": "text", "text": "phones", "marks": [{ "type": "link", "attrs": { "href": "https://x.org" } }] },
                { "type": "hardBreak" }, { "type": "mention", "attrs": { "id": "1", "text": "@Ada" } }])),
            { "type": "bulletList", "content": [
                item(json!([p(json!([t("one")])), { "type": "orderedList", "content": [item(json!([p(json!([t("deep")]))]))] }])),
                item(json!([p(json!([t("two")]))])),
            ] },
            { "type": "codeBlock", "attrs": { "language": "sh" }, "content": [t("ls ```")] },
            { "type": "taskList", "content": [
                { "type": "taskItem", "attrs": { "state": "DONE" }, "content": [t("done")] },
                { "type": "taskItem", "attrs": { "state": "TODO" }, "content": [t("open")] },
            ] },
            { "type": "panel", "content": [p(json!([t("Careful.")])), p(json!([t("Really.")]))] },
            { "type": "table", "content": [
                { "type": "tableRow", "content": [{ "type": "tableHeader", "content": [p(json!([t("a|b")]))] }, { "type": "tableHeader", "content": [p(json!([t("c")]))] }] },
                { "type": "tableRow", "content": [{ "type": "tableCell", "content": [p(json!([t("1")]))] }] },
            ] },
            { "type": "somethingNew", "content": [p(json!([t("Still read.")]))] },
        ] });
        let want = "## Why\n\nIt is **slow** on [phones](https://x.org)\n@Ada\n\n- one\n  1. deep\n- two\n\n````sh\nls ```\n````\n\n- [x] done\n- [ ] open\n\n> Careful.\n>\n> Really.\n\n| a\\|b | c |\n| --- | --- |\n| 1 |  |\n\nStill read.";
        assert_eq!(markdown(&doc), want);
        assert_eq!(markdown(&json!("Plain")), "Plain");
        assert_eq!(markdown(&Value::Null), "");
    }
}
