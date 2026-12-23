//! Linear, through its GraphQL interface with a personal key. Each part is one page: projects first,
//! then cycles, tickets, comments, and links.

use super::{Out, Trouble, day, when};
use crate::item::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const ADDRESS: &str = "https://api.linear.app";
const PARTS: [&str; 5] = ["projects", "cycles", "issues", "comments", "issueRelations"];
/// Fields of someone. People from outside a workspace, such as those writing in a shared channel,
/// are of another kind there.
const WHO: &str = "id name email";
/// Items on a page. A page that is too long is asked for again with fewer.
const PAGE: usize = 50;

pub fn read(o: &Out, teams: &[String], after: Option<&str>) -> Result<Batch, Trouble> {
    let (part, cursor) = after.and_then(|a| a.split_once(' ')).unwrap_or((PARTS[0], ""));
    let at = PARTS.iter().position(|p| *p == part).unwrap_or(0);
    let part = PARTS[at];
    let page = ask(o, part, teams, cursor, PAGE)?;
    let mut out = Batch::default();
    let mut people = People::default();
    for n in list(&page["nodes"]) {
        match part {
            "projects" => out.items.push(project(n, &mut people)),
            "cycles" => out.items.extend(cycle(n)),
            "issues" => issue(n, &mut out, &mut people),
            "comments" => comment(n, &mut out, &mut people),
            _ => out.items.extend(relation(n, teams)),
        }
    }
    out.people = people.all;
    let more = page["pageInfo"]["hasNextPage"] == true;
    out.next = match page["pageInfo"]["endCursor"].as_str() {
        Some(c) if more => Some(format!("{part} {c}")),
        _ => PARTS.get(at + 1).map(|p| format!("{p} ")),
    };
    Ok(out)
}

