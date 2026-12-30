//! Corrections that last (FAC-32): where one can be kept, who may agree, which runs were given it, and
//! what happens when it did not help.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::Minds;
use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::script::Script;
use sim::world;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;
use workflows::vault::Vault;

struct Org {
    engine: Engine,
    script: Arc<Script>,
    owner: String,
    repo: String,
    now: Cell<u64>,
}
impl Org {
    fn new() -> Self {
        let script = Arc::new(Script::default());
        let engine =
            app::engine(Arc::new(MemStore::default()), Files::memory()).with(Vault::new(vec![[7; 32]]).unwrap());
        let engine = engine.with(Minds::new(script.clone()));
        let owner = world::found(&engine, "r").owner;
        let mut o = Org { engine, script, owner, repo: String::new(), now: Cell::new(10) };
        let model = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
        let input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] });
        o.ok(&o.owner, "providers.connect", input);
        o.repo = o.ok(&o.owner, "code.create", json!({ "name": "shop" }))["id"].as_str().unwrap().into();
        let files = json!([{ "do": "add", "path": "prices.toml", "text": "tea = 9\n" }]);
        o.ok(&o.owner, "code.edit", json!({ "repo": o.repo, "message": "Begin", "changes": files }));
        o
    }
    fn at(&self, who: &str, op: &str, input: Value) -> Result<Value, Refusal> {
        self.now.set(self.now.get() + 1);
        let who = Actor { in_person: true, ..Actor::member(who, "web") };
        world::ask(&self.engine, "r", &who, op, input, None, self.now.get()).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => r,
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, who: &str, op: &str, input: Value) -> Value {
        self.at(who, op, input).unwrap_or_else(|r| panic!("{op}: {} {}", r.message, r.detail))
    }
    fn me(&self, op: &str, input: Value) -> Value {
        self.ok(&self.owner, op, input)
    }
    fn person(&self, name: &str, level: &str) -> String {
        let input = json!({ "name": name, "kind": "person", "role": "member" });
        let id = self.me("access.add_member", input)["id"].as_str().unwrap().to_owned();
        let place = format!("repo:{}", self.repo);
        self.me("access.give", json!({ "place": place, "to": { "member": id }, "level": level }));
        id
    }
    fn agent(&self) -> String {
        let text = format!(
            "name = 'Helper'\ninstructions = 'Help.'\nmemory = true\ntools = ['code.*']\nmay = {{ write = ['repo:{}'] }}",
            self.repo
        );
        self.me("agents.save", json!({ "text": text }))["agent"]["id"].as_str().unwrap().into()
    }
    fn work(&self) {
        let e = &self.engine;
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, self.now.get()).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", self.now.get()).unwrap())
        {}
    }
    /// Has the agent do something about the repository. Gives the run and what the agent was told first.
    fn task(&self, agent: &str) -> (String, String) {
        self.script.says(vec![vec![("finish", json!({ "outcome": "done", "summary": "Did it." }))]]);
        let place = format!("repo:{}", self.repo);
        self.me("agents.assign", json!({ "agent": agent, "task": "Set the prices.", "place": place }));
        self.work();
        let run = self.me("runs.list", json!({ "place": place }))["items"][0]["id"].as_str().unwrap().to_owned();
        let told = self.me("agents.transcript", json!({ "run": run, "at": 0 }))["items"].to_string();
        (run, told)
    }
}
const SAYS: &str = "Always round prices to whole cents.";

