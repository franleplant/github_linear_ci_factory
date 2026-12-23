//! What `bd export` writes: a file with one issue in JSON on each line.

use super::when;
use crate::item::*;
use serde::Deserialize;
use std::collections::BTreeSet;

/// Lines read at a time.
const LINES: usize = 500;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Issue {
    #[serde(rename = "_type")]
    record: String,
    id: String,
    title: String,
    description: String,
    design: String,
    acceptance_criteria: String,
    notes: String,
    status: String,
    priority: Option<i64>,
    issue_type: String,
    assignee: String,
    owner: String,
    estimated_minutes: Option<u64>,
    created_at: String,
    created_by: String,
    updated_at: String,
    closed_at: Option<String>,
    close_reason: String,
    due_at: Option<String>,
    defer_until: Option<String>,
    external_ref: Option<String>,
    labels: Option<Vec<String>>,
    dependencies: Option<Vec<Dependency>>,
    comments: Option<Vec<Said>>,
    ephemeral: bool,
    is_template: bool,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Dependency {
    issue_id: String,
    depends_on_id: String,
    #[serde(rename = "type")]
    kind: String,
    created_at: String,
    created_by: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Said {
    id: serde_json::Value,
    author: String,
    text: String,
    created_at: String,
}

/// The issues from line `after` on. The error is for whoever chose the file.
pub fn read(file: &str, after: Option<&str>) -> Result<Batch, String> {
    let from: usize = after.and_then(|a| a.parse().ok()).unwrap_or(0);
    let mut out = Batch::default();
    let mut people = BTreeSet::new();
    let mut lines = file.lines().enumerate().skip(from);
    for (n, line) in lines.by_ref().take(LINES) {
        // Some editors put a mark at the start of a file.
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str::<Issue>(line) {
            Ok(i) if !i.record.is_empty() && i.record != "issue" => out.missed.push(missed(
                &format!("line {}", n + 1),
                &format!("This is a {} of Beads and not work to do.", i.record),
                Some("Give what agents have to remember to the memory of the team."),
            )),
            Ok(i) if !i.id.is_empty() => issue(i, &mut out, &mut people),
            Ok(_) => out.missed.push(missed(&format!("line {}", n + 1), "It has no id.", None)),
            Err(e) if n == 0 => {
                return Err(format!(
                    "This is not an export of Beads: {e}. Run `bd export -o issues.jsonl` and choose the file it writes."
                ));
            }
            Err(e) => out.missed.push(missed(
                &format!("line {}", n + 1),
                &format!("It cannot be read: {e}."),
                Some("Export again and repeat the import."),
            )),
        }
    }
    let read = from + LINES;
    out.next = (file.lines().count() > read).then(|| read.to_string());
    Ok(out)
}

fn missed(key: &str, why: &str, instead: Option<&str>) -> Missed {
    Missed { key: key.into(), part: None, why: why.into(), instead: instead.map(Into::into) }
}
fn first_ten(s: &Option<String>) -> Option<String> {
    s.as_ref().and_then(|s| s.get(..10)).map(Into::into)
}

fn issue(i: Issue, out: &mut Batch, seen: &mut BTreeSet<String>) {
    if i.status == "tombstone" {
        return;
    }
    if i.is_template {
        let instead = "Create a template with the same steps in the team's settings.";
        out.missed.push(missed(&i.id, "It is a template and not work to do.", Some(instead)));
        return;
    }
    if i.ephemeral {
        let why = "Beads marks it as passing: it is not kept there either.";
        out.missed.push(missed(&i.id, why, None));
        return;
    }
    let mut person = |name: &str| {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let key = format!("beads:{name}");
        if seen.insert(key.clone()) {
            let email = (name.contains('@') && !name.contains(' ')).then(|| name.to_lowercase());
            out.people.push(Person { key: key.clone(), name: name.into(), email });
        }
        Some(key)
    };
    let updated = when(&i.updated_at);
    let at = when(&i.created_at).or(updated).unwrap_or(0);
    let by = person(if i.created_by.is_empty() { &i.owner } else { &i.created_by });
    let prefix = i.id.rsplit_once('-').map(|(p, _)| format!("{p}-")).unwrap_or_default();

    let mut description = i.description.trim().to_owned();
    let mut also = |title: &str, text: &str| {
        if !text.trim().is_empty() {
            let gap = if description.is_empty() { "" } else { "\n\n" };
            description = format!("{description}{gap}## {title}\n\n{}", text.trim());
        }
    };
    also("Design", &i.design);
    also("Notes", &i.notes);
    if let Some(m) = i.estimated_minutes.filter(|m| *m > 0) {
        also("Estimate in Beads", &format!("{m} minutes"));
    }
    if let Some(r) = &i.external_ref {
        also("Reference", r);
    }
    let put_off = i.defer_until.as_deref().and_then(when);
    let (stage, status) = match i.status.as_str() {
        "in_progress" | "hooked" => (Stage::InProgress, None),
        "closed" => (Stage::Done, None),
        "blocked" => (Stage::NotStarted, Some("Blocked".to_owned())),
        // With a date it comes back by itself.
        "deferred" if put_off.is_none() => (Stage::Backlog, None),
        "open" | "deferred" | "" => (Stage::NotStarted, None),
        "pinned" => (Stage::Backlog, Some("Pinned".to_owned())),
        other => (Stage::NotStarted, Some(other.replace('_', " "))),
    };
    let ticket = Ticket {
        criteria: criteria(&i.acceptance_criteria),
        kind: i.issue_type,
        stage,
        status,
        priority: i.priority.and_then(|p| u8::try_from(p).ok()).unwrap_or(2).min(4),
        assignee: person(&i.assignee),
        labels: i.labels.unwrap_or_default(),
        due: first_ten(&i.due_at),
        put_off,
        reason: Some(i.close_reason).filter(|r| !r.trim().is_empty()),
        closed_at: i.closed_at.as_deref().and_then(when).or(updated.filter(|_| stage == Stage::Done)),
        title: i.title,
        description,
        ..Ticket::default()
    };
    let texts = [&ticket.description].into_iter().chain(&ticket.criteria);
    let mentions = texts.flat_map(|t| mentions(t, &prefix)).filter(|(m, _)| *m != i.id);
    let mentions = mentions.collect::<BTreeSet<_>>().into_iter().collect();
    let comments = i.comments.unwrap_or_default();
    let mut items = vec![Item {
        key: i.id.clone(),
        names: vec![],
        url: None,
        by,
        at,
        mentions,
        data: Data::Ticket(Box::new(ticket)),
    }];
    for (n, c) in comments.into_iter().enumerate() {
        // Older versions counted comments, newer ones give each an identifier of its own.
        let id = match &c.id {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Number(n) => n.to_string(),
            _ => n.to_string(),
        };
        items.push(Item {
            key: format!("{}#{id}", i.id),
            names: vec![],
            url: None,
            by: person(&c.author),
            at: when(&c.created_at).unwrap_or(at),
            mentions: mentions_of(&c.text, &prefix),
            data: Data::Comment(Comment { on: i.id.clone(), text: c.text, ..Comment::default() }),
        });
    }
    let mut left = Vec::new();
    for d in i.dependencies.unwrap_or_default() {
        let from = if d.issue_id.is_empty() { i.id.clone() } else { d.issue_id };
        let to = d.depends_on_id;
        let mut leave = |why: &str, instead: &str| {
            let part = Some(format!("{} {to}", d.kind));
            left.push(Missed { key: from.clone(), part, why: why.into(), instead: Some(instead.into()) });
        };
        let kind = match d.kind.as_str() {
            _ if to.starts_with("external:") => {
                leave(
                    "What it waits for is in another project of Beads.",
                    "Import that project too, then link the two.",
                );
                continue;
            }
            "" | "blocks" => Link::BlockedBy,
            "parent-child" => Link::ChildOf,
            "related" | "relates-to" | "replies-to" => Link::RelatedTo,
            "discovered-from" => Link::FoundWhile,
            "supersedes" => Link::Replaces,
            "duplicates" => Link::DuplicateOf,
            "conditional-blocks" => {
                leave(
                    "Tickets cannot wait for another one to fail.",
                    "Make a workflow that starts when the other ticket is cancelled.",
                );
                continue;
            }
            "waits-for" => {
                leave(
                    "Tickets cannot wait for whatever another one will create.",
                    "Make the created tickets parts of one, and wait for that.",
                );
                continue;
            }
            _ => {
                leave("Plumbline has no link of this kind.", "Say it in the description, or link them as related.");
                continue;
            }
        };
        items.push(Item {
            key: format!("{from} {} {to}", if d.kind.is_empty() { "blocks" } else { &d.kind }),
            names: vec![],
            url: None,
            by: person(&d.created_by),
            at: when(&d.created_at).unwrap_or(at),
            mentions: vec![],
            data: Data::Link { from, to, kind },
        });
    }
    out.items.extend(items);
    out.missed.extend(left);
}

/// Each point of a list, or all of it as one.
fn criteria(text: &str) -> Vec<String> {
    let point = |l: &str| {
        let l = l.trim();
        let rest = l.strip_prefix("- ").or(l.strip_prefix("* ")).or_else(|| {
            let (n, rest) = l.split_once(['.', ')'])?;
            (!n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).then_some(rest)
        })?;
        let rest = rest.trim();
        let rest = ["[ ]", "[x]", "[X]"].iter().find_map(|b| rest.strip_prefix(b)).unwrap_or(rest);
        Some(rest.trim().to_owned())
    };
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let points: Option<Vec<String>> = lines.iter().map(|l| point(l)).collect();
    match points {
        Some(all) => all.into_iter().filter(|p| !p.is_empty()).collect(),
        None => vec![text.trim().to_owned()],
    }
}

/// Words that look like issues of the same project.
fn mentions(text: &str, prefix: &str) -> BTreeSet<(String, String)> {
    if prefix.is_empty() {
        return BTreeSet::new();
    }
    let words = text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '.' | '_')));
    let ids = words.map(|w| w.trim_matches('.')).filter(|w| w.len() > prefix.len() && w.starts_with(prefix));
    ids.map(|w| (w.to_owned(), w.to_owned())).collect()
}
fn mentions_of(text: &str, prefix: &str) -> Vec<(String, String)> {
    mentions(text, prefix).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn criteria_are_points_or_one_text() {
        assert_eq!(criteria("- [ ] a\n\n* b\n2. c"), ["a", "b", "c"]);
        assert_eq!(criteria("It works.\n- a"), ["It works.\n- a"]);
        assert!(criteria("  ").is_empty());
    }
    #[test]
    fn only_issues_of_the_project_are_mentions() {
        let found = mentions_of("See bd-a1b2.1, (bd-c3) and bd-. Not abd-c3 or other-1.", "bd-");
        assert_eq!(found.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["bd-a1b2.1", "bd-c3"]);
    }
    #[test]
    fn a_file_that_is_something_else_is_refused_and_a_broken_line_is_not() {
        assert!(read("<html>", None).is_err());
        let b =
            read("{\"id\":\"bd-1\",\"title\":\"A\",\"created_at\":\"2026-01-02T03:04:05.123456Z\"}\nnonsense", None);
        let b = b.unwrap_or_default();
        assert_eq!((b.items.len(), b.missed.len()), (1, 1));
        assert_eq!(b.items[0].at, 1_767_323_045_123);
    }
}
