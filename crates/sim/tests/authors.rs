//! What an agent, or a person with less access, does to a workflow never lets it do more for them than
//! they could themselves, and ends when a person accepts the workflow on purpose (CODE-18, ACC-12).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::sync::Arc;

struct Org {
    engine: Engine,
    owner: String,
    /// It manages the team `core`, and uses workflows and tickets.
    agent: String,
}
const AGENT: &str =
    "name = 'Helper'\ninstructions = 'Help.'\ntools = ['workflows.*', 'tickets.*']\nmay = { manage = ['team:core'] }";

impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let owner = world::found(&engine, "r").owner;
        let mut o = Org { engine, owner, agent: String::new() };
        o.ok("access.create_team", json!({ "name": "Other", "handle": "other" }));
        o.ok("machines.add", json!({ "place": "org", "name": "M", "hash": sha256_hex(b"key") }));
        o.agent = id(&o.ok("agents.save", json!({ "text": AGENT }))["agent"]);
        o
    }
    fn ask(&self, who: &str, op: &str, input: Value) -> Result<Value, String> {
        // People do things on their own pages here. An agent never does.
        let who = Actor { in_person: who != self.agent, ..Actor::member(who, "web") };
        world::ask(&self.engine, "r", &who, op, input, None, 10).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => format!("{} {}", r.message, r.detail),
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.by(&self.owner, op, input)
    }
    fn by(&self, who: &str, op: &str, input: Value) -> Value {
        self.ask(who, op, input).unwrap_or_else(|why| panic!("{op}: {why}"))
    }
    fn person(&self, name: &str, teams: &[(&str, &str)]) -> String {
        let person = id(&self.ok("access.add_member", json!({ "name": name, "kind": "person", "role": "member" })));
        for (team, level) in teams {
            self.give(&person, team, level);
        }
        person
    }
    fn give(&self, to: &str, team: &str, level: &str) {
        let to = json!({ "member": to });
        self.ok("access.give", json!({ "place": format!("team:{team}"), "to": to, "level": level }));
    }
    fn save(&self, who: &str, text: &str) -> String {
        id(&self.by(who, "workflows.save", json!({ "place": "team:core", "text": text, "on": true })))
    }
    fn change(&self, who: &str, workflow: &str, text: &str) -> Value {
        self.by(who, "workflows.save", json!({ "workflow": workflow, "text": text }))
    }
    fn page(&self, workflow: &str) -> Value {
        self.ok("workflows.get", json!({ "workflow": workflow }))
    }
    fn held_back(&self, workflow: &str) -> Vec<String> {
        serde_json::from_value(self.page(workflow)["authors"]["held_back"].clone()).unwrap()
    }
    fn accept(&self, who: &str, workflow: &str, version: u64) -> Result<Value, String> {
        self.ask(who, "workflows.accept", json!({ "workflow": workflow, "version": version }))
    }
    fn settle(&self) {
        let e = &self.engine;
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, 10).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", 10).unwrap())
        {}
    }
    /// Starts it by hand and gives how the run stands once nothing more happens by itself.
    fn run(&self, workflow: &str) -> Value {
        let run = id(&self.ok("workflows.start", json!({ "workflow": workflow })));
        self.settle();
        self.ok("runs.get", json!({ "run": run }))
    }
    fn state(&self, run: &Value) -> Value {
        self.settle();
        self.ok("runs.get", json!({ "run": run["run"]["id"] }))["run"]["state"].clone()
    }
}
fn id(of: &Value) -> String {
    of["id"].as_str().unwrap_or_else(|| panic!("{of}")).to_owned()
}
/// Creates a ticket in each team, one after the other.
fn tickets(teams: &[&str]) -> String {
    let may: Vec<String> = teams.iter().map(|t| format!("'team:{t}'")).collect();
    let mut text = format!("name = 'Tickets'\non = [{{ by_hand = true }}]\nmay = {{ write = [{}] }}\n", may.join(", "));
    for t in teams {
        text += &format!(
            "[[steps]]\nid = '{t}'\nact = {{ op = 'tickets.create', input = {{ team = '{t}', title = 'From it' }} }}\n"
        );
    }
    text
}