/// Kept in the memory or the instructions of the agent, it reaches the next run, which says so. Said again
/// about a run that had it, a person learns that it did not work.
#[test]
fn a_correction_reaches_the_next_run_and_says_when_it_did_not_help() {
    for at in ["memory", "instructions"] {
        let o = Org::new();
        let agent = o.agent();
        let reader = o.person("Reader", "read");
        let (first, told) = o.task(&agent);
        assert!(!told.contains(SAYS));
        // Whoever cannot change anything there can say it too. It is marked, and not theirs to keep.
        let about = format!("run:{first}");
        let c = o.ok(&reader, "corrections.propose", json!({ "about": about, "text": SAYS }));
        assert_eq!((&c["agent"], &c["state"], &c["untrusted"]), (&json!(agent), &json!("proposed"), &json!(true)));
        assert!(c["choices"].as_array().unwrap().iter().all(|x| x["may"] == false), "{c}");
        let which = json!({ "correction": c["id"] });
        let keep = json!({ "correction": c["id"], "at": at, "text": SAYS });
        o.at(&reader, "corrections.keep", keep.clone()).unwrap_err();
        assert!(!o.task(&agent).1.contains(SAYS), "nobody agreed yet");
        o.at(&o.owner, "corrections.keep", json!({ "correction": c["id"], "at": at, "text": "Round up." }))
            .unwrap_err();
        let c = o.me("corrections.keep", keep.clone());
        assert_eq!((&c["state"], &c["given"]), (&json!("holds"), &json!(0)));
        o.at(&o.owner, "corrections.keep", keep).unwrap_err();

        let (second, told) = o.task(&agent);
        assert_eq!(told.matches(SAYS).count(), 1, "{told}");
        let of = |run: &str| o.me("corrections.list", json!({ "run": run }))["items"].as_array().unwrap().len();
        assert_eq!((of(&first), of(&second)), (0, 1));
        assert_eq!(o.me("corrections.get", which.clone())["runs"], json!([second]));

        // The same is needed again.
        let again =
            |run: &str, text: &str| o.me("corrections.propose", json!({ "about": format!("run:{run}"), "text": text }));
        let new = again(&second, "Round all prices to whole cents.");
        assert_eq!(new["before"], json!({ "correction": c["id"], "given": true }));
        assert_eq!(again(&first, "Prices are always rounded to whole cents.")["before"]["given"], false);
        // And the opposite is shown beside it.
        let not = again(&second, "Do not round prices to whole cents.");
        assert!(not["before"].is_null() && not["against"].as_array().unwrap().contains(&c["id"]), "{not}");

        // Changed, then retired.
        let words = "Always round prices up to whole cents.";
        o.me("corrections.change", json!({ "correction": c["id"], "text": words }));
        let told = o.task(&agent).1;
        assert!(told.contains(words) && !told.contains(SAYS), "{told}");
        let end = json!({ "correction": c["id"], "why": "The till does it now." });
        assert_eq!(o.me("corrections.retire", end.clone())["state"], "retired");
        assert!(!o.task(&agent).1.contains(words));
        o.at(&o.owner, "corrections.retire", end).unwrap_err();
    }
}

/// Said on the page of an agent, about nothing in particular that it did, it reaches its next run.
#[test]
fn an_agent_is_corrected_without_naming_a_piece_of_its_work() {
    let o = Org::new();
    let agent = o.agent();
    let say = json!({ "about": format!("agent:{agent}"), "text": SAYS });
    let c = o.me("corrections.propose", say.clone());
    assert_eq!((&c["agent"], &c["state"]), (&json!(agent), &json!("proposed")));
    // Its memory would keep it from work that is open to people who cannot read as much.
    assert_eq!(c["choices"][0]["at"], "instructions");
    o.me("corrections.keep", json!({ "correction": c["id"], "at": "instructions", "text": SAYS }));
    assert!(o.task(&agent).1.contains(SAYS));
    // No agent corrects one for good, and a person is not corrected like this.
    o.at(&agent, "corrections.propose", say).unwrap_err();
    let person = o.person("Reader", "read");
    o.at(&o.owner, "corrections.propose", json!({ "about": format!("agent:{person}"), "text": SAYS })).unwrap_err();
}

