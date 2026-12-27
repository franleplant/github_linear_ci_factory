//! GitLab, through its web interface: one project after another, and of each first the project
//! itself and its milestones, then issues and merge requests with everything said in them, then
//! releases. The commits come over Git, as a mirror (CODE-15).

use super::{Out, Trouble, closed_off, when};
use crate::item::*;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fmt::Write as _;

pub const ADDRESS: &str = "https://gitlab.com";
const PARTS: [&str; 5] = ["project", "milestones", "issues", "merge_requests", "releases"];
const PAGE: usize = 20;

/// `known` are people whose address was asked for before.
pub fn read(o: &Out, projects: &[String], known: &BTreeSet<String>, after: Option<&str>) -> Result<Batch, Trouble> {
    let mut at = after.unwrap_or_default().splitn(3, ' ');
    let n: usize = at.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let part = at.next().unwrap_or(PARTS[0]);
    let cursor = at.next().filter(|c| !c.is_empty()).unwrap_or("1");
    let Some(path) = projects.get(n) else { return Ok(Batch::default()) };
    let mut r = Read { o, path, out: Batch::default(), people: BTreeSet::new() };
    let more = match part {
        "project" => r.project()?,
        "milestones" => r.milestones(cursor)?,
        "issues" => r.issues(cursor)?,
        "merge_requests" => r.merges(cursor)?,
        _ => r.releases(cursor)?,
    };
    r.addresses(known)?;
    let next = PARTS.iter().skip_while(|p| **p != part).nth(1);
    r.out.next = match (more, next) {
        (Some(c), _) => Some(format!("{n} {part} {c}")),
        (None, Some(p)) => Some(format!("{n} {p} ")),
        (None, None) => (n + 1 < projects.len()).then(|| format!("{} {} ", n + 1, PARTS[0])),
    };
    Ok(r.out)
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
fn some(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.trim().is_empty()).map(Into::into)
}
fn time(v: &Value) -> Option<u64> {
    v.as_str().and_then(when)
}
fn number(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|n| u32::try_from(n).ok())
}
fn escaped(path: &str) -> String {
    path.bytes().fold(String::new(), |mut out, b| {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(char::from(b)),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
        out
    })
}