#[test]
fn a_workflow_stays_within_the_agent_that_added_it_until_a_person_accepts_it() {
    let o = Org::new();
    let w = o.save(&o.agent, &tickets(&["core"]));
    let page = o.page(&w);
    assert_eq!(page["workflow"]["owner"], json!(o.owner), "the sponsor answers for it");
    assert_eq!(page["authors"]["agents"], json!([o.agent]));
    assert_eq!(o.run(&w)["run"]["state"], "succeeded");
    // What the agent loses, the workflow loses, although its owner has it.
    let less = AGENT.replace(", 'tickets.*'", "");
    o.ok("agents.save", json!({ "agent": o.agent, "text": less }));
    assert_eq!(o.run(&w)["run"]["state"], "failed");
    // The agent gets it back, and more. The workflow gets back only what the agent could do then.
    let more = AGENT.replace("['team:core']", "['team:core', 'team:other']");
    o.ok("agents.save", json!({ "agent": o.agent, "text": more }));
    assert_eq!(o.run(&w)["run"]["state"], "succeeded");
    let wider = o.change(&o.owner, &w, &tickets(&["core", "other"]));
    assert_eq!(wider["version"], 2, "{wider}");
    assert_eq!(o.held_back(&w), ["Change things in team:other"]);
    assert_eq!(o.run(&w)["run"]["state"], "failed");
    // Only a person clears it, on purpose.
    let input = json!({ "workflow": w, "version": 2 });
    assert!(o.ask(&o.agent, "workflows.accept", input).is_err());
    o.accept(&o.owner, &w, 2).unwrap();
    assert_eq!((o.held_back(&w), &o.page(&w)["authors"]["agents"]), (vec![], &json!([])));
    assert_eq!(o.run(&w)["run"]["state"], "succeeded");
}

#[test]
fn an_agent_changes_a_stronger_workflow_only_with_a_person() {
    let o = Org::new();
    let strong = o.save(&o.owner, &tickets(&["core", "other"]));
    let waits = o.change(&o.agent, &strong, &tickets(&["core", "other"]).replace("From it", "Other"));
    assert_eq!((&waits["version"], &waits["waits"]["version"]), (&json!(1), &json!(2)), "{waits}");
    assert_eq!(waits["waits"]["beyond"], json!(["Change things in team:other"]));
    // One that can do no more than the agent changes at once, and its owner stays.
    let plain = o.save(&o.owner, &tickets(&["core"]));
    let changed = o.change(&o.agent, &plain, &tickets(&["core"]).replace("From it", "Other"));
    assert_eq!((&changed["version"], &changed["waits"], &changed["owner"]), (&json!(2), &Value::Null, &json!(o.owner)));
    assert_eq!(o.page(&plain)["authors"]["agents"], json!([o.agent]));
    // The stronger one goes on as before, and as the agent wants it once a person accepts.
    assert_eq!(o.run(&strong)["run"]["version"], 1);
    o.accept(&o.owner, &strong, 2).unwrap();
    let run = o.run(&strong);
    assert_eq!((&run["run"]["version"], &run["run"]["state"]), (&json!(2), &json!("succeeded")));
}

#[test]
fn a_person_with_less_access_waits_for_others_who_can_accept_together() {
    let o = Org::new();
    let w = o.save(&o.owner, &tickets(&["core", "other"]));
    let ana = o.person("Ana", &[("core", "manage")]);
    let bo = o.person("Bo", &[("core", "manage"), ("other", "write")]);
    let cy = o.person("Cy", &[("core", "manage")]);
    let text = tickets(&["core", "other"]).replace("From it", "By Ana");
    let waits = o.change(&ana, &w, &text);
    assert_eq!(waits["waits"]["beyond"], json!(["Change things in team:other"]), "{waits}");
    // Someone with no more than Ana cannot finish it, and Bo can.
    let still = o.accept(&cy, &w, 2).unwrap();
    assert_eq!((&still["version"], &still["waits"]["accepted"]), (&json!(1), &json!([cy])), "{still}");
    assert!(o.accept(&ana, &w, 2).is_err(), "it adds nothing");
    let done = o.accept(&bo, &w, 2).unwrap();
    assert_eq!((&done["version"], &done["waits"]), (&json!(2), &Value::Null));
    assert_eq!(done["owner"], json!(o.owner));
    assert_eq!((o.held_back(&w), &o.run(&w)["run"]["state"]), (vec![], &json!("succeeded")));
}

/// Access that comes later does not reach what someone changed before they had it.
#[test]
fn a_change_counts_as_accepted_only_for_what_its_author_could_do_then() {
    let o = Org::new();
    let ana = o.person("Ana", &[("core", "manage")]);
    let w = o.save(&ana, &tickets(&["core"]));
    o.give(&ana, "other", "write");
    let changed = o.change(&ana, &w, &tickets(&["core", "other"]));
    assert_eq!(changed["version"], 2, "she has it now, so it does not wait");
    // The two changes add up, and the first was made without it.
    assert_eq!(o.held_back(&w), ["Change things in team:other"]);
    o.accept(&ana, &w, 2).unwrap();
    assert_eq!((o.held_back(&w), &o.run(&w)["run"]["state"]), (vec![], &json!("succeeded")));
}