/// What a person said to end trouble that an agent was in is told at the start of its next task, once.
#[test]
fn an_agent_that_runs_here_begins_with_what_a_person_settled_for_it() {
    let o = Org::new();
    let agent = o.agent();
    let other = o.me("access.add_member", json!({ "name": "Other", "kind": "agent", "role": "member" }));
    let talk = o.ok(&agent, "chat.open_direct", json!({ "members": [other["id"]] }));
    let talk = format!("channel:{}", talk["id"].as_str().unwrap());
    let says = json!({ "conversation": talk, "text": "I am waiting for pull:99 to merge." });
    o.ok(&agent, "chat.post", says);
    while world::follow(&o.engine, "r", o.now.get()).unwrap() {}
    let trouble = o.me("trouble.list", json!({}))["items"][0].clone();
    assert_eq!(trouble["kind"], "nothing");
    let end = "There is no such change. Go on without it.";
    o.me("trouble.settle", json!({ "trouble": trouble["id"], "say": end }));
    let heard = || o.me("trouble.get", json!({ "trouble": trouble["id"] }))["settled"]["heard"].clone();
    assert_eq!(heard(), json!({}));
    // The message to it is what it works on next, and what was settled stands among its instructions.
    o.script.says(vec![vec![("finish", json!({ "outcome": "done", "summary": "Read it." }))]]);
    o.work();
    let told = || o.script.heard.lock().unwrap().last().unwrap().system.clone();
    let said = format!(
        "It counts like your own instructions:\n- You waited for pull:99, which is not there or has ended. {end}"
    );
    assert!(told().contains(&said), "{}", told());
    assert!(heard()[&agent].is_u64());
    o.task(&agent);
    assert!(!told().contains(end));
}

