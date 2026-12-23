use super::{Change, Opening, Order, TicketChange};
use crate::item::{Stage, Verdict};
use crate::services::github::{graph, list, rest, some, text};
use crate::services::{Out, Trouble};
use serde_json::{Map, Value, json};

pub fn send(o: &Out, order: &Order) -> Result<String, Trouble> {
    match &order.change {
        Change::Ticket(t) => ticket(o, order, t),
        Change::Pull { title, description, open } => {
            let mut f = Map::new();
            title.iter().for_each(|t| drop(f.insert("title".into(), json!(t))));
            description.iter().for_each(|d| drop(f.insert("body".into(), json!(d))));
            open.iter().for_each(|o| drop(f.insert("state".into(), json!(if *o { "open" } else { "closed" }))));
            let key = there(order)?;
            let (repo, n) = parts(key)?;
            rest(o, "PATCH", &format!("/repos/{repo}/pulls/{n}"), Some(&f.into()))?;
            Ok(key.to_owned())
        }
        Change::Open(p) => opening(o, order, p),
        Change::Comment { on, under, text } => comment(o, order, on, under.as_deref(), text),
        Change::Review { on, verdict, text, commit } => review(o, order, on, *verdict, text, commit),
    }
}
fn opening(o: &Out, order: &Order, p: &Opening) -> Result<String, Trouble> {
    let repo = &p.repo;
    if let Some(key) = &order.key {
        let (repo, n) = parts(key)?;
        let body = json!({ "title": p.title, "body": renewed(order, &p.description) });
        rest(o, "PATCH", &format!("/repos/{repo}/pulls/{n}"), Some(&body))?;
        return Ok(key.clone());
    }
    if order.again {
        let path = format!("/repos/{repo}/pulls?state=all&sort=created&direction=desc&per_page=50");
        let last = rest(o, "GET", &path, None)?;
        let mark = mark(&order.token);
        if let Some(p) = list(&last).find(|p| text(&p["body"]).contains(&mark)) {
            return Ok(format!("{repo}#{}", p["number"]));
        }
    }
    let body = json!({
        "title": p.title, "body": marked(&p.description, &order.token), "head": p.branch, "base": p.into, "draft": p.draft,
    });
    let made = rest(o, "POST", &format!("/repos/{repo}/pulls"), Some(&body))?;
    Ok(format!("{repo}#{}", made["number"]))
}
fn there(order: &Order) -> Result<&str, Trouble> {
    order.key.as_deref().ok_or_else(|| Trouble::Never("A pull request is opened there by pushing its branch.".into()))
}
/// `owner/name#12`.
fn parts(key: &str) -> Result<(&str, &str), Trouble> {
    key.split_once('#').ok_or_else(|| Trouble::Never(format!("GitHub has nothing called {key}.")))
}
/// Seen by nobody there, and found again if nobody knows whether something was made.
fn mark(token: &str) -> String {
    format!("<!-- {} -->", token.replace("--", "-"))
}
fn marked(body: &str, token: &str) -> String {
    format!("{body}{}{}", if body.is_empty() { "" } else { "\n\n" }, mark(token))
}
/// The new text of something. It has to be found once more if this is cut off as well.
fn renewed(order: &Order, body: &str) -> String {
    if order.again { marked(body, &order.token) } else { body.into() }
}

fn ticket(o: &Out, order: &Order, t: &TicketChange) -> Result<String, Trouble> {
    let mut f = Map::new();
    let mut set = |k: &str, v: Value| drop(f.insert(k.into(), v));
    if let Some(x) = &t.title {
        set("title", json!(x));
    }
    if let Some((stage, _)) = &t.stage {
        // It knows open and closed, and why.
        let (state, why) = match stage {
            Stage::Done => ("closed", json!("completed")),
            Stage::Cancelled => ("closed", json!("not_planned")),
            _ => ("open", json!("reopened")),
        };
        set("state", json!(state));
        set("state_reason", why);
    }
    if let Some(a) = &t.assignee {
        set("assignees", json!(a.iter().map(|a| a.trim_start_matches("github:")).collect::<Vec<_>>()));
    }
    if let Some(l) = &t.labels {
        set("labels", json!(l));
    }
    if let Some(key) = &order.key {
        t.description.iter().for_each(|d| drop(f.insert("body".into(), json!(renewed(order, d)))));
        if !f.is_empty() {
            let (repo, n) = parts(key)?;
            rest(o, "PATCH", &format!("/repos/{repo}/issues/{n}"), Some(&f.into()))?;
        }
        return Ok(key.clone());
    }
    let repo = &order.within;
    if order.again {
        let last =
            rest(o, "GET", &format!("/repos/{repo}/issues?state=all&sort=created&direction=desc&per_page=50"), None)?;
        let mark = mark(&order.token);
        if let Some(i) = list(&last).find(|i| text(&i["body"]).contains(&mark)) {
            return Ok(format!("{repo}#{}", i["number"]));
        }
    }
    let body = marked(t.description.as_deref().unwrap_or_default(), &order.token);
    // A new one is open, whatever is asked for.
    let closed = f.remove("state").zip(f.remove("state_reason")).filter(|(s, _)| s == "closed");
    f.insert("body".into(), json!(body));
    let made = rest(o, "POST", &format!("/repos/{repo}/issues"), Some(&f.into()))?;
    let key = format!("{repo}#{}", made["number"]);
    if let Some((state, why)) = closed {
        let path = format!("/repos/{repo}/issues/{}", made["number"]);
        rest(o, "PATCH", &path, Some(&json!({ "state": state, "state_reason": why })))?;
    }
    Ok(key)
}

