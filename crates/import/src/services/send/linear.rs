use super::{Change, Order, TicketChange};
use crate::item::Stage;
use crate::services::linear::{call, list, some, text};
use crate::services::{Out, Trouble};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

pub fn send(o: &Out, order: &Order) -> Result<String, Trouble> {
    match &order.change {
        Change::Ticket(t) => ticket(o, order, t),
        Change::Comment { on, under, text } => comment(o, order, on, under.as_deref(), text),
        Change::Pull { .. } | Change::Open(_) | Change::Review { .. } => {
            Err(Trouble::Never("Linear has no pull requests.".into()))
        }
    }
}
/// Linear takes an identifier of ours for what is new, so that asking twice makes one.
fn own(token: &str) -> String {
    let h: String = Sha256::digest(token).iter().take(16).map(|b| format!("{b:02x}")).collect();
    // A random identifier says of itself that it is one.
    format!("{}-{}-4{}-8{}-{}", &h[..8], &h[8..12], &h[13..16], &h[17..20], &h[20..32])
}
fn there(o: &Out, what: &str, id: &str) -> Result<bool, Trouble> {
    let q = format!(
        "query($id: ID!) {{ {what}(filter: {{ id: {{ eq: $id }} }}, includeArchived: true) {{ nodes {{ id }} }} }}"
    );
    Ok(list(&call(o, &q, &json!({ "id": id }))?[what]["nodes"]).next().is_some())
}

const TEAM: &str = "id states { nodes { id name type position } } labels(first: 250) { nodes { id name } }";

fn ticket(o: &Out, order: &Order, t: &TicketChange) -> Result<String, Trouble> {
    let team = match &order.key {
        Some(key) => {
            let q = format!("query($id: String!) {{ issue(id: $id) {{ team {{ {TEAM} }} }} }}");
            call(o, &q, &json!({ "id": key }))?["issue"]["team"].clone()
        }
        None => {
            let q =
                format!("query($key: String!) {{ teams(filter: {{ key: {{ eq: $key }} }}) {{ nodes {{ {TEAM} }} }} }}");
            call(o, &q, &json!({ "key": order.within }))?["teams"]["nodes"][0].clone()
        }
    };
    if team.is_null() {
        return Err(Trouble::Never("The key does not see this team in Linear any more.".into()));
    }
    let mut input = Map::new();
    let mut set = |k: &str, v: Value| drop(input.insert(k.into(), v));
    if let Some(x) = &t.title {
        set("title", json!(x));
    }
    if let Some(x) = &t.description {
        set("description", json!(x));
    }
    if let Some((stage, name)) = &t.stage {
        set("stateId", json!(state(&team, *stage, name.as_deref())?));
    }
    if let Some(p) = t.priority {
        // As it is read: ours begin with the most urgent.
        set(
            "priority",
            json!(match p {
                0 => 1,
                1 => 2,
                2 => 3,
                _ => 4,
            }),
        );
    }
    if let Some(a) = &t.assignee {
        set("assigneeId", json!(a.as_deref().map(|a| a.trim_start_matches("linear:"))));
    }
    if let Some(e) = &t.estimate {
        set("estimate", json!(e));
    }
    if let Some(d) = &t.due {
        set("dueDate", json!(d));
    }
    if let Some(names) = &t.labels {
        let mut ids = Vec::new();
        for n in names {
            ids.push(label(o, &team, n)?);
        }
        set("labelIds", json!(ids));
    }
    if let Some(key) = &order.key {
        let q = "mutation($id: String!, $input: IssueUpdateInput!) { issueUpdate(id: $id, input: $input) { success } }";
        call(o, q, &json!({ "id": key, "input": input }))?;
        return Ok(key.clone());
    }
    let id = own(&order.token);
    if !(order.again && there(o, "issues", &id)?) {
        input.insert("id".into(), json!(id));
        input.insert("teamId".into(), team["id"].clone());
        let q = "mutation($input: IssueCreateInput!) { issueCreate(input: $input) { success } }";
        call(o, q, &json!({ "input": input }))?;
    }
    Ok(id)
}
fn state(team: &Value, stage: Stage, name: Option<&str>) -> Result<String, Trouble> {
    let kind = match stage {
        Stage::Triage => "triage",
        Stage::Backlog => "backlog",
        Stage::NotStarted => "unstarted",
        Stage::InProgress | Stage::InReview => "started",
        Stage::Done => "completed",
        Stage::Cancelled => "canceled",
    };
    let mut all: Vec<&Value> = list(&team["states"]["nodes"]).filter(|s| s["type"] == kind).collect();
    all.sort_by(|a, b| a["position"].as_f64().unwrap_or(0.0).total_cmp(&b["position"].as_f64().unwrap_or(0.0)));
    let called = |s: &&&Value| name.is_some_and(|n| text(&s["name"]).eq_ignore_ascii_case(n));
    let review = |s: &&&Value| (stage == Stage::InReview) == text(&s["name"]).to_lowercase().contains("review");
    let found = all.iter().find(called).or(all.iter().find(review)).or(all.first());
    // Not every team has triage.
    found
        .and_then(|s| some(&s["id"]))
        .ok_or_else(|| Trouble::Never(format!("This team in Linear has no status for it ({kind}).")))
}
fn label(o: &Out, team: &Value, name: &str) -> Result<String, Trouble> {
    let same = |l: &&Value| text(&l["name"]).eq_ignore_ascii_case(name);
    if let Some(id) = list(&team["labels"]["nodes"]).find(same).and_then(|l| some(&l["id"])) {
        return Ok(id);
    }
    // Some belong to the whole workspace.
    let q = "query($name: String!) { issueLabels(filter: { name: { eqIgnoreCase: $name }, team: { null: true } }) { nodes { id } } }";
    if let Some(id) = some(&call(o, q, &json!({ "name": name }))?["issueLabels"]["nodes"][0]["id"]) {
        return Ok(id);
    }
    let q = "mutation($input: IssueLabelCreateInput!) { issueLabelCreate(input: $input) { issueLabel { id } } }";
    let made = call(o, q, &json!({ "input": { "name": name, "teamId": team["id"] } }))?;
    some(&made["issueLabelCreate"]["issueLabel"]["id"])
        .ok_or_else(|| Trouble::Later("Linear did not make a label.".into()))
}
fn comment(o: &Out, order: &Order, on: &str, under: Option<&str>, body: &str) -> Result<String, Trouble> {
    if let Some(key) = &order.key {
        let q =
            "mutation($id: String!, $input: CommentUpdateInput!) { commentUpdate(id: $id, input: $input) { success } }";
        call(o, q, &json!({ "id": key, "input": { "body": body } }))?;
        return Ok(key.clone());
    }
    let id = own(&order.token);
    if !(order.again && there(o, "comments", &id)?) {
        let q = "mutation($input: CommentCreateInput!) { commentCreate(input: $input) { success } }";
        call(o, q, &json!({ "input": { "id": id, "issueId": on, "parentId": under, "body": body } }))?;
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_identifier_of_ours_looks_like_one_of_theirs() {
        let id = super::own("import/ticket:k3f9");
        assert_eq!(id.split('-').map(str::len).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
        assert!(id.as_bytes()[14] == b'4' && id.as_bytes()[19] == b'8' && id == super::own("import/ticket:k3f9"));
        assert_ne!(id, super::own("import/ticket:k3f8"));
    }
}