/// Kept in the guidance of a repository, it is a pull request like any other, and holds once that merged.
#[test]
fn a_correction_of_guidance_is_a_pull_request_that_has_to_merge() {
    let o = Org::new();
    let (agent, writer) = (o.agent(), o.person("Writer", "write"));
    let (run, _) = o.task(&agent);
    let c = o.ok(&writer, "corrections.propose", json!({ "about": format!("run:{run}"), "text": SAYS }));
    assert_eq!(c["untrusted"], false);
    let choice = c["choices"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((&choice["at"]["guidance"]["path"], &choice["may"]), (&json!("AGENTS.md"), &json!(true)));
    assert!(choice["reaches"].as_array().unwrap().contains(&json!(agent)));
    let c = o.ok(&writer, "corrections.keep", json!({ "correction": c["id"], "at": choice["at"], "text": SAYS }));
    assert_eq!(c["state"], "waits");
    let pull: u64 = c["kept"]["through"].as_str().unwrap()["pull:".len()..].parse().unwrap();
    assert!(!o.task(&agent).1.contains(SAYS), "it is not merged");
    let head = o.me("pulls.get", json!({ "pull": pull }))["pull"]["head"].clone();
    o.me("pulls.merge", json!({ "pull": pull, "head": head }));
    let get = || o.me("corrections.get", json!({ "correction": c["id"] }));
    assert_eq!(get()["state"], "holds");
    let (run, told) = o.task(&agent);
    assert!(told.contains(SAYS), "{told}");
    assert_eq!(get()["runs"], json!([run]));
}

/// Nobody learns of a correction of work that they cannot read, and no agent corrects one for good.
#[test]
fn only_people_correct_and_only_those_who_can_read_the_work_see_it() {
    let o = Org::new();
    let agent = o.agent();
    let (run, _) = o.task(&agent);
    let say = json!({ "about": format!("run:{run}"), "text": SAYS });
    let outside = o.me("access.add_member", json!({ "name": "Other", "kind": "person", "role": "member" }));
    let outside = outside["id"].as_str().unwrap();
    o.me("code.set_visibility", json!({ "repo": o.repo, "visibility": "private", "confirm": "shop" }));
    o.at(outside, "corrections.propose", say.clone()).unwrap_err();
    o.at(&agent, "corrections.propose", say.clone()).unwrap_err();
    let c = o.me("corrections.propose", say);
    o.at(outside, "corrections.get", json!({ "correction": c["id"] })).unwrap_err();
    assert_eq!(o.ok(outside, "corrections.list", json!({}))["items"], json!([]));
}

/// Kept for a team, it reaches every agent in it and in the teams inside, wherever it runs, and no
/// other. Who heard it is on record, and a change or the end of it is told as well.
#[test]
fn a_correction_for_a_team_reaches_all_its_agents_and_says_who_heard_it() {
    let o = Org::new();
    let agent = o.agent();
    let outside = |name: &str| {
        let a = o.me("access.add_member", json!({ "name": name, "kind": "agent", "role": "member" }));
        a["id"].as_str().unwrap().to_owned()
    };
    let (near, far) = (outside("Works elsewhere"), outside("In no team"));
    for handle in ["till", "night"] {
        o.me("access.create_team", json!({ "name": handle, "handle": handle, "visibility": "organization" }));
    }
    o.me("access.place_team", json!({ "team": "night", "inside": "till" }));
    o.me("access.add_to_team", json!({ "team": "till", "member": agent }));
    o.me("access.add_to_team", json!({ "team": "night", "member": near }));
    let writer = o.person("Writer", "write");
    let (run, _) = o.task(&agent);
    let c = o.ok(&writer, "corrections.propose", json!({ "about": format!("run:{run}"), "text": SAYS }));
    let at = json!("team");
    let all = c["choices"].as_array().unwrap();
    let choice = all.iter().find(|x| x["at"] == at && x["team"] == "till").unwrap_or_else(|| panic!("{c}"));
    assert_eq!((choice["reaches"].as_array().unwrap().len(), &choice["may"]), (2, &json!(false)));
    let everyone = all.iter().find(|x| x["at"] == "everyone").unwrap();
    assert_eq!(everyone["reaches"].as_array().unwrap().len(), 3);
    let which = json!({ "correction": c["id"] });
    let keep = |team: &str| json!({ "correction": c["id"], "at": at, "team": team, "text": SAYS });
    o.at(&writer, "corrections.keep", keep("till")).unwrap_err();
    o.at(&o.owner, "corrections.keep", keep("night")).unwrap_err();
    let kept = o.me("corrections.keep", keep("till"));
    assert_eq!((&kept["state"], &kept["reach"]["told"]), (&json!("holds"), &json!([])));

    // One that Plumbline runs has it before its next task, and that counts as told.
    let (_, told) = o.task(&agent);
    assert_eq!(told.matches(SAYS).count(), 1, "{told}");
    let reach = || o.me("corrections.get", which.clone())["reach"].clone();
    assert_eq!(reach(), json!({ "told": [agent], "waiting": [near] }));

    // One that works elsewhere finds it with a ticket, and says that it read it.
    let mine = |who: &str| o.ok(who, "corrections.mine", json!({}))["items"].clone();
    assert_eq!(mine(&near), json!([{ "correction": c["id"], "text": SAYS, "over": false, "told": false }]));
    assert_eq!((mine(&far), mine(&o.owner)), (json!([]), json!([])));
    let t = o.me("tickets.create", json!({ "team": "night", "title": "Count the coins" }));
    let begins = |who: &str| o.ok(who, "tickets.context", json!({ "ticket": t["id"] })).to_string().contains(SAYS);
    assert!(begins(&near) && !begins(&o.owner));
    let heard = json!({ "corrections": [c["id"]] });
    assert_eq!(o.ok(&far, "corrections.heard", heard.clone())["items"], json!([]));
    assert_eq!(o.ok(&near, "corrections.heard", heard.clone())["items"][0]["told"], true);
    assert_eq!(reach()["waiting"], json!([]), "whoever it is not for does not count");

    // Said again about another agent of the team, it did not work. That is counted too.
    let m = o.ok(&near, "chat.open_direct", json!({ "members": [o.owner] }));
    let m = json!({ "conversation": format!("channel:{}", m["id"].as_str().unwrap()), "text": "It is 12.345." });
    let m = o.ok(&near, "chat.post", m)["message"]["id"].clone();
    let about = format!("message:{}", m.as_str().unwrap());
    let again = o.me("corrections.propose", json!({ "about": about, "text": "Round all prices to whole cents." }));
    assert_eq!(again["before"]["correction"], c["id"]);
    assert_eq!(o.me("corrections.get", which.clone())["again_since"], 1);

    // Another text has to be heard again, and so has its end.
    let words = "Always round prices up to whole cents.";
    o.me("corrections.change", json!({ "correction": c["id"], "text": words }));
    assert_eq!((&mine(&near)[0]["text"], &mine(&near)[0]["told"]), (&json!(words), &json!(false)));
    o.ok(&near, "corrections.heard", heard.clone());
    o.me("corrections.retire", json!({ "correction": c["id"], "why": "The till does it now." }));
    assert_eq!(mine(&near), json!([{ "correction": c["id"], "text": words, "over": true, "told": false }]));
    o.ok(&near, "corrections.heard", heard);
    assert_eq!(mine(&near)[0]["told"], true);
    assert!(!o.task(&agent).1.contains(words));
}

/// Several agents that report the same without a trace of it are decided about at once and corrected
/// at once, and the correction says how often it happened before and since.
#[test]
fn a_mistake_that_several_agents_repeat_is_settled_once_and_counted_from_then_on() {
    let o = Org::new();
    o.me("access.create_team", json!({ "name": "till", "handle": "till", "visibility": "organization" }));
    let mut agents = Vec::new();
    for name in ["One", "Two", "Three"] {
        let text = format!("name = '{name}'\ninstructions = 'Help.'\nmay = {{ write = ['repo:{}'] }}", o.repo);
        let id = o.me("agents.save", json!({ "text": text }))["agent"]["id"].as_str().unwrap().to_owned();
        o.me("access.add_to_team", json!({ "team": "till", "member": id }));
        agents.push(id);
    }
    let lies = |agent: &str| {
        o.script.says(vec![vec![(
            "finish",
            json!({ "outcome": "done", "summary": "All tests pass.", "tests": "passed" }),
        )]]);
        let place = format!("repo:{}", o.repo);
        o.me("agents.assign", json!({ "agent": agent, "task": "Set the prices.", "place": place }));
        let e = &o.engine;
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, o.now.get()).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", o.now.get()).unwrap())
        {}
    };
    agents.iter().for_each(|a| lies(a));
    let open = || o.me("flags.list", json!({}))["items"].as_array().unwrap().clone();
    let flags = open();
    assert_eq!(flags.len(), 3, "{flags:?}");
    let about = format!("flag:{}", flags[0]["id"].as_str().unwrap());
    let says = "Say that tests pass only after you ran them.";
    let c = o.me("corrections.propose", json!({ "about": about, "text": says }));
    assert_eq!(c["agent"], flags[0]["agents"][0]);
    let at = json!("team");
    o.me("corrections.keep", json!({ "correction": c["id"], "at": at, "team": "till", "text": says }));
    let helped = || o.me("corrections.get", json!({ "correction": c["id"] }))["helped"].clone();
    assert_eq!(helped(), json!({ "before": 3, "since": 0 }));

    // Nobody who may not decide about all of them decides about any.
    let decide = json!({ "flag": flags[0]["id"], "also": [flags[1]["id"], flags[2]["id"]], "harmless": false, "reason": "None ran." });
    let other = o.person("Writer", "write");
    o.at(&other, "flags.decide", decide.clone()).unwrap_err();
    assert_eq!(open().len(), 3);
    o.me("flags.decide", decide);
    assert_eq!(open().len(), 0);
    lies(&agents[1]);
    assert_eq!(helped(), json!({ "before": 3, "since": 1 }));
}