/// What the interface calls an issue or a pull request, with the last things said in it.
fn subject(o: &Out, key: &str) -> Result<Value, Trouble> {
    let (repo, n) = parts(key)?;
    let (owner, name) = repo.split_once('/').unwrap_or((repo, ""));
    let q = "query($owner: String!, $name: String!, $n: Int!) { repository(owner: $owner, name: $name) { \
             issueOrPullRequest(number: $n) { ... on Issue { id comments(last: 50) { nodes { id body } } } \
             ... on PullRequest { id comments(last: 50) { nodes { id body } } reviews(last: 50) { nodes { id body } } } } } }";
    let n: u64 = n.parse().unwrap_or(0);
    let found = graph(o, q, &json!({ "owner": owner, "name": name, "n": n }))?;
    let it = &found["repository"]["issueOrPullRequest"];
    if it.is_null() { Err(Trouble::Never(format!("{key} is no longer on GitHub."))) } else { Ok(it.clone()) }
}
fn made_before(order: &Order, all: &Value) -> Option<String> {
    let mark = mark(&order.token);
    let found = list(&all["nodes"]).find(|c| text(&c["body"]).contains(&mark));
    found.filter(|_| order.again).and_then(|c| some(&c["id"]))
}
fn made(v: &Value) -> Result<String, Trouble> {
    some(v).ok_or_else(|| Trouble::Later("GitHub did not say what it made.".into()))
}
fn comment(o: &Out, order: &Order, on: &str, under: Option<&str>, body: &str) -> Result<String, Trouble> {
    if let Some(key) = &order.key {
        // One on lines is of another kind there.
        let q = if key.starts_with("PRRC_") {
            "mutation($id: ID!, $body: String!) { updatePullRequestReviewComment(input: { pullRequestReviewCommentId: $id, body: $body }) { clientMutationId } }"
        } else {
            "mutation($id: ID!, $body: String!) { updateIssueComment(input: { id: $id, body: $body }) { clientMutationId } }"
        };
        graph(o, q, &json!({ "id": key, "body": renewed(order, body) }))?;
        return Ok(key.clone());
    }
    let body = marked(body, &order.token);
    if let Some(under) = under.filter(|u| u.starts_with("PRRC_")) {
        return answer(o, order, under, &body);
    }
    let it = subject(o, on)?;
    if let Some(id) = made_before(order, &it["comments"]) {
        return Ok(id);
    }
    let q = "mutation($on: ID!, $body: String!) { addComment(input: { subjectId: $on, body: $body }) { commentEdge { node { id } } } }";
    made(&graph(o, q, &json!({ "on": it["id"], "body": body }))?["addComment"]["commentEdge"]["node"]["id"])
}
/// An answer to a comment on lines.
fn answer(o: &Out, order: &Order, under: &str, body: &str) -> Result<String, Trouble> {
    let q = "query($id: ID!) { node(id: $id) { ... on PullRequestReviewComment { fullDatabaseId pullRequest { number \
             repository { nameWithOwner } } } } }";
    let c = graph(o, q, &json!({ "id": under }))?["node"].clone();
    let (repo, n) = (text(&c["pullRequest"]["repository"]["nameWithOwner"]), &c["pullRequest"]["number"]);
    if repo.is_empty() {
        return Err(Trouble::Never("The comment that this answers is no longer on GitHub.".into()));
    }
    if order.again {
        let last =
            rest(o, "GET", &format!("/repos/{repo}/pulls/{n}/comments?sort=created&direction=desc&per_page=50"), None)?;
        let mark = mark(&order.token);
        if let Some(c) = list(&last).find(|c| text(&c["body"]).contains(&mark)) {
            return made(&c["node_id"]);
        }
    }
    // A large number comes as text.
    let to = c["fullDatabaseId"].as_str().map_or_else(|| c["fullDatabaseId"].to_string(), Into::into);
    let done =
        rest(o, "POST", &format!("/repos/{repo}/pulls/{n}/comments/{to}/replies"), Some(&json!({ "body": body })))?;
    made(&done["node_id"])
}
fn review(o: &Out, order: &Order, on: &str, verdict: Verdict, body: &str, commit: &str) -> Result<String, Trouble> {
    // The key may belong to someone else than whoever approved here, and an approval there lets
    // code in. So what they think is told, and does not count there, as theirs does not count here.
    let word = match verdict {
        Verdict::Approve => "Approved in Plumbline.",
        Verdict::RequestChanges => "Asked for changes in Plumbline.",
        Verdict::Comment => "",
    };
    let body = [word, body].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
    if let Some(key) = &order.key {
        let q = "mutation($id: ID!, $body: String!) { updatePullRequestReview(input: { pullRequestReviewId: $id, body: $body }) { clientMutationId } }";
        graph(o, q, &json!({ "id": key, "body": renewed(order, &body) }))?;
        return Ok(key.clone());
    }
    let it = subject(o, on)?;
    if let Some(id) = made_before(order, &it["reviews"]) {
        return Ok(id);
    }
    let input = json!({ "pullRequestId": it["id"], "commitOID": commit, "event": "COMMENT", "body": marked(&body, &order.token) });
    let q = "mutation($input: AddPullRequestReviewInput!) { addPullRequestReview(input: $input) { pullRequestReview { id } } }";
    made(&graph(o, q, &json!({ "input": input }))?["addPullRequestReview"]["pullRequestReview"]["id"])
}
