//! GitHub, through its GraphQL interface: one repository after another, and of each first the
//! repository itself and its milestones, then issues and pull requests with everything said in
//! them. Releases and addresses come from the older interface. The commits come over Git, as a mirror (CODE-15).

use super::{Out, Trouble, day, when};
use crate::item::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use workflows::outside::Answer;

pub const ADDRESS: &str = "https://api.github.com";
const PARTS: [&str; 5] = ["repository", "milestones", "issues", "pullRequests", "releases"];
/// Whoever did something. Only people have a name of their own.
const WHO: &str = "{ __typename login ... on User { name } }";
/// Said in an issue or a pull request, and there is hardly ever more.
const SAID: usize = 50;

/// An installation of one's own has its interface beside its pages.
fn paths(o: &Out) -> (&'static str, &'static str) {
    if o.address == ADDRESS { ("/graphql", "") } else { ("/api/graphql", "/api/v3") }
}
fn site(o: &Out) -> String {
    if o.address == ADDRESS { "https://github.com".into() } else { o.address.clone() }
}

/// `known` are people whose address was asked for before.
pub fn read(o: &Out, repos: &[String], known: &BTreeSet<String>, after: Option<&str>) -> Result<Batch, Trouble> {
    let mut at = after.unwrap_or_default().splitn(3, ' ');
    let n: usize = at.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let part = at.next().unwrap_or(PARTS[0]);
    let cursor = at.next().unwrap_or_default();
    let Some(repo) = repos.get(n) else { return Ok(Batch::default()) };
    let mut r = Read { o, repo, out: Batch::default(), people: BTreeSet::new() };
    let more = match part {
        "repository" => r.repository()?,
        "milestones" => r.milestones(cursor)?,
        "issues" => r.issues(cursor)?,
        "pullRequests" => r.pulls(cursor)?,
        _ => r.releases(cursor)?,
    };
    r.addresses(known)?;
    let next = PARTS.iter().skip_while(|p| **p != part).nth(1);
    r.out.next = match (more, next) {
        (Some(c), _) => Some(format!("{n} {part} {c}")),
        (None, Some(p)) => Some(format!("{n} {p} ")),
        (None, None) => (n + 1 < repos.len()).then(|| format!("{} {} ", n + 1, PARTS[0])),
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
/// Where to go on, if there is more.
fn more(list: &Value) -> Option<String> {
    let info = &list["pageInfo"];
    (info["hasNextPage"] == true).then(|| text(&info["endCursor"]))
}

const WAIT: &str = "GitHub asks to wait, because this key asked much in the last hour.";
fn waits(a: &Answer) -> bool {
    let limited = a.headers.get("x-ratelimit-remaining").is_some_and(|n| n == "0");
    a.status == 429 || a.status == 403 && (limited || a.headers.contains_key("retry-after"))
}

struct Read<'a> {
    o: &'a Out<'a>,
    /// `owner/name`.
    repo: &'a str,
    out: Batch,
    people: BTreeSet<String>,
}
impl Read<'_> {
    /// Asks about this repository. With fewer things at once if they do not fit in one answer:
    /// `$n` in the question is how many.
    fn ask(&self, question: &str, cursor: &str, most: usize) -> Result<Value, Trouble> {
        let (owner, name) = self.repo.split_once('/').unwrap_or((self.repo, ""));
        let query = format!(
            "query($owner: String!, $name: String!, $n: Int!, $after: String) {{ \
             repository(owner: $owner, name: $name) {{ {question} }} }}"
        );
        let mut most = most;
        loop {
            let after = (!cursor.is_empty()).then_some(cursor);
            let ask =
                json!({ "query": query, "variables": { "owner": owner, "name": name, "n": most, "after": after } });
            let a = self.o.post(paths(self.o).0, &[("Authorization", &format!("Bearer {}", self.o.key))], &ask)?;
            if waits(&a) {
                return Err(Trouble::Later(WAIT.into()));
            }
            if a.status == 401 {
                let why = "GitHub does not accept this key. Make a new one there and start again.";
                return Err(Trouble::Never(why.into()));
            }
            // Too much at once is cut off here, or given up on there.
            let cut = a.status == 200 || a.status == 502 || a.status == 504;
            let body = match serde_json::from_str::<Value>(&a.body) {
                Ok(b) if a.status == 200 => b,
                _ if cut && most > 1 => {
                    most = most / 4 + 1;
                    if most == 2 {
                        most = 1;
                    }
                    continue;
                }
                _ => return Err(Trouble::of(&a, "GitHub")),
            };
            if !body["data"]["repository"].is_null() {
                return Ok(body["data"]["repository"].clone());
            }
            let first = &body["errors"][0];
            return Err(match first["type"].as_str().unwrap_or_default() {
                "RATE_LIMITED" => Trouble::Later(WAIT.into()),
                "NOT_FOUND" => Trouble::Never(format!(
                    "This key does not see a repository {} on GitHub. Check the name, and what the key may read.",
                    self.repo
                )),
                _ => Trouble::Never(format!("GitHub refused to say what it has: {}.", text(&first["message"]))),
            });
        }
    }
    fn who(&mut self, v: &Value) -> Option<String> {
        let login = some(&v["login"])?;
        let key = format!("github:{login}");
        if self.people.insert(login.clone()) {
            let name = some(&v["name"]).unwrap_or(login);
            self.out.people.push(Person { key: key.clone(), name, email: None });
        }
        Some(key)
    }
    /// Only this says someone's address without a right that people rarely give a key.
    fn addresses(&mut self, known: &BTreeSet<String>) -> Result<(), Trouble> {
        // Who was asked about has a name already, which not every answer says.
        self.out.people.retain(|p| !known.contains(&p.key));
        for p in &mut self.out.people {
            let login = p.key.trim_start_matches("github:");
            // Programs have a name such as `renovate[bot]` there, and no address.
            if !login.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                continue;
            }
            let path = format!("{}/users/{login}", paths(self.o).1);
            let a = self.o.get(&path, &[("Authorization", &format!("Bearer {}", self.o.key))])?;
            if waits(&a) || a.status >= 500 {
                return Err(Trouble::Later(WAIT.into()));
            }
            if let (200, Ok(u)) = (a.status, serde_json::from_str::<Value>(&a.body)) {
                p.email = some(&u["email"]).map(|e| e.to_lowercase());
                p.name = some(&u["name"]).unwrap_or_else(|| p.name.clone());
            }
        }
        Ok(())
    }
    /// What something in this repository is known by.
    fn name(&self, number: &Value) -> String {
        format!("{}#{number}", self.repo)
    }
    /// `#12`, `owner/name#12`, and addresses of issues and pull requests.
    fn mentions(&self, text: &str) -> Vec<(String, String)> {
        let site = format!("{}/", site(self.o));
        let mut found = BTreeSet::new();
        for word in text.split(|c: char| c.is_whitespace() || "()[]<>\"'`*,;|".contains(c)) {
            let word = word.trim_end_matches(['.', ':', '!', '?']);
            let number = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit());
            if let Some(path) = word.strip_prefix(&site) {
                let parts: Vec<&str> = path.split('/').collect();
                if let [owner, name, "issues" | "pull", n] = parts[..]
                    && number(n)
                {
                    found.insert((word.to_owned(), format!("{owner}/{name}#{n}")));
                }
            } else if let Some((repo, n)) = word.split_once('#')
                && number(n)
            {
                match repo {
                    "" => found.insert((word.to_owned(), format!("{}#{n}", self.repo))),
                    r if r.split('/').count() == 2 => found.insert((word.to_owned(), word.to_owned())),
                    _ => false,
                };
            }
        }
        let mut all: Vec<_> = found.into_iter().collect();
        all.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
        all
    }
    fn item(&mut self, key: String, n: &Value, body: &str, data: Data) -> Item {
        Item {
            key,
            names: vec![],
            url: some(&n["url"]),
            by: self.who(&n["author"]),
            at: time(&n["createdAt"]).unwrap_or(0),
            mentions: self.mentions(body),
            data,
        }
    }

    fn repository(&mut self) -> Result<Option<String>, Trouble> {
        let q = "id name description url createdAt isPrivate isArchived isEmpty defaultBranchRef { name } \
                 hasWikiEnabled discussions(first: 0) { totalCount } \
                 author: owner { __typename login } first: issues(first: $n, after: $after) { totalCount }";
        let r = self.ask(q, "", 1)?;
        let data = Data::Repository(Repository {
            name: text(&r["name"]),
            description: text(&r["description"]),
            private: r["isPrivate"] == true,
            archived: r["isArchived"] == true,
            empty: r["isEmpty"] == true,
            from: format!("{}.git", text(&r["url"])),
            pulls: "refs/pull/*/head".into(),
        });
        let item = self.item(self.repo.to_owned(), &r, "", data);
        self.out.items.push(Item { by: None, ..item });
        let discussions = r["discussions"]["totalCount"].as_u64().unwrap_or(0);
        if discussions > 0 {
            self.missed(
                "discussions",
                "Plumbline does not import discussions yet.",
                "Copy the ones you need to a channel.",
            );
        }
        if r["hasWikiEnabled"] == true {
            let why = "If this repository has a wiki, it is a repository of its own there.";
            self.missed(
                "wiki",
                why,
                "Clone it with .wiki.git at the end of the address, and push its pages into the code.",
            );
        }
        let why = "Settings such as branch rules and secrets do not come along.";
        self.missed("settings", why, "Set them again here, under the repository's settings.");
        Ok(None)
    }
    fn missed(&mut self, part: &str, why: &str, instead: &str) {
        let (key, part) = (self.repo.to_owned(), Some(part.to_owned()));
        self.out.missed.push(Missed { key, part, why: why.into(), instead: Some(instead.into()) });
    }

    /// A milestone there is work with a goal and a day to be done by, which is a project here.
    fn milestones(&mut self, cursor: &str) -> Result<Option<String>, Trouble> {
        let q = format!(
            "milestones(first: $n, after: $after) {{ nodes {{ number title description url createdAt dueOn state \
             author: creator {WHO} }} pageInfo {{ hasNextPage endCursor }} }}"
        );
        let page = self.ask(&q, cursor, 50)?["milestones"].clone();
        for m in list(&page["nodes"]) {
            let goal = text(&m["description"]);
            let data = Data::Project(Project {
                name: text(&m["title"]),
                goal: goal.clone(),
                course: if m["state"] == "CLOSED" { Course::Done } else { Course::Active },
                target: time(&m["dueOn"]).map(day),
                ..Project::default()
            });
            let item = self.item(format!("{} milestone {}", self.repo, m["number"]), m, &goal, data);
            self.out.items.push(Item { names: vec![text(&m["title"])], ..item });
        }
        Ok(more(&page))
    }

    fn issues(&mut self, cursor: &str) -> Result<Option<String>, Trouble> {
        let short = "{ number repository { nameWithOwner } }";
        let q = format!(
            "issues(first: $n, after: $after, orderBy: {{ field: CREATED_AT, direction: ASC }}) {{ nodes {{ \
             id number title body url createdAt closedAt state stateReason author {WHO} assignees(first: 10) {{ nodes {WHO} }} \
             labels(first: 50) {{ nodes {{ name }} }} milestone {{ number }} issueType {{ name }} \
             parent {short} duplicateOf {short} blockedBy(first: 50) {{ nodes {short} }} \
             comments(first: {SAID}) {{ {COMMENTS} }} }} pageInfo {{ hasNextPage endCursor }} }}"
        );
        let page = self.ask(&q, cursor, 30)?["issues"].clone();
        for i in list(&page["nodes"]) {
            let (key, body) = (self.name(&i["number"]), text(&i["body"]));
            let closed = i["state"] == "CLOSED";
            let not_planned = i["stateReason"] == "NOT_PLANNED" || i["stateReason"] == "DUPLICATE";
            let of = |v: &Value| some(&v["repository"]["nameWithOwner"]).map(|r| format!("{r}#{}", v["number"]));
            let at = time(&i["createdAt"]).unwrap_or(0);
            let mut links = Vec::new();
            links.extend(of(&i["parent"]).map(|p| (p, Link::ChildOf)));
            links.extend(of(&i["duplicateOf"]).map(|p| (p, Link::DuplicateOf)));
            links.extend(list(&i["blockedBy"]["nodes"]).filter_map(of).map(|p| (p, Link::BlockedBy)));
            for (to, kind) in links {
                let data = Data::Link { from: key.clone(), to: to.clone(), kind };
                let key = format!("{key} {} {to}", kind.words());
                self.out.items.push(Item { key, names: vec![], url: None, by: None, at, mentions: vec![], data });
            }
            let people: Vec<String> = list(&i["assignees"]["nodes"]).filter_map(|a| self.who(a)).collect();
            if people.len() > 1 {
                self.out.missed.push(Missed {
                    key: key.clone(),
                    part: Some("assignees".into()),
                    why: "One person at a time has a ticket here, so it goes to the first of them.".into(),
                    instead: None,
                });
            }
            self.files(&key, &body);
            let data = Data::Ticket(Box::new(Ticket {
                title: text(&i["title"]),
                description: body.clone(),
                kind: text(&i["issueType"]["name"]),
                stage: match (closed, not_planned) {
                    (false, _) => Stage::NotStarted,
                    (true, false) => Stage::Done,
                    (true, true) => Stage::Cancelled,
                },
                priority: 2,
                assignee: people.into_iter().next(),
                labels: list(&i["labels"]["nodes"]).map(|l| text(&l["name"])).collect(),
                closed_at: time(&i["closedAt"]),
                project: i["milestone"]["number"].as_u64().map(|n| format!("{} milestone {n}", self.repo)),
                ..Ticket::default()
            }));
            let item = self.item(key.clone(), i, &body, data);
            self.out.items.push(item);
            self.comments(&key, &i["number"], "issue", &i["comments"])?;
        }
        Ok(more(&page))
    }
    /// All that was said, also what did not fit beside the issue or pull request.
    fn comments(&mut self, on: &str, number: &Value, what: &str, first: &Value) -> Result<(), Trouble> {
        let mut page = first.clone();
        loop {
            for c in list(&page["nodes"]) {
                let body = text(&c["body"]);
                self.files(on, &body);
                let data = Data::Comment(Comment { on: on.into(), text: body.clone(), ..Comment::default() });
                let item = self.item(text(&c["id"]), c, &body, data);
                self.out.items.push(item);
            }
            let Some(next) = more(&page) else { return Ok(()) };
            let q = format!("it: {what}(number: {number}) {{ comments(first: $n, after: $after) {{ {COMMENTS} }} }}");
            page = self.ask(&q, &next, 100)?["it"]["comments"].clone();
        }
    }

    fn pulls(&mut self, cursor: &str) -> Result<Option<String>, Trouble> {
        let q = format!(
            "pullRequests(first: $n, after: $after, orderBy: {{ field: CREATED_AT, direction: ASC }}) {{ nodes {{ \
             id number title body url createdAt closedAt mergedAt state isDraft isCrossRepository author {WHO} mergedBy {WHO} \
             mergeCommit {{ oid }} baseRefName headRefName headRefOid headRepositoryOwner {{ login }} \
             reviewRequests(first: 20) {{ nodes {{ requestedReviewer {{ ... on User {{ __typename login name }} }} }} }} \
             closingIssuesReferences(first: 20) {{ nodes {{ number repository {{ nameWithOwner }} }} }} \
             comments(first: {SAID}) {{ {COMMENTS} }} reviews(first: {SAID}) {{ {REVIEWS} }} \
             reviewThreads(first: {SAID}) {{ {THREADS} }} }} pageInfo {{ hasNextPage endCursor }} }}"
        );
        let page = self.ask(&q, cursor, 10)?["pullRequests"].clone();
        for p in list(&page["nodes"]) {
            let (key, body) = (self.name(&p["number"]), text(&p["body"]));
            self.files(&key, &body);
            let merged = match (&p["mergeCommit"]["oid"], time(&p["mergedAt"])) {
                (Value::String(c), Some(at)) => {
                    Some(Merged { commit: c.clone(), before: None, at, by: self.who(&p["mergedBy"]) })
                }
                _ => None,
            };
            let fork = (p["isCrossRepository"] == true).then(|| text(&p["headRepositoryOwner"]["login"]));
            if fork.is_some() && p["state"] == "OPEN" {
                self.out.missed.push(Missed {
                    key: key.clone(),
                    part: Some("branch".into()),
                    why: "Its branch is in someone's own copy, so new commits there do not arrive.".into(),
                    instead: Some("Ask its author to open it again here.".into()),
                });
            }
            let closes = list(&p["closingIssuesReferences"]["nodes"])
                .map(|i| format!("{}#{}", text(&i["repository"]["nameWithOwner"]), i["number"]));
            let data = Data::Pull(Box::new(Pull {
                repo: self.repo.to_owned(),
                title: text(&p["title"]),
                description: body.clone(),
                course: match p["state"].as_str().unwrap_or_default() {
                    "MERGED" => PullCourse::Merged,
                    "CLOSED" => PullCourse::Closed,
                    _ if p["isDraft"] == true => PullCourse::Draft,
                    _ => PullCourse::Open,
                },
                branch: match fork {
                    Some(o) => format!("{o}:{}", text(&p["headRefName"])),
                    None => text(&p["headRefName"]),
                },
                into: text(&p["baseRefName"]),
                head: text(&p["headRefOid"]),
                merged,
                closed_at: time(&p["closedAt"]),
                closes: closes.collect(),
                reviewers: list(&p["reviewRequests"]["nodes"])
                    .filter_map(|r| self.who(&r["requestedReviewer"]))
                    .collect(),
            }));
            let item = self.item(key.clone(), p, &body, data);
            self.out.items.push(item);
            self.comments(&key, &p["number"], "pullRequest", &p["comments"])?;
            self.reviews(&key, &p["number"], &p["reviews"])?;
            self.threads(&key, &p["number"], &p["reviewThreads"])?;
        }
        Ok(more(&page))
    }
    fn reviews(&mut self, on: &str, number: &Value, first: &Value) -> Result<(), Trouble> {
        let mut page = first.clone();
        loop {
            for r in list(&page["nodes"]) {
                let body = text(&r["body"]);
                let state = r["state"].as_str().unwrap_or_default();
                let verdict = match state {
                    "APPROVED" => Verdict::Approve,
                    "CHANGES_REQUESTED" => Verdict::RequestChanges,
                    "PENDING" => continue,
                    // It only holds comments on lines, which come by themselves.
                    "COMMENTED" if body.trim().is_empty() => continue,
                    _ => Verdict::Comment,
                };
                self.files(on, &body);
                let commit = text(&r["commit"]["oid"]);
                let data = Data::Review(Review { on: on.into(), verdict, text: body.clone(), commit });
                let mut item = self.item(text(&r["id"]), r, &body, data);
                item.at = time(&r["submittedAt"]).unwrap_or(item.at);
                self.out.items.push(item);
            }
            let Some(next) = more(&page) else { return Ok(()) };
            let q =
                format!("it: pullRequest(number: {number}) {{ reviews(first: $n, after: $after) {{ {REVIEWS} }} }}");
            page = self.ask(&q, &next, 100)?["it"]["reviews"].clone();
        }
    }
    fn threads(&mut self, on: &str, number: &Value, first: &Value) -> Result<(), Trouble> {
        let mut page = first.clone();
        loop {
            for t in list(&page["nodes"]) {
                let line = |a: &str, b: &str| t[a].as_u64().or(t[b].as_u64()).and_then(|n| u32::try_from(n).ok());
                // As they were when it was written, for the commit it was written on.
                let to = line("originalLine", "line");
                let from = line("originalStartLine", "startLine").or(to);
                let mut root: Option<String> = None;
                for c in list(&t["comments"]["nodes"]) {
                    let body = text(&c["body"]);
                    self.files(on, &body);
                    let commit = some(&c["originalCommit"]["oid"]);
                    let lines = match (from, to, commit, &root) {
                        (Some(from), Some(to), Some(commit), None) => Some(Lines {
                            path: text(&t["path"]),
                            before: t["diffSide"] == "LEFT",
                            from: from.min(to),
                            to,
                            commit,
                        }),
                        _ => None,
                    };
                    let id = text(&c["id"]);
                    let settled = root.is_none() && t["isResolved"] == true;
                    let under = root.clone();
                    let data = Data::Comment(Comment { on: on.into(), under, text: body.clone(), lines, settled, ..Comment::default() });
                    root.get_or_insert(id.clone());
                    let item = self.item(id, c, &body, data);
                    self.out.items.push(item);
                }
                if t["comments"]["pageInfo"]["hasNextPage"] == true {
                    self.out.missed.push(Missed {
                        key: on.into(),
                        part: Some(format!("replies on {}", text(&t["path"]))),
                        why: "Only the first 50 answers to one comment on lines are read.".into(),
                        instead: None,
                    });
                }
            }
            let Some(next) = more(&page) else { return Ok(()) };
            let q = format!(
                "it: pullRequest(number: {number}) {{ reviewThreads(first: $n, after: $after) {{ {THREADS} }} }}"
            );
            page = self.ask(&q, &next, 50)?["it"]["reviewThreads"].clone();
        }
    }

    /// Only the other interface gives files an address that a key opens.
    fn releases(&mut self, page: &str) -> Result<Option<String>, Trouble> {
        const PAGE: usize = 5;
        let n: usize = page.parse().unwrap_or(1);
        let path = format!("{}/repos/{}/releases?per_page={PAGE}&page={n}", paths(self.o).1, self.repo);
        let a = self.o.get(&path, &[("Authorization", &format!("Bearer {}", self.o.key))])?;
        let all: Value = match serde_json::from_str(&a.body) {
            Ok(v) if a.status == 200 => v,
            _ if a.status == 200 => {
                return Err(Trouble::Never("The notes of the releases are too long to read.".into()));
            }
            _ if waits(&a) => return Err(Trouble::Later(WAIT.into())),
            _ => return Err(Trouble::of(&a, "GitHub")),
        };
        for r in list(&all) {
            let notes = text(&r["body"]);
            self.files(&text(&r["tag_name"]), &notes);
            let files = list(&r["assets"]).filter_map(|a| {
                Some(Attached { url: some(&a["url"])?, name: text(&a["name"]), size: a["size"].as_u64() })
            });
            let data = Data::Release(Release {
                repo: self.repo.to_owned(),
                tag: text(&r["tag_name"]),
                title: some(&r["name"]).unwrap_or_else(|| text(&r["tag_name"])),
                notes: notes.clone(),
                early: r["prerelease"] == true,
                published_at: (r["draft"] != true).then(|| time(&r["published_at"])).flatten(),
                files: files.collect(),
            });
            let about = json!({ "url": r["html_url"], "createdAt": r["created_at"], "author": r["author"] });
            // Drafts can have the same tag.
            let item = self.item(format!("{} release {}", self.repo, r["id"]), &about, &notes, data);
            self.out.items.push(Item { names: vec![text(&r["tag_name"])], ..item });
        }
        Ok((all.as_array().map_or(0, Vec::len) == PAGE).then(|| (n + 1).to_string()))
    }

    /// Files in a private repository are only shown to those who are signed in there.
    fn files(&mut self, key: &str, text: &str) {
        let places = ["https://github.com/user-attachments/", "https://user-images.githubusercontent.com/"];
        let own = format!("{}/{}/files/", site(self.o), self.repo);
        if places.iter().any(|p| text.contains(p)) || text.contains(&own) {
            self.out.missed.push(Missed {
                key: key.into(),
                part: Some("files".into()),
                why: "Pictures and files in its text stay on GitHub, and may need a sign-in there.".into(),
                instead: Some("Upload the ones you need here.".into()),
            });
        }
    }
}
const COMMENTS: &str = "nodes { id body url createdAt author { __typename login ... on User { name } } } \
                        pageInfo { hasNextPage endCursor }";
const REVIEWS: &str = "nodes { id body url state createdAt submittedAt commit { oid } \
                       author { __typename login ... on User { name } } } pageInfo { hasNextPage endCursor }";
const THREADS: &str = "nodes { isResolved path diffSide line startLine originalLine originalStartLine \
                       comments(first: 50) { nodes { id body url createdAt originalCommit { oid } \
                       author { __typename login ... on User { name } } } pageInfo { hasNextPage } } } \
                       pageInfo { hasNextPage endCursor }";