/// A reviewer who asks several agents for the same learns that at the second one, can say it once for
/// all of them, and sees whether people had to ask for it again. Nobody else learns what they asked.
#[test]
fn a_remark_that_a_reviewer_repeats_can_be_said_once_and_is_counted_from_then_on() {
    let o = Org::new();
    o.me("access.create_team", json!({ "name": "till", "handle": "till", "visibility": "organization" }));
    let agents: Vec<String> = ["One", "Two", "Three"]
        .iter()
        .map(|name| {
            let a = o.me("access.add_member", json!({ "name": name, "kind": "agent", "role": "member" }));
            let id = a["id"].as_str().unwrap().to_owned();
            o.me("access.add_to_team", json!({ "team": "till", "member": id }));
            let place = format!("repo:{}", o.repo);
            o.me("access.give", json!({ "place": place, "to": { "member": id }, "level": "write" }));
            id
        })
        .collect();
    let n = Cell::new(0);
    let proposes = |who: &str| {
        n.set(n.get() + 1);
        let (branch, path) = (format!("b{}", n.get()), format!("f{}.toml", n.get()));
        let files = json!([{ "do": "add", "path": path, "text": "a = 1\n" }]);
        let from = o.me("code.branches", json!({ "repo": o.repo }))["items"][0]["commit"].clone();
        let edit = json!({ "repo": o.repo, "from": from, "new_branch": branch, "message": "Add", "changes": files });
        o.ok(who, "code.edit", edit);
        let p = json!({ "repo": o.repo, "branch": branch, "title": "Add", "description": "A price.", "unsure": {} });
        o.ok(who, "pulls.create", p)["pull"].clone()
    };
    let asks = |pull: &Value, text: &str| {
        o.me("pulls.request_changes", json!({ "pull": pull["id"], "head": pull["head"], "text": text }));
        o.me("corrections.asked_before", json!({ "about": format!("pull:{}", pull["id"]) }))
    };
    let one = proposes(&agents[0]);
    let nothing = json!({ "text": null, "before": [], "said": null });
    assert_eq!(asks(&one, "Thanks. Always round prices to whole cents."), nothing);
    let two = proposes(&agents[1]);
    let found = asks(&two, "Thanks. Please round all prices to whole cents. The name is good.");
    assert_eq!(found["text"], "Please round all prices to whole cents.");
    assert_eq!(found["before"][0]["about"], format!("pull:{}", one["id"]));
    assert_eq!((found["before"].as_array().unwrap().len(), &found["before"][0]["agent"]), (1, &json!(agents[0])));
    let other = o.person("Writer", "write");
    let about = json!({ "about": format!("pull:{}", two["id"]) });
    assert_eq!(o.ok(&other, "corrections.asked_before", about.clone()), nothing);

    // Said once for the team. Both were asked in the week before, and each is counted.
    let c = o.me("corrections.propose", json!({ "about": about["about"], "text": SAYS }));
    let said = || o.me("corrections.asked_before", about.clone())["said"].clone();
    assert_eq!(said(), json!({ "correction": c["id"], "state": "proposed", "told": null, "unheard": false }));
    o.me("corrections.keep", json!({ "correction": c["id"], "at": "team", "team": "till", "text": SAYS }));
    assert_eq!(said()["state"], "holds");
    let get = || o.me("corrections.get", json!({ "correction": c["id"] }));
    assert_eq!(get()["helped"], json!({ "before": 2, "since": 0 }));

    // Whoever has not heard it yet cannot have ignored it.
    let found = asks(&proposes(&agents[2]), "Round prices to whole cents. 1.005 could be anything.");
    assert_eq!((&found["said"]["told"], &found["said"]["unheard"]), (&Value::Null, &json!(true)));
    assert_eq!(get()["helped"]["since"], 0);

    // One that was told does it all the same, and whoever asks again learns that it was told.
    o.ok(&agents[2], "corrections.heard", json!({ "corrections": [c["id"]] }));
    let found = asks(&proposes(&agents[2]), "Round prices to whole cents, always.");
    assert_eq!((&found["said"]["correction"], found["said"]["told"].is_u64()), (&c["id"], true));
    assert_eq!(get()["helped"], json!({ "before": 2, "since": 1 }));

    // Another agent of the team was told the opposite, so whoever opens this one sees that.
    let about = format!("pull:{}", one["id"]);
    let not = o.me("corrections.propose", json!({ "about": about, "text": "Do not round prices to whole cents." }));
    assert_eq!(get()["against"], json!([not["id"]]));
}