struct Read<'a> {
    o: &'a Out<'a>,
    /// `group/name`, perhaps with more groups.
    path: &'a str,
    out: Batch,
    people: BTreeSet<String>,
}
impl Read<'_> {
    fn get(&self, path: &str) -> Result<(Value, Option<String>), Trouble> {
        let a = self.o.get(&format!("/api/v4{path}"), &[("Authorization", &format!("Bearer {}", self.o.key))])?;
        match a.status {
            200 => {
                let next = a.headers.get("x-next-page").filter(|n| !n.is_empty()).cloned();
                match serde_json::from_str(&a.body) {
                    Ok(v) => Ok((v, next)),
                    // Cut off. Whoever can ask for less does.
                    Err(_) => Err(Trouble::Never(TOO_MUCH.into())),
                }
            }
            401 => Err(Trouble::Never(
                "GitLab does not accept this key. Make a new one there and try again with it.".into(),
            )),
            404 => Err(Trouble::Never(format!(
                "This key does not see a project {} on GitLab. Check the path, and what the key may read.",
                self.path
            ))),
            _ => Err(Trouble::of(&a, "GitLab")),
        }
    }
    fn of(&self, rest: &str) -> String {
        format!("/projects/{}{rest}", escaped(self.path))
    }
    /// One page. If it does not fit in one answer, what is on it one by one.
    fn page(&self, what: &str, options: &str, page: &str) -> Result<(Vec<Value>, Option<String>), Trouble> {
        let whole = self.get(&self.of(&format!("/{what}?{options}per_page={PAGE}&page={page}")));
        match whole {
            Err(Trouble::Never(why)) if why == TOO_MUCH => {
                let first = (page.parse::<usize>().unwrap_or(1) - 1) * PAGE;
                let mut all = Vec::new();
                for i in 1..=PAGE {
                    let (one, more) = self.get(&self.of(&format!("/{what}?{options}per_page=1&page={}", first + i)))?;
                    all.extend(list(&one).cloned());
                    if more.is_none() {
                        return Ok((all, None));
                    }
                }
                Ok((all, page.parse::<usize>().ok().map(|p| (p + 1).to_string())))
            }
            r => r.map(|(v, next)| (list(&v).cloned().collect(), next)),
        }
    }
    fn every(&self, what: &str) -> Result<Vec<Value>, Trouble> {
        let mut all = Vec::new();
        let mut at = "1".to_owned();
        loop {
            let (some, next) = self.page(what, "", &at)?;
            all.extend(some);
            match next {
                Some(n) => at = n,
                None => return Ok(all),
            }
        }
    }
    /// For what an older or a smaller GitLab does not have.
    fn if_any(&self, what: &str) -> Result<Vec<Value>, Trouble> {
        match self.every(what) {
            Err(Trouble::Never(_)) => Ok(vec![]),
            r => r,
        }
    }
    fn who(&mut self, v: &Value) -> Option<String> {
        let id = v["id"].as_u64()?;
        let key = format!("gitlab:{id}");
        if self.people.insert(key.clone()) {
            let name = some(&v["name"]).or(some(&v["username"])).unwrap_or_else(|| "Someone".into());
            self.out.people.push(Person { key: key.clone(), name, email: None });
        }
        Some(key)
    }
    fn addresses(&mut self, known: &BTreeSet<String>) -> Result<(), Trouble> {
        let mut found = Vec::new();
        for p in self.out.people.iter().filter(|p| !known.contains(&p.key)) {
            found.push(match self.get(&format!("/users/{}", p.key.trim_start_matches("gitlab:"))) {
                Ok((u, _)) => (p.key.clone(), some(&u["public_email"])),
                Err(Trouble::Never(_)) => continue,
                Err(e) => return Err(e),
            });
        }
        for (key, email) in found {
            for p in self.out.people.iter_mut().filter(|p| p.key == key) {
                p.email = email.as_ref().map(|e| e.to_lowercase());
            }
        }
        Ok(())
    }
    /// `#12` is an issue and `!12` a merge request, perhaps of another project.
    fn mentions(&self, text: &str) -> Vec<(String, String)> {
        let site = format!("{}/", self.o.address);
        let mut found = BTreeSet::new();
        for word in text.split(|c: char| c.is_whitespace() || "()[]<>\"'`*,;|".contains(c)) {
            let word = word.trim_end_matches(['.', ':', '!', '?', '+']);
            let digits = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit());
            if let Some((path, rest)) = word.strip_prefix(&site).and_then(|p| p.split_once("/-/")) {
                let key = match rest.split_once('/') {
                    Some(("issues" | "work_items", n)) if digits(n) => format!("{path}#{n}"),
                    Some(("merge_requests", n)) if digits(n) => format!("{path}!{n}"),
                    _ => continue,
                };
                found.insert((word.to_owned(), key));
            } else if let Some(at) = word.rfind(['#', '!'])
                && digits(&word[at + 1..])
            {
                match &word[..at] {
                    "" => found.insert((word.to_owned(), format!("{}{word}", self.path))),
                    p if p.contains('/') && !p.contains("://") => found.insert((word.to_owned(), word.to_owned())),
                    _ => false,
                };
            }
        }
        let mut all: Vec<_> = found.into_iter().collect();
        all.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
        all
    }
    /// Text as it is there, with whole addresses for files, which there begin at the project.
    fn words(&mut self, of: &str, v: &Value) -> String {
        let t = text(v);
        if !t.contains("](/uploads/") {
            return t;
        }
        self.out.missed.push(Missed {
            key: of.into(),
            part: Some("files".into()),
            why: "Pictures and files in its text stay on GitLab, and may need a sign-in there.".into(),
            instead: Some("Upload the ones you need here.".into()),
        });
        t.replace("](/uploads/", &format!("]({}/{}/uploads/", self.o.address, self.path))
    }
    fn item(&mut self, key: String, v: &Value, by: &Value, body: &str, data: Data) -> Item {
        Item {
            key,
            names: vec![],
            url: some(&v["web_url"]),
            by: self.who(by),
            at: time(&v["created_at"]).unwrap_or(0),
            mentions: self.mentions(body),
            data,
        }
    }

    fn project(&mut self) -> Result<Option<String>, Trouble> {
        let (p, _) = self.get(&self.of(""))?;
        let data = Data::Repository(Repository {
            name: text(&p["path"]),
            description: text(&p["description"]),
            private: p["visibility"] != "public",
            archived: p["archived"] == true,
            empty: p["empty_repo"] == true,
            from: text(&p["http_url_to_repo"]),
            pulls: "refs/merge-requests/*/head".into(),
        });
        let item = self.item(self.path.to_owned(), &p, &Value::Null, "", data);
        self.out.items.push(item);
        for (part, why, instead) in [
            (
                "wiki",
                "If this project has a wiki, it is a repository of its own there.",
                "Clone it with .wiki.git at the end of the address, and push its pages into the code.",
            ),
            (
                "settings",
                "Settings such as protected branches and variables do not come along.",
                "Set them again here, under the repository's settings.",
            ),
        ] {
            let (key, part) = (self.path.to_owned(), Some(part.to_owned()));
            self.out.missed.push(Missed { key, part, why: why.into(), instead: Some(instead.into()) });
        }
        Ok(None)
    }
    fn milestones(&mut self, page: &str) -> Result<Option<String>, Trouble> {
        // Those of the groups around it are used in its issues as well.
        let (all, next) = self.page("milestones", "include_ancestors=true&", page)?;
        for m in &all {
            let goal = self.words(&text(&m["title"]), &m["description"]);
            let data = Data::Project(Project {
                name: text(&m["title"]),
                goal: goal.clone(),
                course: if m["state"] == "closed" { Course::Done } else { Course::Active },
                start: some(&m["start_date"]),
                target: some(&m["due_date"]),
                ..Project::default()
            });
            let item = self.item(format!("milestone {}", m["id"]), m, &Value::Null, &goal, data);
            self.out.items.push(Item { names: vec![text(&m["title"])], ..item });
        }
        Ok(next)
    }
    fn issues(&mut self, page: &str) -> Result<Option<String>, Trouble> {
        let (all, next) = self.page("issues", "scope=all&order_by=created_at&sort=asc&", page)?;
        for i in &all {
            let key = format!("{}#{}", self.path, i["iid"]);
            if i["confidential"] == true {
                self.out.missed.push(closed_off(&key, None));
                continue;
            }
            let body = self.words(&key, &i["description"]);
            let people: Vec<String> = list(&i["assignees"]).filter_map(|a| self.who(a)).collect();
            if people.len() > 1 {
                self.out.missed.push(Missed {
                    key: key.clone(),
                    part: Some("assignees".into()),
                    why: "One person at a time has a ticket here, so it goes to the first of them.".into(),
                    instead: None,
                });
            }
            let kind = some(&i["issue_type"]).filter(|t| t != "issue").unwrap_or_default();
            let data = Data::Ticket(Box::new(Ticket {
                title: text(&i["title"]),
                description: body.clone(),
                kind: kind.replace('_', " "),
                stage: if i["state"] == "closed" { Stage::Done } else { Stage::NotStarted },
                priority: 2,
                assignee: people.into_iter().next(),
                labels: list(&i["labels"]).map(text).collect(),
                estimate: number(&i["weight"]),
                due: some(&i["due_date"]),
                closed_at: time(&i["closed_at"]),
                project: i["milestone"]["id"].as_u64().map(|n| format!("milestone {n}")),
                ..Ticket::default()
            }));
            let item = self.item(key.clone(), i, &i["author"], &body, data);
            let at = item.at;
            self.out.items.push(item);
            for l in self.if_any(&format!("issues/{}/links", i["iid"]))? {
                let Some(other) = some(&l["references"]["full"]) else { continue };
                // Each link is on both issues, and is told by the one it begins at.
                let (from, to, kind) = match l["link_type"].as_str().unwrap_or_default() {
                    "is_blocked_by" => (key.clone(), other, Link::BlockedBy),
                    "relates_to" if key < other => (key.clone(), other, Link::RelatedTo),
                    _ => continue,
                };
                let key = format!("link {}", l["issue_link_id"]);
                let data = Data::Link { from, to, kind };
                self.out.items.push(Item { key, names: vec![], url: None, by: None, at, mentions: vec![], data });
            }
            if i["user_notes_count"].as_u64() != Some(0) {
                self.said(&key, &format!("issues/{}", i["iid"]))?;
            }
        }
        Ok(next)
    }
    /// Everything said about an issue or a merge request, without what GitLab itself notes.
    fn said(&mut self, on: &str, path: &str) -> Result<(), Trouble> {
        for d in self.every(&format!("{path}/discussions"))? {
            let mut root: Option<String> = None;
            for n in list(&d["notes"]).filter(|n| n["system"] != true) {
                if n["internal"] == true || n["confidential"] == true {
                    self.out.missed.push(closed_off(on, Some("an internal note")));
                    continue;
                }
                let body = self.words(on, &n["body"]);
                let p = &n["position"];
                let before = p["new_line"].is_null();
                let side = if before { "old_line" } else { "new_line" };
                let to = number(&p[side]);
                let from = number(&p["line_range"]["start"][side]).or(to);
                let lines = match (from, to, some(&p["head_sha"]), &root) {
                    (Some(from), Some(to), Some(commit), None) => Some(Lines {
                        path: text(&p[if before { "old_path" } else { "new_path" }]),
                        before,
                        from: from.min(to),
                        to,
                        commit,
                    }),
                    _ => None,
                };
                let key = format!("note {}", n["id"]);
                let settled = root.is_none() && n["resolved"] == true;
                let under = root.clone();
                let data = Data::Comment(Comment {
                    on: on.into(),
                    under,
                    text: body.clone(),
                    lines,
                    settled,
                    ..Comment::default()
                });
                root.get_or_insert(key.clone());
                let item = self.item(key, n, &n["author"], &body, data);
                self.out.items.push(item);
            }
        }
        Ok(())
    }
    fn merges(&mut self, page: &str) -> Result<Option<String>, Trouble> {
        let (all, next) = self.page("merge_requests", "scope=all&order_by=created_at&sort=asc&", page)?;
        for m in &all {
            let key = format!("{}!{}", self.path, m["iid"]);
            let body = self.words(&key, &m["description"]);
            let commit = some(&m["merge_commit_sha"]).or(some(&m["squash_commit_sha"])).or(some(&m["sha"]));
            let who = if m["merge_user"].is_null() { &m["merged_by"] } else { &m["merge_user"] };
            let merged = match (commit, time(&m["merged_at"])) {
                (Some(commit), Some(at)) if m["state"] == "merged" => {
                    let by = self.who(who);
                    let made = !m["merge_commit_sha"].is_null() || !m["squash_commit_sha"].is_null();
                    // Only asked for one by one does it say where the target branch was.
                    let before = match made {
                        true => None,
                        false => {
                            let (one, _) = self.get(&self.of(&format!("/merge_requests/{}", m["iid"])))?;
                            some(&one["diff_refs"]["start_sha"])
                        }
                    };
                    Some(Merged { commit, before, at, by })
                }
                _ => None,
            };
            let open = m["state"] == "opened" || m["state"] == "locked";
            let fork = m["source_project_id"] != m["target_project_id"];
            if fork && open {
                self.out.missed.push(Missed {
                    key: key.clone(),
                    part: Some("branch".into()),
                    why: "Its branch is in someone's own copy, so new commits there do not arrive.".into(),
                    instead: Some("Ask its author to open it again here.".into()),
                });
            }
            let mut closes = Vec::new();
            for i in self.if_any(&format!("merge_requests/{}/closes_issues", m["iid"]))? {
                closes.extend(some(&i["references"]["full"]));
            }
            let branch = text(&m["source_branch"]);
            let data = Data::Pull(Box::new(Pull {
                repo: self.path.to_owned(),
                title: text(&m["title"]),
                description: body.clone(),
                course: match m["state"].as_str().unwrap_or_default() {
                    "merged" => PullCourse::Merged,
                    "closed" => PullCourse::Closed,
                    _ if m["draft"] == true => PullCourse::Draft,
                    _ => PullCourse::Open,
                },
                branch: if fork { format!("{}:{branch}", text(&m["author"]["username"])) } else { branch },
                into: text(&m["target_branch"]),
                head: text(&m["sha"]),
                merged,
                closed_at: time(&m["merged_at"]).or(time(&m["closed_at"])),
                closes,
                reviewers: if open { list(&m["reviewers"]).filter_map(|r| self.who(r)).collect() } else { vec![] },
            }));
            let item = self.item(key.clone(), m, &m["author"], &body, data);
            let at = item.at;
            self.out.items.push(item);
            let approvals = self.get(&self.of(&format!("/merge_requests/{}/approvals", m["iid"])));
            let approvals = match approvals {
                Ok((a, _)) => a,
                Err(Trouble::Never(_)) => Value::Null,
                Err(e) => return Err(e),
            };
            for a in list(&approvals["approved_by"]) {
                let data = Data::Review(Review {
                    on: key.clone(),
                    verdict: Verdict::Approve,
                    text: String::new(),
                    commit: text(&m["sha"]),
                });
                let mut item = self.item(format!("{key} approved by {}", a["user"]["id"]), a, &a["user"], "", data);
                item.at = time(&a["approved_at"]).or(time(&m["merged_at"])).unwrap_or(at);
                self.out.items.push(item);
            }
            self.said(&key, &format!("merge_requests/{}", m["iid"]))?;
        }
        Ok(next)
    }
    fn releases(&mut self, page: &str) -> Result<Option<String>, Trouble> {
        let (all, next) = self.page("releases", "order_by=created_at&sort=asc&", page)?;
        for r in &all {
            let tag = text(&r["tag_name"]);
            let notes = self.words(&tag, &r["description"]);
            let files = list(&r["assets"]["links"]).filter_map(|l| {
                let url = some(&l["direct_asset_url"]).or(some(&l["url"]))?;
                url.starts_with("https://").then(|| Attached { url, name: text(&l["name"]), size: None })
            });
            let data = Data::Release(Release {
                repo: self.path.to_owned(),
                tag: tag.clone(),
                title: some(&r["name"]).unwrap_or_else(|| tag.clone()),
                notes: notes.clone(),
                early: false,
                published_at: if r["upcoming_release"] == true { None } else { time(&r["released_at"]) },
                files: files.collect(),
            });
            let mut item = self.item(format!("{} release {tag}", self.path), r, &r["author"], &notes, data);
            item.url = some(&r["_links"]["self"]);
            self.out.items.push(item);
        }
        Ok(next)
    }
}
const TOO_MUCH: &str = "One thing in this project is larger than what Plumbline takes in at once.";
