//! What an agent, or a person with less access, does to a workflow never lets it do more for them than
//! they could themselves, and ends when a person accepts the workflow on purpose (CODE-18, ACC-12).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::*;
use objects::Oid;
use serde_json::{Value, json};
use sim::world;
use std::sync::Arc;

struct Org {
    engine: Engine,
    files: Files,
    owner: String,
    /// It manages the team `core`, and uses workflows and tickets.
    agent: String,
}
const AGENT: &str =
    "name = 'Helper'\ninstructions = 'Help.'\ntools = ['workflows.*', 'tickets.*']\nmay = { manage = ['team:core'] }";

impl Org {
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone());
        let owner = world::found(&engine, "r").owner;
        let mut o = Org { engine, files, owner, agent: String::new() };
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

/// What an agent wrote hears only where that agent could read, and says so, until a person accepts it.
#[test]
fn a_workflow_that_an_agent_wrote_hears_no_more_than_the_agent() {
    let o = Org::new();
    o.ok("access.place_team", json!({ "team": "other", "inside": "core" }));
    let text = "name = 'W'\non = [{ event = 'ticket.created', everywhere = true }]\n[[steps]]\nid = 'a'\nact = { op = 'tickets.get', input = { ticket = '{{ event.data.ticket }}' } }\n";
    let w = o.save(&o.agent, text);
    let last = || {
        o.ok("tickets.create", json!({ "team": "other", "title": "T" }));
        o.settle();
        o.ok("workflows.history", json!({ "workflow": w }))["items"][0]["outcome"].clone()
    };
    assert_eq!(last()["not"]["reason"], "access");
    o.accept(&o.owner, &w, 1).unwrap();
    let run = last()["started"]["run"].clone();
    assert_eq!(o.ok("runs.get", json!({ "run": run }))["run"]["state"], "succeeded");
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

/// ACC-5: whoever manages the places of someone who left takes over all their workflows at once, and
/// hears which ones they may not have.
#[test]
fn all_workflows_of_someone_who_left_are_taken_over_at_once() {
    let o = Org::new();
    let ana = o.person("Ana", &[("core", "manage"), ("other", "manage")]);
    let bo = o.person("Bo", &[("core", "manage")]);
    let text = "name = 'Slow'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'sleep 100'\n";
    let (one, two) = (o.save(&ana, text), o.save(&ana, &text.replace("Slow", "Slower")));
    let input = json!({ "place": "team:other", "text": text.replace("Slow", "Elsewhere") });
    let elsewhere = o.ask(&ana, "workflows.save", input).unwrap()["id"].as_str().unwrap().to_owned();
    let run = o.run(&one);
    o.ok("access.remove_member", json!({ "member": ana }));
    assert_eq!(o.state(&run), "paused");
    let theirs = |who: &str| o.ok("workflows.list", json!({ "owner": who }))["items"].as_array().unwrap().len();
    assert_eq!((theirs(&ana), theirs(&bo)), (3, 0));

    let eve = o.person("Eve", &[("core", "write")]);
    assert!(o.ask(&eve, "workflows.take_over_all", json!({ "owner": ana })).is_err(), "she manages nothing");
    let done = o.ask(&bo, "workflows.take_over_all", json!({ "owner": ana })).unwrap();
    let names = |of: &str, key: &str| -> Vec<String> {
        done[of].as_array().unwrap().iter().map(|w| w[key].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(names("taken", "id").len(), 2, "{done}");
    assert_eq!(names("left", "workflow"), [elsewhere], "he does not manage that team");
    assert!(names("taken", "id").contains(&two));
    assert_eq!(o.state(&run), "running");
    assert_eq!((theirs(&ana), theirs(&bo)), (1, 2));
}

/// LIFE-4 and CODE-18: whatever pauses a run or a workflow is kept, also when it is paused already, and
/// it goes on only when all of it is gone.
#[test]
fn what_is_paused_for_several_causes_goes_on_when_the_last_is_gone() {
    let o = Org::new();
    let ana = o.person("Ana", &[("core", "manage")]);
    let sponsor = |who: &str| {
        o.ok("access.set_sponsor", json!({ "agent": o.agent, "sponsor": { "member": who } }));
    };
    sponsor(&ana);
    let text = "name = 'Slow'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'sleep 100'\n";
    let w = o.save(&o.agent, text);
    o.ok("workflows.take_over", json!({ "workflow": w }));
    o.change(&o.agent, &w, &text.replace("100", "200"));
    let run = o.run(&w);
    let which = json!({ "run": run["run"]["id"] });
    let causes = || {
        let p = o.ok("runs.get", which.clone())["run"]["pause"].clone();
        let also = p["also"].as_array().cloned().unwrap_or_default();
        [p].into_iter().chain(also).map(|c| c["cause"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    let workflow = || o.page(&w)["workflow"].clone();

    o.ok("runs.pause", which.clone());
    assert!(o.ask(&o.owner, "runs.pause", which.clone()).unwrap_err().contains("already paused by hand"));
    o.ok("workflows.pause", json!({ "workflow": w }));
    // What a person paused, no agent continues.
    let no = o.ask(&o.agent, "runs.resume", which.clone()).unwrap_err();
    assert!(no.contains("only a person can continue it"), "{no}");
    let no = o.ask(&o.agent, "workflows.turn_on", json!({ "workflow": w })).unwrap_err();
    assert!(no.contains("only a person can turn it on"), "{no}");
    o.ok("access.remove_member", json!({ "member": ana }));
    o.ok("agents.stop_all", json!({ "place": "team:core" }));
    assert_eq!(causes(), ["person", "author", "emergency"]);
    assert_eq!((&workflow()["held"], &workflow()["paused_by"]["member"]), (&json!(true), &json!(o.owner)));

    // Each is gone by itself, and none takes another with it.
    sponsor(&o.owner);
    assert_eq!((causes(), &workflow()["status"]), (vec!["person".into(), "emergency".into()], &json!("paused")));
    assert_eq!(o.ok("runs.resume", which.clone())["state"], "paused");
    assert_eq!(causes(), ["emergency"]);
    let no = o.ask(&o.owner, "runs.resume", which.clone()).unwrap_err();
    assert!(no.contains("Lift the emergency stop first"), "{no}");
    o.ok("agents.lift_stop", json!({ "place": "team:core", "resume": true }));
    assert_eq!(o.state(&run), "running");
    o.ok("workflows.turn_on", json!({ "workflow": w }));
    assert_eq!((&workflow()["status"], workflow().get("paused_by")), (&json!("on"), None));

    // Someone who no longer pauses it by hand leaves it to the agent, and accepting it ends that.
    let bo = o.person("Bo", &[]);
    sponsor(&bo);
    o.ok("access.remove_member", json!({ "member": bo }));
    assert_eq!(causes(), ["author"]);
    o.ok("workflows.pause", json!({ "workflow": w }));
    o.ok("workflows.turn_on", json!({ "workflow": w }));
    assert_eq!((&workflow()["status"], workflow().get("paused_by")), (&json!("paused"), None));
    o.accept(&o.owner, &w, workflow()["version"].as_u64().unwrap()).unwrap();
    assert_eq!((&workflow()["status"], o.state(&run)), (&json!("on"), json!("running")));
}

/// ACC-5 and G16: runs go on by themselves when someone answers for them again, or pays for them.
#[test]
fn runs_go_on_when_they_have_an_owner_or_a_budget_again() {
    let o = Org::new();
    let ana = o.person("Ana", &[("core", "manage")]);
    let text = "name = 'Slow'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'sleep 100'\n";
    let run = o.run(&o.save(&ana, text));
    o.ok("access.remove_member", json!({ "member": ana }));
    assert_eq!(o.state(&run), "paused");
    o.ok("workflows.take_over", json!({ "workflow": run["run"]["workflow"] }));
    assert_eq!(o.state(&run), "running");
    o.ok("runs.cancel", json!({ "run": run["run"]["id"] }));

    let budget = |dollars: f64| {
        o.ok("budgets.set", json!({ "budget": "team:core", "dollars": dollars }));
    };
    budget(0.0);
    let run = o.run(&o.save(&o.owner, text));
    assert_eq!(run["run"]["pause"]["cause"], "budget", "{run}");
    budget(100.0);
    assert_eq!(o.state(&run), "running");
}

/// A repository whose workflow makes tickets in the teams that its text names.
struct Site {
    o: Org,
    repo: String,
}
impl Site {
    /// With what the owner pushed.
    fn new(teams: &[&str]) -> (Self, Oid) {
        let o = Org::new();
        let repo = id(&o.ok("code.create", json!({ "name": "site" })));
        let s = Site { o, repo };
        let first = s.push(&s.o.owner, "main", None, &tickets(teams));
        if let Some(waits) = s.waits() {
            s.o.accept(&s.o.owner, &s.workflow(), waits["version"].as_u64().unwrap()).unwrap();
        }
        assert_eq!(s.waits(), None);
        (s, first)
    }
    fn push(&self, who: &str, branch: &str, onto: Option<Oid>, text: &str) -> Oid {
        let files = [(".forge/workflows/tickets.toml", text)];
        let (from, parents) = (if branch == "main" { onto } else { None }, Vec::from_iter(onto));
        let p = world::Pushing { repo: &self.repo, branch, from, parents: &parents, files: &files };
        world::push(&self.o.engine, &self.o.files, "r", &Actor::member(who, "git"), &p, 10).unwrap()
    }
    fn kept(&self) -> Value {
        self.o.ok("workflows.in_code", json!({ "repo": self.repo }))["files"][0].clone()
    }
    fn workflow(&self) -> String {
        self.kept()["workflow"].as_str().unwrap().to_owned()
    }
    fn waits(&self) -> Option<Value> {
        Some(self.kept()["waits"].clone()).filter(|w| !w.is_null())
    }
    fn write(&self, who: &str) {
        let to = json!({ "member": who });
        self.o.ok("access.give", json!({ "place": format!("repo:{}", self.repo), "to": to, "level": "write" }));
    }
    /// Has someone change the text on a branch and open a pull request for it.
    fn propose(&self, who: &str, onto: Oid, text: &str) -> (Value, Oid) {
        let head = self.push(who, "try", Some(onto), text);
        let input = json!({ "repo": self.repo, "branch": "try", "title": "Say it differently", "description": "Shorter.", "unsure": {} });
        (self.o.by(who, "pulls.create", input)["pull"]["id"].clone(), head)
    }
}

/// The same holds for a workflow in a repository, by who pushed what is in it.
#[test]
fn a_change_in_the_code_waits_if_its_author_may_do_less_than_the_workflow() {
    let (s, first) = Site::new(&["core", "other"]);
    let (o, w) = (&s.o, s.workflow());
    let ana = o.person("Ana", &[("core", "write")]);
    s.write(&ana);
    let text = tickets(&["core", "other"]).replace("From it", "By Ana");
    // It widens nothing, and would still make tickets for Ana where she cannot.
    s.push(&ana, "main", Some(first), &text);
    let waits = s.waits().unwrap();
    assert_eq!((&waits["widens"], &waits["beyond"]), (&json!([]), &json!(["Change things in team:other"])), "{waits}");
    assert_eq!(o.page(&w)["workflow"]["version"], 1);
    o.accept(&o.owner, &w, waits["version"].as_u64().unwrap()).unwrap();
    assert_eq!((s.waits(), &o.page(&w)["workflow"]["version"]), (None, &waits["version"]));
    // One that can do no more than she can goes through, and stays within her from then on.
    let (s, first) = Site::new(&["core"]);
    let (o, w) = (&s.o, s.workflow());
    let ana = o.person("Ana", &[("core", "write")]);
    s.write(&ana);
    let second = s.push(&ana, "main", Some(first), &tickets(&["core"]).replace("From it", "By Ana"));
    assert_eq!(s.waits(), None);
    s.push(&o.owner, "main", Some(second), &tickets(&["core", "other"]));
    let waits = s.waits().unwrap();
    assert_eq!(waits["widens"], json!(["It could change things in team:other."]));
    o.accept(&o.owner, &w, waits["version"].as_u64().unwrap()).unwrap();
    assert_eq!(o.held_back(&w), Vec::<String>::new());
}

/// Whoever wrote it on a branch counts, and not only whoever merges it. Approving the pull request does not
/// lend the workflow what the approver may do, because nothing there says that it would.
#[test]
fn an_agent_counts_for_what_it_wrote_on_a_branch_until_a_person_accepts_it() {
    let (s, first) = Site::new(&["core", "other"]);
    let (o, w) = (&s.o, s.workflow());
    s.write(&o.agent);
    let text = tickets(&["core", "other"]).replace("From it", "By an agent");
    let (pull, head) = s.propose(&o.agent, first, &text);
    o.ok("pulls.approve", json!({ "pull": pull, "head": head }));
    o.ok("pulls.merge", json!({ "pull": pull, "head": head }));
    let waits = s.waits().unwrap();
    assert_eq!(waits["beyond"], json!(["Change things in team:other"]));
    assert_eq!(o.page(&w)["workflow"]["version"], 1);
    o.accept(&o.owner, &w, waits["version"].as_u64().unwrap()).unwrap();
    let page = o.page(&w);
    assert_eq!((s.waits(), &page["authors"]["agents"]), (None, &json!([])));
    assert!(page["version"]["text"].as_str().unwrap().contains("By an agent"));
    // One that does nothing that the agent may not goes through, and pauses with it.
    let (s, first) = Site::new(&["core"]);
    let o = &s.o;
    s.write(&o.agent);
    let (pull, head) = s.propose(&o.agent, first, &tickets(&["core"]).replace("From it", "By an agent"));
    o.ok("pulls.merge", json!({ "pull": pull, "head": head }));
    let page = o.page(&s.workflow());
    assert_eq!((s.waits(), &page["authors"]["agents"]), (None, &json!([o.agent])));
}