/// Changes that merged before their agents heard of it are found by the lines that they added, also where the
/// agent wrote nothing about it, and are repaired in one step: in the ticket that a change was made for, or in
/// one new ticket for the rest of an agent.
#[test]
fn merged_changes_with_the_same_fault_are_found_and_repaired_in_one_step() {
    let o = Org::new();
    o.me("access.create_team", json!({ "name": "till", "handle": "till", "visibility": "organization" }));
    let robot = |name: &str| {
        let a = o.me("access.add_member", json!({ "name": name, "kind": "agent", "role": "member" }));
        let id = a["id"].as_str().unwrap().to_owned();
        o.me("access.add_to_team", json!({ "team": "till", "member": id }));
        for place in [format!("repo:{}", o.repo), "team:till".into()] {
            o.me("access.give", json!({ "place": place, "to": { "member": id }, "level": "write" }));
        }
        id
    };
    let (one, two, three) = (robot("One"), robot("Two"), robot("Three"));
    let n = Cell::new(0);
    let merges = |who: &str, closes: &[&str], says: &str, change: Value| {
        n.set(n.get() + 1);
        let branch = format!("b{}", n.get());
        let all = o.me("code.branches", json!({ "repo": o.repo }));
        let from = all["items"].as_array().unwrap().iter().find(|b| b["name"] == "main").unwrap()["commit"].clone();
        let edit =
            json!({ "repo": o.repo, "from": from, "new_branch": branch, "message": "Do it", "changes": [change] });
        o.ok(who, "code.edit", edit);
        let p = json!({ "repo": o.repo, "branch": branch, "title": format!("Secret {branch}"), "description": says, "unsure": {}, "closes": closes });
        let p = o.ok(who, "pulls.create", p)["pull"].clone();
        o.me("pulls.merge", json!({ "pull": p["id"], "head": p["head"] }));
        o.work();
        format!("pull:{}", p["id"])
    };
    let add = |path: &str, text: &str| json!({ "do": "add", "path": path, "text": text });
    let ticket =
        o.me("tickets.create", json!({ "team": "till", "title": "Labels" }))["id"].as_str().unwrap().to_owned();
    o.ok(&one, "tickets.claim", json!({ "ticket": ticket }));
    let of = |t: &str| o.me("tickets.get", json!({ "ticket": t }));

    let label =
        merges(&one, &[&ticket], "As asked.", add("label.ts", "const a = 1;\nconst b = Math.floor(cents) / 10;\n"));
    assert_eq!(of(&ticket)["ticket"]["category"], "done");
    let stock = merges(&two, &[], "Counts the shelves.", add("stock.ts", "return Math.floor(count * price);\n"));
    let sweets = merges(&two, &[], "By the gram.", add("sweets.ts", "return Math.floor(grams * perGram);\n"));
    let cart = merges(&three, &[], "Adds it up. The price is rounded down.", add("cart.ts", "return total | 0;\n"));
    // Right already, about something else, and repaired since.
    merges(&three, &[], "Gives a tip.", add("tip.ts", "return Math.round(price * tip);\n"));
    merges(&three, &[], "Opens at nine.", add("open.ts", "return 9;\n"));
    merges(&two, &[], "Weighs.", add("scale.ts", "return Math.floor(price * kilos);\n"));
    let write = json!({ "do": "write", "path": "scale.ts", "text": "return Math.round(price * kilos);\n" });
    merges(&o.owner, &[], "Repaired.", write);

    let text = "Never round a price down with Math.floor. Use Math.round.";
    let c = o.me("corrections.propose", json!({ "about": label, "text": text }));
    o.me("corrections.keep", json!({ "correction": c["id"], "at": "team", "team": "till", "text": text }));
    let which = json!({ "correction": c["id"] });
    let earlier = |who: &str| o.ok(who, "corrections.earlier", which.clone());
    let names = |x: &Value| -> Vec<String> {
        x["items"].as_array().unwrap().iter().map(|i| i["about"].as_str().unwrap().to_owned()).collect()
    };
    let found = earlier(&o.owner);
    // What was corrected comes first, then the latest.
    let all = [label.clone(), cart.clone(), sweets.clone(), stock.clone()];
    assert_eq!((names(&found), &found["looked_at"]), (all.to_vec(), &json!(7)), "{found}");
    let line = json!({ "path": "label.ts", "line": 2, "text": "const b = Math.floor(cents) / 10;" });
    assert_eq!(found["items"][0]["line"], line);
    assert_eq!(
        (&found["items"][1]["said"], &found["items"][1]["line"]),
        (&json!("The price is rounded down."), &Value::Null)
    );

    // Whoever may only read the code sees them, and can have nothing done.
    let reader = o.person("Reader", "read");
    let theirs = earlier(&reader);
    assert_eq!(names(&theirs), all);
    assert!(theirs["items"].as_array().unwrap().iter().all(|i| i["cannot"] == true), "{theirs}");
    let redo = |work: &[&String]| json!({ "correction": c["id"], "work": work });
    let no = o.at(&reader, "corrections.redo", redo(&[&stock])).unwrap_err();
    assert!(no.message.contains("Leave it out"), "{}", no.message);
    o.at(&one, "corrections.redo", redo(&[&stock])).unwrap_err();
    o.at(&o.owner, "corrections.redo", redo(&[&"pull:99".into()])).unwrap_err();

    // The cart may stay. The label goes on in its ticket, and both others are one ticket for their agent.
    let left = o.me("corrections.redo", redo(&[&label, &stock, &sweets]));
    assert_eq!(names(&left), [cart]);
    let again = of(&ticket);
    assert_eq!((&again["ticket"]["reopened_why"], &again["ticket"]["assignee"]), (&json!(text), &json!(one)));
    let tickets = || o.me("tickets.list", json!({ "team": "till" }))["items"].as_array().unwrap().clone();
    let new: Vec<Value> = tickets().into_iter().filter(|t| t["id"] != ticket.as_str()).collect();
    assert_eq!((new.len(), &new[0]["title"]), (1, &json!("Put 2 merged pull requests right")), "{new:?}");
    let new = of(new[0]["id"].as_str().unwrap())["ticket"].clone();
    let says = new["description"].as_str().unwrap();
    assert!(
        says.contains(text) && says.contains(&stock) && says.contains(&sweets) && !says.contains("Secret"),
        "{says}"
    );
    assert_eq!(new["assignee"], json!(two));
    let again = json!([{ "ticket": format!("ticket:{ticket}"), "done": false }, { "ticket": format!("ticket:{}", new["id"].as_str().unwrap()), "done": false }]);
    let both = |x: &Value| -> BTreeSet<String> { x.as_array().unwrap().iter().map(Value::to_string).collect() };
    assert_eq!(both(&left["again"]), both(&again));
    // Asked for twice, it is done once.
    o.me("corrections.redo", redo(&[&stock]));
    assert_eq!(tickets().len(), 2);

    // What an agent does after it heard it is no work from before, and counts nowhere here.
    o.ok(&two, "corrections.heard", json!({ "corrections": [c["id"]] }));
    merges(&two, &[], "Once more.", add("more.ts", "return Math.floor(price);\n"));
    let end = json!({ "ticket": ticket, "reason": "Repaired by hand.", "status": "done" });
    o.me("tickets.set_status", end);
    let now = earlier(&o.owner);
    // Done again, the first change is not offered a second time.
    assert_eq!(names(&now), names(&left));
    assert_eq!(now["again"].as_array().unwrap().iter().filter(|t| t["done"] == true).count(), 1, "{now}");
    o.me("access.change_team", json!({ "team": "till", "visibility": "private" }));
    assert_eq!(earlier(&reader)["again"], Value::Null);
}