#[test]
fn who_made_a_component_counts_for_everything_that_uses_it() {
    let o = Org::new();
    let shared = |title: &str| tickets(&["core"]).replace("by_hand = true", "called = true").replace("From it", title);
    let c = o.save(&o.agent, &shared("One"));
    let newest = format!(
        "name = 'New'\non = [{{ by_hand = true }}]\nmay = {{ write = ['team:core'] }}\n[[steps]]\nid = 'go'\nworkflow = {{ id = '{c}' }}\n"
    );
    let fixed = newest.replace(&format!("id = '{c}'"), &format!("id = '{c}', version = 1"));
    let strong = newest.replace("['team:core']", "['team:core', 'team:other']");
    let (newest, fixed) = (o.save(&o.owner, &newest), o.save(&o.owner, &fixed));
    // Turning it on in person accepts it as it stands, with what it uses.
    assert_eq!(o.page(&newest)["authors"]["agents"], json!([]));
    assert_eq!(o.run(&newest)["run"]["state"], "succeeded");
    // Another version of the component reaches those that follow it, and nobody else.
    assert_eq!(o.change(&o.agent, &c, &shared("Two"))["version"], 2);
    assert_eq!(o.page(&newest)["authors"]["agents"], json!([o.agent]));
    assert_eq!(o.page(&fixed)["authors"]["agents"], json!([]));
    // With a stronger workflow behind it, the agent can no longer change it alone.
    let strong = o.save(&o.owner, &strong);
    let waits = o.change(&o.agent, &c, &shared("Three"));
    assert_eq!(waits["waits"]["beyond"], json!(["Change things in team:other"]), "{waits}");
    assert_eq!(o.page(&strong)["authors"]["agents"], json!([]));
}

/// An agent cannot reach through a workflow that others can call what it may not do itself.
#[test]
fn what_an_agent_made_lends_it_nothing_by_calling_a_stronger_workflow() {
    let o = Org::new();
    let strong = o.save(&o.owner, &tickets(&["other"]).replace("by_hand = true", "called = true"));
    let text = format!(
        "name = 'Way round'\non = [{{ by_hand = true }}]\nmay = {{ write = ['team:core'] }}\n[[steps]]\nid = 'go'\nworkflow = {{ id = '{strong}' }}\n"
    );
    let own = o.save(&o.agent, &text);
    assert_eq!(o.run(&own)["run"]["state"], "failed");
    let same = o.save(&o.owner, &text);
    assert_eq!(o.run(&same)["run"]["state"], "succeeded");
}

#[test]
fn a_workflow_pauses_with_the_agent_that_made_it_and_goes_on_with_it() {
    let o = Org::new();
    let ana = o.person("Ana", &[("core", "manage")]);
    o.ok("access.set_sponsor", json!({ "agent": o.agent, "sponsor": { "member": ana } }));
    let text = "name = 'Slow'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'sleep 100'\n";
    let (w, kept) = (o.save(&o.agent, text), o.save(&o.agent, text));
    assert_eq!(o.page(&w)["workflow"]["owner"], json!(ana));
    // Someone else answers for them, so that only the agent is what they lose.
    o.ok("workflows.take_over", json!({ "workflow": kept }));
    o.change(&o.agent, &kept, &text.replace("100", "200"));
    let run = o.run(&kept);
    assert_eq!(run["run"]["state"], "running");
    o.ok("access.remove_member", json!({ "member": ana }));
    assert_eq!(o.page(&kept)["workflow"]["status"], "paused");
    assert_eq!(o.state(&run), "paused");
    assert!(o.ask(&o.owner, "runs.resume", json!({ "run": run["run"]["id"] })).is_err());
    let no = o.ask(&o.owner, "workflows.turn_on", json!({ "workflow": kept })).unwrap_err();
    assert!(no.contains("Helper, an agent"), "{no}");
    // The agent can work again, and so does what it made.
    o.ok("access.set_sponsor", json!({ "agent": o.agent, "sponsor": { "member": o.owner } }));
    assert_eq!(o.page(&kept)["workflow"]["status"], "on");
    assert_eq!(o.state(&run), "running");
    // An emergency stop covers it too, although none of its steps is an agent's.
    o.ok("agents.stop_all", json!({ "place": "team:core" }));
    assert_eq!(o.state(&run), "paused");
    assert!(o.ask(&o.owner, "workflows.start", json!({ "workflow": kept })).is_err());
}
