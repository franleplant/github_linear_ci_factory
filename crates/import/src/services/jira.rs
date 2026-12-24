//! Jira in the cloud of Atlassian, through its web interface with an API token. Projects of Jira
//! come first, each a project here with its versions as milestones, then the sprints of each board,
//! then the issues with what is in them.

use super::send::unsigned;
use super::{Only, Out, Trouble, adf, closed_off, day, linear::is_name, when};
use crate::item::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const PAGE: usize = 50;

pub fn read(o: &Out, projects: &[String], only: Only, after: Option<&str>) -> Result<Batch, Trouble> {
    let (part, at) = after.and_then(|a| a.split_once(' ')).unwrap_or(("projects", "0"));
    match part {
        "projects" => all_projects(o, projects, at),
        "sprints" => all_sprints(o, projects, at),
        _ => all_issues(o, projects, only, at),
    }
}

/// One thing as it is there now. Nothing if it is gone.
pub fn one(o: &Out, what: What, key: &str, on: Option<&str>) -> Result<Batch, Trouble> {
    let (mut out, mut people) = (Batch::default(), People::default());
    if what == What::Ticket {
        let page = search(o, &format!("id = {key}"), "", 1)?;
        for i in list(&page["issues"]) {
            issue(o, i, &fields(o)?, &mut out, &mut people)?;
        }
    } else if let Some(on) = on {
        let c = get(o, &format!("/rest/api/3/issue/{on}/comment/{}", key.trim_start_matches("comment ")))?;
        let i = get(o, &format!("/rest/api/3/issue/{on}?fields=summary"))?;
        out.items.push(comment(o, &c, on, &text(&i["key"]), 0, &mut people));
    }
    out.people = people.all();
    Ok(out)
}

