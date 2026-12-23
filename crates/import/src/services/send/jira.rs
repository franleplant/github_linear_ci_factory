use super::{Change, Order, TicketChange};
use crate::item::Stage;
use crate::services::jira::{fields, get, id, list, some, text, write};
use crate::services::{Out, Trouble, adf};
use serde_json::{Map, Value, json};

pub fn send(o: &Out, order: &Order) -> Result<String, Trouble> {
    match &order.change {
        Change::Ticket(t) => ticket(o, order, t),
        Change::Comment { on, text, .. } => comment(o, order, on, text),
        Change::Pull { .. } | Change::Open(_) | Change::Review { .. } => {
            Err(Trouble::Never("Jira has no pull requests.".into()))
        }
    }
}

fn ticket(o: &Out, order: &Order, t: &TicketChange) -> Result<String, Trouble> {
    let mut f = Map::new();
    let mut set = |k: &str, v: Value| drop(f.insert(k.into(), v));
    if let Some(x) = &t.title {
        // It takes one line, of at most this length.
        let line: String = x.replace('\n', " ").chars().take(255).collect();
        set("summary", json!(line));
    }
    if let Some(x) = &t.description {
        set("description", adf::document(x));
    }
    if let Some(p) = t.priority {
        let name = ["Highest", "High", "Medium", "Low", "Lowest"][usize::from(p.min(4))];
        set("priority", json!({ "name": name }));
    }
    if let Some(a) = &t.assignee {
        set("assignee", json!(a.as_deref().map(|a| json!({ "accountId": a.trim_start_matches("jira:") }))));
    }
    if let Some(all) = &t.labels {
        // A label is one word there.
        let all: Vec<String> = all.iter().map(|l| l.split_whitespace().collect::<Vec<_>>().join("-")).collect();
        set("labels", json!(all));
    }
    if let Some(d) = &t.due {
        set("duedate", json!(d));
    }
    if let Some(e) = &t.estimate
        && let Some(points) = fields(o)?.points.first()
    {
        set(points, json!(e));
    }
    let key = match &order.key {
        Some(key) => {
            if !f.is_empty() {
                write(o, "PUT", &format!("/rest/api/3/issue/{key}"), &json!({ "fields": f }))?;
            }
            key.clone()
        }
        None => {
            let made = if order.again { before(o, order, t)? } else { None };
            match made {
                Some(key) => key,
                None => {
                    f.insert("project".into(), json!({ "key": order.within }));
                    f.insert("issuetype".into(), json!({ "id": kind(o, &order.within)? }));
                    id(&write(o, "POST", "/rest/api/3/issue", &json!({ "fields": f }))?["id"])
                }
            }
        }
    };
    if let Some((stage, name)) = &t.stage {
        course(o, &key, *stage, name.as_deref())?;
    }
    Ok(key)
}
/// An ordinary issue: neither a part of another nor one that has parts.
fn kind(o: &Out, project: &str) -> Result<String, Trouble> {
    let all = get(o, &format!("/rest/api/3/issue/createmeta/{project}/issuetypes"))?;
    let level = |t: &&Value| t["subtask"] != true && t["hierarchyLevel"].as_i64().unwrap_or(0) == 0;
    let all: Vec<&Value> = list(&all["issueTypes"]).filter(level).collect();
    let task = all.iter().find(|t| t["name"] == "Task").or(all.first());
    task.map(|t| id(&t["id"]))
        .ok_or_else(|| Trouble::Never(format!("Jira lets nobody create a ticket in {project} with this key.")))
}
/// Jira cannot be told twice without making two, so what was made before is looked for: by this
/// account, lately, with this name.
fn before(o: &Out, order: &Order, t: &TicketChange) -> Result<Option<String>, Trouble> {
    let jql = format!(
        "project = \"{}\" AND creator = currentUser() AND created >= \"-1d\"",
        order.within.replace(['"', '\\'], "")
    );
    let found =
        write(o, "POST", "/rest/api/3/search/jql", &json!({ "jql": jql, "maxResults": 100, "fields": ["summary"] }))?;
    let same = |i: &&Value| some(&i["fields"]["summary"]) == t.title;
    Ok(list(&found["issues"]).find(same).map(|i| id(&i["id"])))
}
/// A status there is only reached by the ways its workflow allows.
fn course(o: &Out, key: &str, stage: Stage, name: Option<&str>) -> Result<(), Trouble> {
    let now = get(o, &format!("/rest/api/3/issue/{key}?fields=status"))?;
    let fits = |s: &Value| {
        let lower = text(&s["name"]).to_lowercase();
        let is = |w: &str| lower.contains(w);
        match (s["statusCategory"]["key"].as_str().unwrap_or_default(), stage) {
            ("done", Stage::Cancelled) => is("cancel") || is("won") || is("declin") || is("reject"),
            ("done", Stage::Done) => !(is("cancel") || is("won") || is("declin") || is("reject")),
            ("indeterminate", Stage::InReview) => is("review"),
            ("indeterminate", Stage::InProgress) => !is("review"),
            ("new", Stage::Backlog | Stage::Triage) => is("backlog"),
            ("new", Stage::NotStarted) => !is("backlog"),
            _ => false,
        }
    };
    let near = |s: &Value| {
        let c = s["statusCategory"]["key"].as_str().unwrap_or_default();
        c == match stage {
            Stage::Done | Stage::Cancelled => "done",
            Stage::InProgress | Stage::InReview => "indeterminate",
            _ => "new",
        }
    };
    let status = &now["fields"]["status"];
    let called = |s: &Value| name.is_some_and(|n| text(&s["name"]).eq_ignore_ascii_case(n));
    if called(status) {
        return Ok(());
    }
    let all = get(o, &format!("/rest/api/3/issue/{key}/transitions"))?;
    let all: Vec<&Value> = list(&all["transitions"]).collect();
    let to = all
        .iter()
        .find(|t| called(&t["to"]))
        .or_else(|| if fits(status) { None } else { all.iter().find(|t| fits(&t["to"])) });
    let to = to.or_else(|| if near(status) { None } else { all.iter().find(|t| near(&t["to"])) });
    match to {
        Some(t) => {
            write(
                o,
                "POST",
                &format!("/rest/api/3/issue/{key}/transitions"),
                &json!({ "transition": { "id": id(&t["id"]) } }),
            )?;
            Ok(())
        }
        None if near(status) => Ok(()),
        None => {
            Err(Trouble::Never("The workflow in Jira allows no way to this status from where the issue is.".into()))
        }
    }
}
fn comment(o: &Out, order: &Order, on: &str, body: &str) -> Result<String, Trouble> {
    // Where customers write in, they would otherwise read what the team says among itself here.
    let inside = json!([{ "key": "sd.public.comment", "value": { "internal": true } }]);
    let doc = json!({ "body": adf::document(body), "properties": inside });
    if let Some(key) = &order.key {
        write(o, "PUT", &format!("/rest/api/3/issue/{on}/comment/{}", key.trim_start_matches("comment ")), &doc)?;
        return Ok(key.clone());
    }
    if order.again {
        let last = get(o, &format!("/rest/api/3/issue/{on}/comment?orderBy=-created&maxResults=50"))?;
        let want = adf::markdown(&doc["body"]);
        if let Some(c) = list(&last["comments"]).find(|c| adf::markdown(&c["body"]) == want) {
            return Ok(format!("comment {}", id(&c["id"])));
        }
    }
    let made = write(o, "POST", &format!("/rest/api/3/issue/{on}/comment"), &doc)?;
    Ok(format!("comment {}", id(&made["id"])))
}