fn ask(o: &Out, part: &str, teams: &[String], cursor: &str, most: usize) -> Result<Value, Trouble> {
    let given = !teams.is_empty();
    let (filter, fields) = match part {
        "projects" => (
            "accessibleTeams: { some: { key: { in: $teams } } }",
            format!(
                "id name url description content createdAt startDate targetDate status {{ type }} \
                 creator {{ {WHO} }} lead {{ {WHO} }} projectMilestones(first: 50) {{ nodes {{ id name targetDate }} }}"
            ),
        ),
        "cycles" => ("team: { key: { in: $teams } }", "id number name startsAt endsAt createdAt".into()),
        "issues" => (
            "team: { key: { in: $teams } }",
            format!(
                "id identifier previousIdentifiers url title description priority estimate dueDate createdAt \
                 completedAt canceledAt snoozedUntilAt trashed state {{ name type }} labels(first: 30) {{ nodes {{ name }} }} \
                 creator {{ {WHO} }} externalUserCreator {{ {WHO} }} botActor {{ name userDisplayName }} assignee {{ {WHO} }} \
                 project {{ id }} projectMilestone {{ id }} cycle {{ id }} parent {{ id }} \
                 attachments(first: 20) {{ nodes {{ title url }} }}"
            ),
        ),
        "comments" => (
            "issue: { team: { key: { in: $teams } } }",
            format!(
                "id url body createdAt parentId issue {{ id }} user {{ {WHO} }} externalUser {{ {WHO} }} \
                 botActor {{ name userDisplayName }}"
            ),
        ),
        // These cannot be asked for by team.
        _ => ("", "id type createdAt issue { id team { key } } relatedIssue { id }".into()),
    };
    let filtered = given && !filter.is_empty();
    let query = format!(
        "query({}$after: String) {{ {part}(first: {most}, after: $after, includeArchived: true{}) \
         {{ nodes {{ {fields} }} pageInfo {{ hasNextPage endCursor }} }} }}",
        if filtered { "$teams: [String!], " } else { "" },
        if filtered { format!(", filter: {{ {filter} }}") } else { String::new() },
    );
    let mut variables = json!({ "after": (!cursor.is_empty()).then_some(cursor) });
    if filtered {
        variables["teams"] = json!(teams);
    }
    let answer =
        o.post("/graphql", &[("Authorization", &o.key)], &json!({ "query": query, "variables": variables }))?;
    let Ok(body) = serde_json::from_str::<Value>(&answer.body) else {
        if answer.status == 200 && most > 1 {
            // Cut off, because so much is not taken in at once.
            return ask(o, part, teams, cursor, most / 4 + 1);
        }
        return Err(Trouble::of(&answer, "Linear"));
    };
    let first = &body["errors"][0];
    if !first.is_null() {
        let code = first["extensions"]["code"].as_str().unwrap_or_default();
        let kind = first["extensions"]["type"].as_str().unwrap_or_default();
        let said = first["message"].as_str().unwrap_or("no reason");
        return Err(match () {
            _ if code == "RATELIMITED" || kind == "ratelimited" => Trouble::Later("Linear asks to wait.".into()),
            _ if answer.status == 401 || code.contains("AUTHENTICATION") => {
                Trouble::Never("Linear does not accept this key. Make a new one there and start again.".into())
            }
            _ => Trouble::Never(format!("Linear refused to say what it has: {said}.")),
        });
    }
    if answer.status != 200 {
        return Err(Trouble::of(&answer, "Linear"));
    }
    Ok(body["data"][part].clone())
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
fn some(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(Into::into)
}
fn time(v: &Value) -> Option<u64> {
    v.as_str().and_then(when)
}

#[derive(Default)]
struct People {
    seen: BTreeSet<String>,
    all: Vec<Person>,
}
impl People {
    fn one(&mut self, v: &Value) -> Option<String> {
        let id = v["id"].as_str()?;
        self.keep(format!("linear:{id}"), text(&v["name"]), some(&v["email"]))
    }
    fn keep(&mut self, key: String, name: String, email: Option<String>) -> Option<String> {
        if self.seen.insert(key.clone()) {
            self.all.push(Person { key: key.clone(), name, email: email.map(|e| e.to_lowercase()) });
        }
        Some(key)
    }
    /// Whoever wrote it: a member, someone outside, or a program.
    fn author(&mut self, member: &Value, outside: &Value, bot: &Value) -> Option<String> {
        self.one(member).or_else(|| self.one(outside)).or_else(|| {
            let name = some(&bot["userDisplayName"]).or(some(&bot["name"]))?;
            self.keep(format!("linear:program {name}"), name, None)
        })
    }
}

fn project(n: &Value, people: &mut People) -> Item {
    let state = match n["status"]["type"].as_str().unwrap_or_default() {
        "started" => Course::Active,
        "paused" => Course::Paused,
        "completed" => Course::Done,
        "canceled" => Course::Cancelled,
        _ => Course::Planned,
    };
    let goal: Vec<String> = [&n["description"], &n["content"]].into_iter().filter_map(some).collect();
    let goal = goal.join("\n\n");
    let milestone = |m: &Value| Milestone { key: text(&m["id"]), name: text(&m["name"]), date: some(&m["targetDate"]) };
    Item {
        key: text(&n["id"]),
        names: vec![text(&n["name"])],
        url: some(&n["url"]),
        by: people.one(&n["creator"]),
        at: time(&n["createdAt"]).unwrap_or(0),
        mentions: mentions(&goal),
        data: Data::Project(Project {
            name: text(&n["name"]),
            goal,
            course: state,
            lead: people.one(&n["lead"]),
            start: some(&n["startDate"]),
            target: some(&n["targetDate"]),
            milestones: list(&n["projectMilestones"]["nodes"]).map(milestone).collect(),
        }),
    }
}
fn cycle(n: &Value) -> Option<Item> {
    let (start, end) = (time(&n["startsAt"])?, time(&n["endsAt"])?);
    let number = n["number"].as_f64().unwrap_or(0.0) as u32;
    Some(Item {
        key: text(&n["id"]),
        names: vec![some(&n["name"]).unwrap_or_else(|| format!("Cycle {number}"))],
        url: None,
        by: None,
        at: start,
        mentions: vec![],
        // It ends as the next one begins.
        data: Data::Cycle(Cycle { number, start: day(start), end: day(end.saturating_sub(1)) }),
    })
}

fn issue(n: &Value, out: &mut Batch, people: &mut People) {
    if n["trashed"] == true {
        return;
    }
    let name = text(&n["identifier"]);
    let stage = match n["state"]["type"].as_str().unwrap_or_default() {
        "triage" => Stage::Triage,
        "backlog" => Stage::Backlog,
        "started" if text(&n["state"]["name"]).to_lowercase().contains("review") => Stage::InReview,
        "started" => Stage::InProgress,
        "completed" => Stage::Done,
        "canceled" | "duplicate" => Stage::Cancelled,
        _ => Stage::NotStarted,
    };
    let mut description = text(&n["description"]);
    let links: Vec<String> = list(&n["attachments"]["nodes"])
        .map(|a| format!("- [{}]({})", text(&a["title"]).replace(['[', ']'], ""), text(&a["url"])))
        .collect();
    if !links.is_empty() {
        let gap = if description.is_empty() { "" } else { "\n\n" };
        description = format!("{description}{gap}## Links\n\n{}", links.join("\n"));
    }
    files(&name, &description, out);
    // Theirs: 0 is none, 1 urgent, 4 low. Ours: 0 the most urgent, 2 the usual, 4 the least.
    let priority = match n["priority"].as_f64().unwrap_or(0.0) as u8 {
        1 => 0,
        2 => 1,
        4 => 3,
        _ => 2,
    };
    let key = text(&n["id"]);
    let at = time(&n["createdAt"]).unwrap_or(0);
    let by = people.author(&n["creator"], &n["externalUserCreator"], &n["botActor"]);
    if let Some(parent) = some(&n["parent"]["id"]) {
        out.items.push(link(format!("{key} parent"), &key, &parent, Link::ChildOf, at));
    }
    let mut names = vec![name];
    names.extend(list(&n["previousIdentifiers"]).map(text));
    out.items.push(Item {
        key,
        names,
        url: some(&n["url"]),
        by,
        at,
        mentions: mentions(&description),
        data: Data::Ticket(Box::new(Ticket {
            title: text(&n["title"]),
            description,
            stage,
            status: some(&n["state"]["name"]),
            priority,
            assignee: people.one(&n["assignee"]),
            labels: list(&n["labels"]["nodes"]).map(|l| text(&l["name"])).collect(),
            estimate: n["estimate"].as_f64().map(|e| e.round() as u32),
            due: some(&n["dueDate"]),
            put_off: time(&n["snoozedUntilAt"]),
            closed_at: time(&n["completedAt"]).or(time(&n["canceledAt"])),
            project: some(&n["project"]["id"]),
            milestone: some(&n["projectMilestone"]["id"]),
            cycle: some(&n["cycle"]["id"]),
            ..Ticket::default()
        })),
    });
}
fn comment(n: &Value, out: &mut Batch, people: &mut People) {
    // The others are about projects and documents.
    let Some(on) = some(&n["issue"]["id"]) else { return };
    let text_ = text(&n["body"]);
    let key = text(&n["id"]);
    files(&key, &text_, out);
    out.items.push(Item {
        key,
        names: vec![],
        url: some(&n["url"]),
        by: people.author(&n["user"], &n["externalUser"], &n["botActor"]),
        at: time(&n["createdAt"]).unwrap_or(0),
        mentions: mentions(&text_),
        data: Data::Comment(Comment { on, under: some(&n["parentId"]), text: text_, ..Comment::default() }),
    });
}
fn relation(n: &Value, teams: &[String]) -> Option<Item> {
    let team = text(&n["issue"]["team"]["key"]);
    if !teams.is_empty() && !teams.contains(&team) {
        return None;
    }
    let (from, to) = (some(&n["issue"]["id"])?, some(&n["relatedIssue"]["id"])?);
    let at = time(&n["createdAt"]).unwrap_or(0);
    let key = text(&n["id"]);
    Some(match n["type"].as_str().unwrap_or_default() {
        // `issue` blocks `relatedIssue`.
        "blocks" => link(key, &to, &from, Link::BlockedBy, at),
        "duplicate" => link(key, &from, &to, Link::DuplicateOf, at),
        _ => link(key, &from, &to, Link::RelatedTo, at),
    })
}
fn link(key: String, from: &str, to: &str, kind: Link, at: u64) -> Item {
    let data = Data::Link { from: from.into(), to: to.into(), kind };
    Item { key, names: vec![], url: None, by: None, at, mentions: vec![], data }
}

/// Files are behind a sign-in there, so text that shows them would stop showing them here.
fn files(key: &str, text: &str, out: &mut Batch) {
    if text.contains("https://uploads.linear.app/") {
        out.missed.push(Missed {
            key: key.into(),
            part: Some("files".into()),
            why: "Its files stay in Linear, and only those who can sign in there see them.".into(),
            instead: Some("Upload the ones you need here.".into()),
        });
    }
}

/// `ENG-12`, and addresses of tickets.
fn mentions(text: &str) -> Vec<(String, String)> {
    let mut found = BTreeSet::new();
    for word in text.split(|c: char| c.is_whitespace() || "()[]<>\"'`*,;|".contains(c)) {
        let word = word.trim_end_matches(['.', ':', '!', '?']);
        if let Some(path) = word.strip_prefix("https://linear.app/") {
            let mut parts = path.split(['/', '#', '?']);
            if let (Some(_), Some("issue"), Some(id)) = (parts.next(), parts.next(), parts.next())
                && !path.contains('#')
            {
                found.insert((word.to_owned(), id.to_owned()));
            }
        } else if is_name(word) {
            found.insert((word.to_owned(), word.to_owned()));
        }
    }
    // The longest first, so that an address is replaced before what is in it.
    let mut all: Vec<_> = found.into_iter().collect();
    all.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
    all
}
/// Also what Jira calls its issues.
pub fn is_name(word: &str) -> bool {
    word.split_once('-').is_some_and(|(team, n)| {
        team.starts_with(|c: char| c.is_ascii_uppercase())
            && team.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            && !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
    })
}