pub fn get(o: &Out, path: &str) -> Result<Value, Trouble> {
    read_answer(&o.get(path, &[("Authorization", &o.basic())])?)
}
/// Changes something. Many answers are empty.
pub fn write(o: &Out, method: &str, path: &str, body: &Value) -> Result<Value, Trouble> {
    let who = [("Authorization", o.basic())];
    let who = who.each_ref().map(|(k, v)| (*k, v.as_str()));
    let a = if method == "PUT" { o.put(path, &who, body)? } else { o.post(path, &who, body)? };
    match a.status {
        201 | 204 | 200 if a.body.trim().is_empty() => Ok(Value::Null),
        201 => serde_json::from_str(&a.body).map_err(|_| Trouble::Later("Jira did not say what it made.".into())),
        400 => {
            let said: Value = serde_json::from_str(&a.body).unwrap_or_default();
            let more = said["errors"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some(format!("{k}: {}", v.as_str()?)));
            let all: Vec<String> = list(&said["errorMessages"]).map(text).chain(more).collect();
            Err(Trouble::Never(format!("Jira does not take this change. {}", all.join(" "))))
        }
        _ => read_answer(&a),
    }
}
fn read_answer(a: &super::Answer) -> Result<Value, Trouble> {
    match a.status {
        200 => {
            serde_json::from_str(&a.body).map_err(|_| Trouble::Never("Jira sent more than fits in one answer.".into()))
        }
        401 => Err(Trouble::Never(
            "Jira does not accept this address and token. Check both, or make a new token, and start again.".into(),
        )),
        _ => Err(Trouble::of(a, "Jira")),
    }
}
pub fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
/// Identifiers are numbers in some places and text in others.
pub fn id(v: &Value) -> String {
    v.as_str().map_or_else(|| v.as_u64().map(|n| n.to_string()).unwrap_or_default(), Into::into)
}
pub fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
pub fn some(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.trim().is_empty()).map(Into::into)
}
fn time(v: &Value) -> Option<u64> {
    let s = v.as_str()?;
    when(s).or_else(|| {
        // `+0000` without the colon that others want.
        let (rest, zone) = s.split_at_checked(s.len().checked_sub(2)?)?;
        when(&format!("{rest}:{zone}"))
    })
}
/// For an address.
fn escaped(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[derive(Default)]
struct People(BTreeMap<String, Person>);
impl People {
    fn one(&mut self, v: &Value) -> Option<String> {
        let key = format!("jira:{}", some(&v["accountId"])?);
        let name = some(&v["displayName"]).unwrap_or_else(|| "Someone".into());
        let email = some(&v["emailAddress"]).map(|e| e.to_lowercase());
        self.0.entry(key.clone()).or_insert(Person { key: key.clone(), name, email });
        Some(key)
    }
    fn all(self) -> Vec<Person> {
        self.0.into_values().collect()
    }
}

fn all_projects(o: &Out, keys: &[String], at: &str) -> Result<Batch, Trouble> {
    let only: String = keys.iter().map(|k| format!("&keys={}", escaped(k))).collect();
    let page = get(o, &format!("/rest/api/3/project/search?startAt={at}&maxResults=20&expand=description,lead{only}"))?;
    let mut out = Batch::default();
    let mut people = People::default();
    for p in list(&page["values"]) {
        let key = text(&p["key"]);
        let versions = get(o, &format!("/rest/api/3/project/{}/versions", escaped(&key)))?;
        let milestone =
            |v: &Value| Milestone { key: id(&v["id"]), name: text(&v["name"]), date: some(&v["releaseDate"]) };
        let archived = p["archived"] == true;
        let goal = adf::markdown(&p["description"]);
        out.items.push(Item {
            key: format!("project {}", id(&p["id"])),
            names: vec![key.clone()],
            url: Some(format!("{}/browse/{key}", o.address)),
            by: people.one(&p["lead"]),
            at: 0,
            mentions: mentions(o, &goal),
            data: Data::Project(Project {
                name: text(&p["name"]),
                goal,
                course: if archived { Course::Done } else { Course::Active },
                lead: people.one(&p["lead"]),
                start: None,
                target: None,
                milestones: list(&versions).map(milestone).collect(),
            }),
        });
    }
    if out.items.is_empty() && at == "0" {
        let why = if keys.is_empty() {
            "This account of Jira sees no projects.".to_owned()
        } else {
            format!("Jira has no project called {} that this account sees.", keys.join(" or "))
        };
        return Err(Trouble::Never(why));
    }
    let next = at.parse::<usize>().unwrap_or(0) + list(&page["values"]).count();
    out.people = people.all();
    out.next = Some(if page["isLast"] == false { format!("projects {next}") } else { "sprints 0".into() });

    Ok(out)
}

/// The sprints of one board, oldest first, as they are numbered here.
fn all_sprints(o: &Out, projects: &[String], at: &str) -> Result<Batch, Trouble> {
    let mut out = Batch { next: Some("issues ".into()), ..Batch::default() };
    let n: usize = at.parse().unwrap_or(0);
    let page = match get(o, &format!("/rest/agile/1.0/board?type=scrum&startAt={n}&maxResults=1")) {
        Ok(p) => p,
        // Jira without its software part has no boards.
        Err(Trouble::Never(_)) => return Ok(out),
        Err(e) => return Err(e),
    };
    let Some(board) = list(&page["values"]).next() else { return Ok(out) };
    if page["isLast"] != true {
        out.next = Some(format!("sprints {}", n + 1));
    }
    if !projects.is_empty() && !projects.contains(&text(&board["location"]["projectKey"])) {
        return Ok(out);
    }
    let mut from = 0;
    let mut found = Vec::new();
    loop {
        let page = get(o, &format!("/rest/agile/1.0/board/{}/sprint?startAt={from}&maxResults=50", id(&board["id"])))?;
        for s in list(&page["values"]) {
            from += 1;
            let key = format!("sprint {}", id(&s["id"]));
            let (Some(start), Some(end)) = (time(&s["startDate"]), time(&s["endDate"])) else {
                out.missed.push(Missed {
                    key: text(&s["name"]),
                    part: None,
                    why: "This sprint has no dates yet, and a cycle here has a first and a last day.".into(),
                    instead: Some("Give it dates in Jira and repeat the import.".into()),
                });
                continue;
            };
            let end = time(&s["completeDate"]).filter(|c| *c > start).map_or(end, |c| end.min(c));
            // The day it ends is the day the next one begins.
            let last = day(end.saturating_sub(86_400_000).max(start));
            found.push((start, key, text(&s["name"]), Cycle { number: 0, start: day(start), end: last }));
        }
        if page["isLast"] != false || list(&page["values"]).next().is_none() {
            break;
        }
    }
    found.sort_by_key(|f| f.0);
    out.items = found
        .into_iter()
        .map(|(at, key, name, c)| Item {
            key,
            names: vec![name],
            url: None,
            by: None,
            at,
            mentions: vec![],
            data: Data::Cycle(c),
        })
        .collect();
    Ok(out)
}

/// Which of the fields that differ between sites hold the points and the sprints.
#[derive(Default)]
pub struct Fields {
    pub points: Vec<String>,
    sprint: Vec<String>,
}
pub fn fields(o: &Out) -> Result<Fields, Trouble> {
    let mut out = Fields::default();
    for f in list(&get(o, "/rest/api/3/field")?) {
        let id = text(&f["id"]);
        match f["schema"]["custom"].as_str().unwrap_or_default() {
            "com.pyxis.greenhopper.jira:gh-sprint" => out.sprint.push(id),
            "com.pyxis.greenhopper.jira:jsw-story-points" => out.points.push(id),
            _ if f["name"] == "Story Points" => out.points.push(id),
            _ => {}
        }
    }
    Ok(out)
}

fn all_issues(o: &Out, projects: &[String], only_new: Only, cursor: &str) -> Result<Batch, Trouble> {
    let of = fields(o)?;
    // Quotes keep a name such as ORDER from being read as a word of the query.
    let only: Vec<String> = projects.iter().map(|p| format!("\"{}\"", p.replace(['"', '\\'], ""))).collect();
    let which =
        if only.is_empty() { "project is not EMPTY".into() } else { format!("project in ({})", only.join(", ")) };
    // A day and an hour there are those of whoever the key belongs to, and minutes are the same for all.
    let which = match only_new.since {
        Some((_, ago)) => format!("{which} AND updated >= \"-{}m\"", ago.div_ceil(60_000) + 1),
        None => which,
    };
    let page = search(o, &which, cursor, PAGE)?;
    let mut out = Batch::default();
    let mut people = People::default();
    for i in list(&page["issues"]) {
        issue(o, i, &of, &mut out, &mut people)?;
    }
    out.people = people.all();
    out.next = some(&page["nextPageToken"]).map(|n| format!("issues {n}"));
    Ok(out)
}
fn search(o: &Out, which: &str, cursor: &str, most: usize) -> Result<Value, Trouble> {
    let ask = json!({
        "jql": format!("{which} ORDER BY created ASC, key ASC"), "maxResults": most, "fields": ["*all"],
        "nextPageToken": (!cursor.is_empty()).then_some(cursor),
    });
    let a = o.post("/rest/api/3/search/jql", &[("Authorization", &o.basic())], &ask)?;
    if a.status != 200 {
        return Err(Trouble::of(&a, "Jira"));
    }
    match serde_json::from_str(&a.body) {
        Ok(v) => Ok(v),
        Err(_) if most > 1 => search(o, which, cursor, most / 4 + 1),
        Err(_) => Err(Trouble::Never("A ticket is larger than what Plumbline takes in at once.".into())),
    }
}

fn issue(o: &Out, i: &Value, of: &Fields, out: &mut Batch, people: &mut People) -> Result<(), Trouble> {
    let f = &i["fields"];
    let (key, name) = (id(&i["id"]), text(&i["key"]));
    if !f["security"].is_null() {
        out.missed.push(closed_off(&name, None));
        return Ok(());
    }
    let status = some(&f["status"]["name"]);
    let lower = status.as_deref().unwrap_or_default().to_lowercase();
    let resolution = some(&f["resolution"]["name"]);
    let stage = match f["status"]["statusCategory"]["key"].as_str().unwrap_or_default() {
        "done" => match resolution.as_deref().unwrap_or_default() {
            "Won't Do" | "Won't do" | "Won't Fix" | "Duplicate" | "Cannot Reproduce" | "Declined" => Stage::Cancelled,
            _ => Stage::Done,
        },
        "indeterminate" if lower.contains("review") => Stage::InReview,
        "indeterminate" => Stage::InProgress,
        _ if lower.contains("backlog") => Stage::Backlog,
        _ => Stage::NotStarted,
    };
    let priority = match f["priority"]["name"].as_str().unwrap_or_default() {
        "Highest" | "Blocker" | "Critical" => 0,
        "High" | "Major" => 1,
        "Low" | "Minor" => 3,
        "Lowest" | "Trivial" => 4,
        _ => 2,
    };
    let at = time(&f["created"]).unwrap_or(0);
    let description = adf::markdown(&f["description"]);
    if let Some(n) = f["attachment"].as_array().map(Vec::len).filter(|n| *n > 0) {
        out.missed.push(Missed {
            key: name.clone(),
            part: Some(format!("files ({n})")),
            why: "Its files stay in Jira, and only those who can sign in there see them.".into(),
            instead: Some("Upload the ones you need here.".into()),
        });
    }
    let sprints = of.sprint.iter().flat_map(|s| list(&f[s]));
    let number = |v: &Value| v.as_f64().filter(|n| *n >= 0.0 && *n < 1e6).map(|n| n.round() as u32);
    out.items.push(Item {
        key: key.clone(),
        names: vec![name.clone()],
        url: Some(format!("{}/browse/{name}", o.address)),
        by: people.one(&f["creator"]).or_else(|| people.one(&f["reporter"])),
        at,
        mentions: mentions(o, &description),
        data: Data::Ticket(Box::new(Ticket {
            title: text(&f["summary"]),
            description,
            kind: text(&f["issuetype"]["name"]),
            stage,
            status,
            priority,
            assignee: people.one(&f["assignee"]),
            labels: list(&f["labels"]).map(text).chain(list(&f["components"]).map(|c| text(&c["name"]))).collect(),
            estimate: of.points.iter().find_map(|p| number(&f[p])),
            due: some(&f["duedate"]),
            closed_at: time(&f["resolutiondate"]),
            reason: resolution.filter(|r| stage == Stage::Cancelled || r != "Done"),
            project: Some(format!("project {}", id(&f["project"]["id"]))),
            milestone: list(&f["fixVersions"]).next().map(|v| id(&v["id"])),
            // It can have been in several, and is in the last.
            cycle: sprints.last().map(|s| format!("sprint {}", id(&s["id"]))),
            ..Ticket::default()
        })),
    });
    if let Some(p) = Some(id(&f["parent"]["id"])).filter(|p| !p.is_empty()) {
        out.items.push(link(format!("{key} parent"), &key, &p, Link::ChildOf, at));
    }
    for l in list(&f["issuelinks"]) {
        // Each link is on both issues. The outward side tells it.
        let to = id(&l["outwardIssue"]["id"]);
        if to.is_empty() {
            continue;
        }
        let key_ = format!("link {}", id(&l["id"]));
        let kind = text(&l["type"]["name"]).to_lowercase();
        out.items.push(match kind.as_str() {
            "blocks" => link(key_, &to, &key, Link::BlockedBy, at),
            "duplicate" => link(key_, &key, &to, Link::DuplicateOf, at),
            "discovery - connected" | "relates" | "cloners" => link(key_, &key, &to, Link::RelatedTo, at),
            _ => {
                out.missed.push(Missed {
                    key: name.clone(),
                    part: Some(format!("{} {}", text(&l["type"]["outward"]), text(&l["outwardIssue"]["key"]))),
                    why: "Plumbline has no link of this kind, so the two are linked as related.".into(),
                    instead: None,
                });
                link(key_, &key, &to, Link::RelatedTo, at)
            }
        });
    }
    let mut said: Vec<Value> = list(&f["comment"]["comments"]).cloned().collect();
    let all = f["comment"]["total"].as_u64().unwrap_or(0) as usize;
    if all > said.len() {
        said.clear();
        while said.len() < all {
            let page = get(o, &format!("/rest/api/3/issue/{key}/comment?startAt={}&maxResults=50", said.len()))?;
            let before = said.len();
            said.extend(list(&page["comments"]).cloned());
            if said.len() == before {
                break;
            }
        }
    }
    for c in said {
        if !c["visibility"].is_null() || c["jsdPublic"] == false {
            out.missed.push(closed_off(&name, Some("a comment")));
            continue;
        }
        out.items.push(comment(o, &c, &key, &name, at, people));
    }
    Ok(())
}
fn comment(o: &Out, c: &Value, on: &str, name: &str, at: u64, people: &mut People) -> Item {
    let body = unsigned(&adf::markdown(&c["body"]));
    Item {
        key: format!("comment {}", id(&c["id"])),
        names: vec![],
        url: Some(format!("{}/browse/{name}?focusedCommentId={}", o.address, id(&c["id"]))),
        by: people.one(&c["author"]),
        at: time(&c["created"]).unwrap_or(at),
        mentions: mentions(o, &body),
        data: Data::Comment(Comment { on: on.into(), text: body, ..Comment::default() }),
    }
}
fn link(key: String, from: &str, to: &str, kind: Link, at: u64) -> Item {
    let data = Data::Link { from: from.into(), to: to.into(), kind };
    Item { key, names: vec![], url: None, by: None, at, mentions: vec![], data }
}

/// `SHOP-12`, and addresses of issues.
fn mentions(o: &Out, text: &str) -> Vec<(String, String)> {
    let mut found = BTreeSet::new();
    let browse = format!("{}/browse/", o.address);
    for word in text.split(|c: char| c.is_whitespace() || "()[]<>\"'`*,;|".contains(c)) {
        let word = word.trim_end_matches(['.', ':', '!', '?']);
        let name = word.strip_prefix(&browse).unwrap_or(word);
        if is_name(name) {
            found.insert((word.to_owned(), name.to_owned()));
        }
    }
    let mut all: Vec<_> = found.into_iter().collect();
    all.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
    all
}
