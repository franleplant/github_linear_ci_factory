//! What administrators, guests and programs can see and do with members, tokens, invitations and
//! the audit log.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ::access::invitations::{Joining, accept};
use files::store::Files;
use kernel::access::Place;
use kernel::log::sha256_hex;
use kernel::op::RefusalCode;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::sync::Arc;

const DAY: u64 = 86_400_000;

struct Org {
    engine: Engine,
    owner: String,
}
impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let owner = world::found(&engine, "r").owner;
        Org { engine, owner }
    }
    fn at(&self, now: u64, who: &Actor, op: &str, input: Value) -> Result<Reply, Refusal> {
        world::ask(&self.engine, "r", who, op, input, None, now).map_err(|f| match f {
            Fault::Refused(r) => r,
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, who: &str, op: &str, input: Value) -> Value {
        self.at(10, &Actor::member(who, "web"), op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message)).output
    }
    fn no(&self, who: &str, op: &str, input: Value) -> String {
        self.at(10, &Actor::member(who, "web"), op, input).expect_err(op).message
    }
    fn add(&self, name: &str, kind: &str, role: &str) -> String {
        let input = json!({ "name": name, "kind": kind, "role": role });
        self.ok(&self.owner, "access.add_member", input)["id"].as_str().unwrap().into()
    }
    fn join(&self, now: u64, j: Joining) -> Result<Member, Refusal> {
        match self.engine.system("r", "join", now, move |tx| Ok(serde_json::to_value(accept(tx, &j)?)?)) {
            Ok(r) => Ok(serde_json::from_value(r.output).unwrap()),
            Err(Fault::Refused(r)) => Err(r),
            Err(e) => panic!("{e:?}"),
        }
    }
}
fn who(account: &str, emails: &[&str], hash: Option<String>, invitation: Option<&str>) -> Joining {
    Joining {
        account: account.into(),
        name: format!("Person {account}"),
        emails: emails.iter().map(|e| (*e).into()).collect(),
        hash,
        invitation: invitation.map(Into::into),
    }
}

#[test]
fn an_invitation_opens_only_for_whom_it_is_meant() {
    let o = Org::new();
    let invite = |input| o.ok(&o.owner, "access.invite", input);
    let id = |v: &Value| v["id"].as_str().unwrap().to_owned();

    // By email: only for someone who has shown that the address is theirs, and only once.
    let v = id(&invite(json!({ "email": " Ana@Example.com " })));
    assert!(o.join(20, who("a1", &["eve@example.com"], None, Some(&v))).is_err());
    let ana = o.join(20, who("a1", &["ana@example.com"], None, Some(&v))).unwrap();
    assert_eq!((ana.role, ana.account.as_deref()), (Role::Member, Some("a1")));
    assert!(o.join(21, who("a2", &["ana@example.com"], None, Some(&v))).is_err());

    // By link, for a guest of one team, who then sees that team and nothing else.
    o.ok(&o.owner, "access.create_team", json!({ "name": "Ops", "handle": "ops", "visibility": "private" }));
    let hash = sha256_hex(b"secret");
    let input = json!({ "hash": hash, "role": "guest", "place": "team:ops", "level": "write", "days": 2 });
    invite(input.clone());
    assert!(o.join(20, who("g", &[], Some(sha256_hex(b"guess")), None)).is_err());
    assert!(o.join(20 + 2 * DAY, who("g", &[], Some(hash.clone()), None)).is_err(), "it has expired");
    let guest = o.join(20, who("g", &[], Some(hash.clone()), None)).unwrap();
    let teams = o.ok(&guest.id, "access.teams", json!({}));
    let names: Vec<&str> = teams["items"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Ops"]);
    assert_eq!(teams["items"][0]["access"], "write", "what they may do there themselves");
    let managed = o.ok(&o.owner, "access.teams", json!({}));
    assert!(managed["items"].as_array().unwrap().iter().all(|t| t["access"] == "manage"));
    let seen = o.ok(&guest.id, "access.members", json!({}))["items"].as_array().unwrap().len();
    assert_eq!(seen, 2, "the owner, who manages it, and themselves");
    // In parts of any size, everyone is there once.
    let everyone = o.ok(&o.owner, "access.members", json!({ "limit": 10_000 }));
    assert!(everyone["next"].is_null());
    let (mut parts, mut after) = (Vec::new(), Value::Null);
    loop {
        let part = o.ok(&o.owner, "access.members", json!({ "limit": 1, "after": after }));
        parts.extend(part["items"].as_array().unwrap().clone());
        after = part["next"].clone();
        if after.is_null() {
            break;
        }
    }
    assert_eq!(&parts, everyone["items"].as_array().unwrap());
    assert!(o.no(&guest.id, "access.member", json!({ "member": ana.id })).contains("no such member"));

    // Someone who left comes back as who they were, but without what they had been given.
    let give = json!({ "place": "team:ops", "to": { "member": ana.id }, "level": "manage" });
    o.ok(&o.owner, "access.give", give);
    o.ok(&o.owner, "access.remove_member", json!({ "member": ana.id }));
    let v = id(&invite(json!({ "email": "ana@example.com", "role": "admin" })));
    let again = o.join(20, who("a1", &["ana@example.com"], None, Some(&v))).unwrap();
    assert_eq!((again.id, again.role, again.active), (ana.id.clone(), Role::Admin, true));
    let page = o.ok(&o.owner, "access.member", json!({ "member": ana.id }));
    assert_eq!(page["access"], json!([]));

    // Administrators invite members but not owners, and what they sent ends with their own role.
    assert!(o.no(&ana.id, "access.invite", json!({ "email": "x@y.zz", "role": "owner" })).contains("Only an owner"));
    let v = id(&o.ok(&ana.id, "access.invite", json!({ "email": "bo@example.com" })));
    o.ok(&o.owner, "access.set_role", json!({ "member": ana.id, "role": "member" }));
    let r = o.join(20, who("b", &["bo@example.com"], None, Some(&v))).unwrap_err();
    assert!(r.message.contains("Ask for a new invitation"), "{}", r.message);

    // Whoever manages a place invites guests to it and nobody more.
    o.ok(&o.owner, "access.give", json!({ "place": "team:ops", "to": { "member": ana.id }, "level": "manage" }));
    let to_ops = |role| json!({ "email": "c@example.com", "role": role, "place": "team:ops" });
    o.ok(&ana.id, "access.invite", to_ops("guest"));
    o.no(&ana.id, "access.invite", to_ops("member"));
}

#[test]
fn whoever_is_invited_to_a_team_is_in_it() {
    let o = Org::new();
    o.ok(&o.owner, "access.create_team", json!({ "name": "Ops", "handle": "ops", "visibility": "private" }));
    o.ok(&o.owner, "access.create_team", json!({ "name": "All of us", "handle": "all" }));
    o.ok(&o.owner, "access.place_team", json!({ "team": "ops", "inside": "all" }));
    let channel = |name: &str, team: &str| {
        let c = o.ok(&o.owner, "chat.create_channel", json!({ "name": name, "teams": [team] }));
        c["id"].as_str().unwrap().to_owned()
    };
    let (ops, all) = (channel("ops", "ops"), channel("everyone", "all"));
    let say = |c: &str, text: &str| {
        o.ok(&o.owner, "chat.post", json!({ "conversation": format!("channel:{c}"), "text": text }));
    };
    for text in ["One", "Two", "Three"] {
        say(&ops, text);
        say(&all, text);
    }
    let join = |account: &str, role: &str, level: &str| {
        let hash = sha256_hex(account.as_bytes());
        o.ok(&o.owner, "access.invite", json!({ "hash": hash, "role": role, "place": "team:ops", "level": level }));
        o.join(20, who(account, &[], Some(hash), None)).unwrap().id
    };
    let inside = |m: &str| {
        let team = o.ok(&o.owner, "access.team", json!({ "team": "ops" }));
        team["members"].as_array().unwrap().contains(&json!(m))
    };
    let own = |m: &str| o.ok(&o.owner, "access.member", json!({ "member": m }))["access"].clone();
    let unread = |m: &str| {
        let seen = o.ok(m, "chat.overview", json!({}));
        let all = seen["channels"].as_array().unwrap().iter();
        all.map(|c| (c["name"].as_str().unwrap().to_owned(), c["unread"].as_u64().unwrap())).collect::<Vec<_>>()
    };

    // To work there, they are in it, and what they can do comes from the team.
    let ana = join("ana", "member", "write");
    assert!(inside(&ana));
    assert_eq!(own(&ana), json!([]));
    assert_eq!(o.ok(&ana, "home.show", json!({}))["teams"], json!(["ops"]));
    // They are in its channels, and those of the team around it, from now on.
    let calm = vec![("everyone".to_owned(), 0), ("ops".to_owned(), 0)];
    assert_eq!(unread(&ana), calm);
    say(&ops, "Four");
    assert_eq!(unread(&ana)[1].1, 1);
    // To manage it, they have that as well.
    let max = join("max", "member", "manage");
    assert!(inside(&max));
    assert_eq!(own(&max)[0]["level"], "manage");
    // Whoever may only read, and a guest, get access and are not in it.
    for (account, role, level) in [("rea", "member", "read"), ("gus", "guest", "write")] {
        let m = join(account, role, level);
        assert!(!inside(&m), "{account}");
        assert_eq!(own(&m)[0]["level"], level);
        assert_eq!(unread(&m), vec![], "{account}");
    }

    // A team that comes into a channel later starts there too.
    let old = o.ok(&o.owner, "chat.create_channel", json!({ "name": "archive" }));
    let old = old["id"].as_str().unwrap();
    say(old, "Long ago");
    o.ok(&o.owner, "chat.add_members", json!({ "channel": old, "teams": ["ops"] }));
    assert_eq!(unread(&ana)[0], ("archive".to_owned(), 0));
}

#[test]
fn a_token_never_outgrows_what_made_it() {
    let o = Org::new();
    let boss = Actor::member(&o.owner, "web");
    let make = |by: &Actor, secret: &str, more: Value| {
        let mut input = json!({ "name": secret, "hash": sha256_hex(secret.as_bytes()) });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o.at(10, by, "access.add_token", input)
    };
    let use_it = |secret: &str, now| match o.engine.sign_in("r", secret, "mcp", now) {
        Ok(a) => Ok(a),
        Err(Fault::Refused(r)) => Err(r),
        Err(e) => panic!("{e:?}"),
    };
    let caps =
        json!({ "elsewhere": "none", "places": { "team:core": "write" }, "operations": ["tickets.*", "access.*"] });
    make(&boss, "first", json!({ "caps": caps, "expires": 1000 })).unwrap();
    let first = use_it("first", 20).unwrap();
    assert!(!first.in_person && first.client.is_some());
    let create = |a: &Actor, team: &str| o.at(20, a, "tickets.create", json!({ "team": team, "title": "T" }));
    create(&first, "core").unwrap();
    let r = o.at(20, &first, "access.add_member", json!({ "name": "X", "kind": "agent" })).unwrap_err();
    assert_eq!(r.code, RefusalCode::NotFound, "it has no say in the organization");
    // It cannot reach its owner's own things, so it cannot make another token either.
    assert!(make(&first, "second", json!({})).is_err());

    // One that can make tokens passes on its limits and its end, and takes them with it.
    let caps = json!({ "elsewhere": "write", "places": {}, "operations": ["access.*"] });
    make(&boss, "third", json!({ "caps": caps, "expires": 2000 })).unwrap();
    let third = use_it("third", 20).unwrap();
    make(&third, "fourth", json!({ "expires": 9_999_999 })).unwrap();
    let fourth = use_it("fourth", 1999).unwrap();
    assert_eq!(create(&fourth, "core").unwrap_err().code, RefusalCode::Forbidden);
    assert!(use_it("fourth", 2000).is_err(), "it lasts no longer than the one that made it");
    let list = o.ok(&o.owner, "access.tokens", json!({}));
    let list = list.as_array().unwrap();
    let find = |name: &str| list.iter().find(|t| t["name"] == name).unwrap();
    assert_eq!(find("first")["last_used"], 20);
    assert!(!list.iter().any(|t| t.to_string().contains(&sha256_hex(b"first"))), "the whole hash is not shown");
    o.ok(&o.owner, "access.revoke_token", json!({ "client": find("third")["client"] }));
    assert!(use_it("third", 21).is_err() && use_it("fourth", 21).is_err() && use_it("first", 21).is_ok());

    // What it did still says that a program did it, after the token is gone.
    o.ok(&o.owner, "access.revoke_token", json!({ "client": first.client }));
    let by = json!({ "member": o.owner, "client": first.client });
    assert_eq!(o.ok(&o.owner, "access.who", by)["client"], "first");

    // A run cannot leave a way in behind.
    let run = Actor { run: Some("run1".into()), ..boss };
    assert!(make(&run, "fifth", json!({})).is_err());
}

/// Tokens made on one day end on one day. Whoever answers for them hears of it in time, once for all of them, and
/// one answer keeps them.
#[test]
fn whoever_answers_for_agents_keeps_their_tokens_before_they_run_out() {
    let o = Org::new();
    let (ana, bo) = (o.add("Ana", "person", "member"), o.add("Bo", "person", "member"));
    let here = |who: &str| Actor { in_person: true, ..Actor::member(who, "web") };
    let end = 10 + 90 * DAY;
    let robots: Vec<String> = ["Door", "Lamp", "Shelf", "Idle"]
        .iter()
        .map(|name| {
            let r = o.add(name, "agent", "member");
            let sponsor = json!({ "agent": r, "sponsor": { "member": ana } });
            o.at(10, &here(&o.owner), "access.set_sponsor", sponsor).unwrap();
            let input = json!({ "name": "t", "hash": sha256_hex(name.as_bytes()), "member": r, "expires": end });
            o.at(10, &Actor::member(&ana, "web"), "access.add_token", input).unwrap();
            r
        })
        .collect();
    let lets_in = |name: &str, now| match o.engine.sign_in("r", name, "mcp", now) {
        Ok(_) => Ok(()),
        Err(Fault::Refused(r)) => Err(r.message),
        Err(e) => panic!("{e:?}"),
    };
    let used = |now| ["Door", "Lamp", "Shelf"].iter().for_each(|n| lets_in(n, now).unwrap());
    let asked = |now, who: &str| {
        let all = o.at(now, &Actor::member(who, "web"), "home.show", json!({})).unwrap().output["needs"].clone();
        let all = all.as_array().unwrap().iter();
        let ours: Vec<Value> = all.filter(|n| n["actions"][0]["op"] == "access.keep_tokens").cloned().collect();
        assert!(ours.len() <= 1, "{ours:?}");
        ours.into_iter().next()
    };
    used(end - 8 * DAY);
    assert!(asked(end - 8 * DAY, &ana).is_none(), "too early to be of use");
    let need = asked(end - 6 * DAY, &ana).unwrap();
    assert_eq!(need["title"], "The access tokens of 3 agents run out soon");
    assert!(!need["said"].as_str().unwrap().contains("Idle"), "nobody misses one that is not used");
    assert_eq!(need["said"].as_str().unwrap().matches("runs out in 6 days").count(), 3, "{need}");
    assert!(asked(end - 6 * DAY, &bo).is_none() && asked(end - 6 * DAY, &robots[0]).is_none());

    // The programs are told what helps, and it still helps then.
    let r = lets_in("Door", end + DAY).unwrap_err();
    assert!(r.contains("ran out") && r.contains("can let it work longer"), "{r}");
    let need = asked(end + DAY, &ana).unwrap();
    assert_eq!(need["title"], "The access tokens of 3 agents ran out");
    let (keep, input) = ("access.keep_tokens", need["actions"][0]["input"].clone());
    let r = o.at(end + DAY, &Actor::member(&ana, "web"), keep, input.clone()).unwrap_err();
    assert_eq!(r.code, RefusalCode::NeedsPerson, "not for a program with a person's token");
    let r = o.at(end + DAY, &here(&bo), keep, input.clone()).unwrap_err();
    assert_eq!(r.code, RefusalCode::NotFound);
    let late = o.at(end + 7 * DAY, &here(&ana), keep, input.clone()).unwrap_err();
    assert!(late.message.contains("more than a week ago"), "{}", late.message);
    let kept = o.at(end + DAY, &here(&ana), keep, input.clone()).unwrap().output;
    assert!(kept.as_array().unwrap().iter().all(|t| t["expires"] == end + 91 * DAY), "{kept}");
    used(end + DAY);
    assert!(asked(end + DAY, &ana).is_none());
    let shorter = json!({ "clients": input["clients"], "days": 5 });
    let r = o.at(end + DAY, &here(&ana), keep, shorter).unwrap_err();
    assert!(r.message.contains("longer than that already"), "{}", r.message);

    // Asked again before the next end, and not after they said that these may go.
    let next = end + 91 * DAY;
    used(next - 2 * DAY);
    let need = asked(next - 2 * DAY, &ana).unwrap();
    let list =
        o.at(next - 2 * DAY, &Actor::member(&ana, "web"), "access.tokens", json!({ "member": robots[0] })).unwrap();
    assert_eq!(list.output[0]["runs_out"], true, "its page says it too");
    let end_them = need["actions"][1]["input"].clone();
    o.at(next - 2 * DAY, &here(&ana), "access.let_tokens_end", end_them).unwrap();
    assert!(asked(next - DAY, &ana).is_none() && asked(next + DAY, &ana).is_none());
    lets_in("Door", next - 1).unwrap();
    assert!(lets_in("Door", next).is_err());
}

/// A token that a program made ends with that program's own, also when it is kept longer.
#[test]
fn a_token_is_kept_no_longer_than_the_one_it_was_made_with() {
    let o = Org::new();
    let here = Actor { in_person: true, ..Actor::member(&o.owner, "web") };
    let make = |by: &Actor, name: &str, end: u64| {
        let input = json!({ "name": name, "hash": sha256_hex(name.as_bytes()), "expires": end });
        o.at(10, by, "access.add_token", input).unwrap().output["client"].as_str().unwrap().to_owned()
    };
    let first = make(&here, "first", 30 * DAY);
    let by = o.engine.sign_in("r", "first", "mcp", 20).unwrap();
    let second = make(&by, "second", 20 * DAY);
    let keep = |clients: Value, days: u32| {
        o.at(19 * DAY, &here, "access.keep_tokens", json!({ "clients": clients, "days": days }))
    };
    let kept = keep(json!([second]), 90).unwrap().output;
    assert_eq!(kept[0]["expires"], 30 * DAY);
    assert!(keep(json!([second]), 90).unwrap_err().message.contains("made with another access token"));
    let kept = keep(json!([second, first]), 90).unwrap().output;
    assert!(kept.as_array().unwrap().iter().all(|t| t["expires"] == 109 * DAY), "{kept}");
}

/// A token that cannot work longer, because the one it was made with ends too and is not used, does not keep the
/// others from it. It is named, with what helps.
#[test]
fn a_token_that_cannot_be_kept_does_not_stop_the_others() {
    let o = Org::new();
    let here = Actor { in_person: true, ..Actor::member(&o.owner, "web") };
    let end = 30 * DAY;
    let make = |by: &Actor, name: &str| {
        let input = json!({ "name": name, "hash": sha256_hex(name.as_bytes()), "expires": end });
        o.at(10, by, "access.add_token", input).unwrap().output["client"].as_str().unwrap().to_owned()
    };
    let enter = |name: &str, now| o.engine.sign_in("r", name, "mcp", now).unwrap();
    make(&here, "first");
    let by = enter("first", 20);
    let made = make(&by, "made");
    let alone = make(&here, "alone");
    let now = 29 * DAY;
    let line = |now| {
        let all = o.at(now, &here, "home.show", json!({})).unwrap().output["needs"].clone();
        all.as_array().unwrap().iter().find(|n| n["about"] == format!("member:{}", o.owner)).cloned()
    };
    enter("made", now);
    let need = line(now).unwrap();
    assert!(need["actions"].as_array().unwrap().iter().all(|a| a["op"] != "access.keep_tokens"), "{need}");
    assert!(need["what"].as_str().unwrap().contains("Create a new one"), "{need}");
    enter("alone", now);
    // One that a connected program made ends with that program's own, which last an hour. Nobody is asked about it.
    let owner = o.owner.clone();
    let put = move |tx: &mut Tx| {
        let whole = tx.get::<Token>(&sha256_hex(b"alone"))?.unwrap();
        let (hash, end) = (sha256_hex(b"program"), Some(now + 1));
        tx.put(&Token { hash, member: owner.clone(), connection: Some("prog".into()), expires: end, ..whole.clone() })?;
        let (hash, by) = (sha256_hex(b"hour"), Some("prog".into()));
        tx.put(&Token { hash, member: owner, name: "hour".into(), made_by: by, expires: end, ..whole })?;
        Ok(Value::Null)
    };
    o.engine.system("r", "test", now, put).unwrap();
    let need = line(now).unwrap();
    assert!(!need["said"].as_str().unwrap().contains("hour"), "{need}");
    let hour = json!({ "clients": [&sha256_hex(b"hour")[..16]], "days": 90 });
    let r = o.at(now, &here, "access.keep_tokens", hour).unwrap_err();
    assert!(r.message.contains("made by a connected program"), "{}", r.message);
    let keep = need["actions"][0]["input"].clone();
    assert_eq!(keep["clients"], json!([alone]), "{need}");
    assert!(need["said"].as_str().unwrap().contains("made: runs out within a day, and needs a new one"), "{need}");
    o.at(now, &here, "access.keep_tokens", keep).unwrap();
    let end_it = line(now).unwrap()["actions"][0]["input"].clone();
    assert_eq!(end_it["clients"], json!([made]));
    o.at(now, &here, "access.let_tokens_end", end_it).unwrap();
    assert!(line(now).is_none());
}

/// Each of a chain goes after the one it was made with, whatever order they are named in.
#[test]
fn a_chain_of_tokens_is_kept_from_its_start() {
    let o = Org::new();
    let here = Actor { in_person: true, ..Actor::member(&o.owner, "web") };
    let mut by = here.clone();
    let mut clients = Vec::new();
    for n in 0..5 {
        let name = format!("chain {n}");
        let input = json!({ "name": name, "hash": sha256_hex(name.as_bytes()), "expires": 30 * DAY });
        clients.push(o.at(10, &by, "access.add_token", input).unwrap().output["client"].clone());
        by = o.engine.sign_in("r", &name, "mcp", 29 * DAY).unwrap();
    }
    clients.reverse();
    let input = json!({ "clients": clients, "days": 90 });
    let kept = o.at(29 * DAY, &here, "access.keep_tokens", input).unwrap().output;
    assert!(kept.as_array().unwrap().iter().all(|t| t["expires"] == 119 * DAY), "{kept}");
}

#[test]
fn only_those_who_answer_for_an_agent_handle_its_tokens() {
    let o = Org::new();
    let (ana, bo) = (o.add("Ana", "person", "member"), o.add("Bo", "person", "member"));
    let agent = o.add("Ada", "agent", "member");
    let token = |by: &str, secret: &str| {
        let hash = sha256_hex(secret.as_bytes());
        o.at(10, &Actor::member(by, "web"), "access.add_token", json!({ "name": "t", "hash": hash, "member": agent }))
    };
    assert!(token(&ana, "1").is_err());
    let team = json!({ "team": "core" });
    o.ok(&o.owner, "access.add_to_team", json!({ "team": "core", "member": ana }));
    o.ok(&o.owner, "access.set_sponsor", json!({ "agent": agent, "sponsor": team }));
    let client = token(&ana, "2").unwrap().output["client"].clone();
    assert!(token(&bo, "3").is_err());
    assert!(o.no(&bo, "access.tokens", json!({ "member": agent })).contains("no such member"));
    assert!(o.no(&bo, "access.revoke_token", json!({ "client": client })).contains("no such token"));
    o.ok(&o.owner, "access.revoke_token", json!({ "client": client }));
}

#[test]
fn an_explanation_names_the_rule_that_decides() {
    let o = Org::new();
    let (ana, guest) = (o.add("Ana", "person", "member"), o.add("Gil", "person", "guest"));
    let input = json!({ "name": "Ada", "kind": "agent", "sponsor": { "member": ana } });
    let ada = o.ok(&o.owner, "access.add_member", input)["id"].as_str().unwrap().to_owned();
    o.ok(&o.owner, "access.give", json!({ "place": "team:core", "to": { "member": ada }, "level": "manage" }));
    let ticket = o.ok(&o.owner, "tickets.create", json!({ "team": "core", "title": "T" }))["id"].clone();
    let object = format!("ticket:{}", ticket.as_str().unwrap());
    let why = |by: &str, member: &str, action: &str| {
        let r = o.ok(by, "access.explain", json!({ "member": member, "object": object, "action": action }));
        (r["allowed"].as_bool().unwrap(), r["because"].as_str().unwrap().to_owned())
    };
    let boss = o.owner.clone();
    let expect = [
        (
            &boss,
            "change_access",
            true,
            "Owner can do this, because owners and administrators manage every place that is not a private channel.",
        ),
        (&ana, "view", true, "Ana can do this, because the place can be read without an invitation."),
        (
            &ana,
            "edit",
            false,
            "Ana cannot do this. It needs write access, and the place can be read without an invitation.",
        ),
        (&guest, "view", false, "Gil cannot do this, because nobody gave them access."),
        (
            &ada,
            "edit",
            false,
            "Ada cannot do this. It needs write access, and an agent has no more than whoever answers for it, and Ana has read access.",
        ),
    ];
    for (who, action, yes, said) in expect {
        assert_eq!(why(&boss, who, action), (yes, said.to_owned()));
    }
    o.ok(&boss, "access.add_to_team", json!({ "team": "core", "member": ana }));
    assert_eq!(why(&boss, &ana, "edit").1, "Ana can do this, because the core team was given write access.");
    assert_eq!(
        why(&boss, &ada, "accept_untrusted").1,
        "Ada cannot do this, because it needs a person with this level to confirm it."
    );
    // About yourself you can always ask, about others only where you manage.
    why(&ana, &ana, "edit");
    assert!(o.no(&ana, "access.explain", json!({ "member": ada, "object": object })).contains("manage access"));
    let nothing = o.no(&guest, "access.explain", json!({ "member": guest, "object": object }));
    assert_eq!(nothing, o.no(&guest, "access.explain", json!({ "member": guest, "object": "ticket:none" })));
}

#[test]
fn the_audit_log_finds_what_was_done_and_hides_private_channels() {
    let o = Org::new();
    let ana = o.add("Ana", "person", "admin");
    let engine = &o.engine;
    // A private channel, with something said in it, as the chat area will do.
    let (channel, me) = (Scope::channel("c1"), ana.clone());
    let place = channel.clone();
    engine
        .system("r", "channel", 11, move |tx| {
            tx.put(&Place { scope: place.clone(), name: "Pay".into(), visibility: Visibility::Sealed })?;
            tx.put(&Grant { scope: place.clone(), subject: Subject::Member(me), level: Level::Manage })?;
            Ok(Value::Null)
        })
        .unwrap();
    for i in 0..30 {
        let at = |who: &str, op: &str, input| o.at(100 + i, &Actor::member(who, "web"), op, input).unwrap();
        at(&o.owner, "tickets.create", json!({ "team": "core", "title": "T" }));
        if i % 10 == 0 {
            let name = format!("Agent {i}");
            at(&ana, "access.add_member", json!({ "name": name, "kind": "agent" }));
            at(&ana, "access.give", json!({ "place": "channel:c1", "to": { "member": o.owner }, "level": "none" }));
        }
    }
    let all = |input: Value| {
        let (mut found, mut before) = (Vec::new(), Value::Null);
        loop {
            let mut input = input.clone();
            input["before"] = before;
            let page = o.ok(&o.owner, "access.audit", input);
            assert_eq!(page["intact"], true);
            found.extend(page["entries"].as_array().unwrap().clone());
            before = page["next"].clone();
            if before.is_null() {
                return found;
            }
        }
    };
    let ops = |v: Vec<Value>| v.iter().map(|e| e["operation"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    let by_ana = all(json!({ "member": ana, "since": 100, "limit": 2 }));
    assert_eq!(by_ana.len(), 6);
    assert!(by_ana.windows(2).all(|w| w[0]["seq"].as_u64() > w[1]["seq"].as_u64()), "newest first, none twice");
    assert!(ops(all(json!({ "since": 100, "until": 101 }))).iter().all(|o| o.starts_with("access.")));
    assert_eq!(all(json!({ "event": "tickets.", "everything": true })).len(), 0);
    assert_eq!(all(json!({ "event": "ticket.", "everything": true, "limit": 7 })).len(), 30);
    assert_eq!(all(json!({ "object": "channel:c1" })).len(), 3, "access to a private channel is on record");
    assert!(o.no(&o.add("Bo", "person", "member"), "access.audit", json!({})).contains("manage access"));
}

/// Someone who has read far back would otherwise read all of it again with each thing that happens.
#[test]
fn what_is_new_in_the_audit_log_leaves_its_older_pages_as_they_are() {
    let o = Org::new();
    let many = |from: u64, to: u64| {
        for i in from..to {
            if i % 40 == 0 {
                o.ok(
                    &o.owner,
                    "access.create_team",
                    json!({ "name": format!("Team {i}"), "handle": format!("t{i}"), "visibility": "organization" }),
                );
            } else {
                o.ok(&o.owner, "tickets.create", json!({ "team": "core", "title": "T" }));
            }
        }
    };
    let pages = || {
        let (mut all, mut before) = (Vec::new(), Value::Null);
        loop {
            let page = o.ok(&o.owner, "access.audit", json!({ "before": before, "limit": 1000 }));
            assert_eq!(page["intact"], true);
            before = page["next"].clone();
            all.push(page);
            if before.is_null() {
                return all;
            }
        }
    };
    let seqs = |pages: &[Value]| {
        pages
            .iter()
            .flat_map(|p| p["entries"].as_array().unwrap())
            .map(|e| e["seq"].as_u64().unwrap())
            .collect::<Vec<_>>()
    };
    let teams = |pages: &[Value]| {
        pages
            .iter()
            .flat_map(|p| p["entries"].as_array().unwrap())
            .filter(|e| e["operation"] == "access.create_team")
            .count()
    };
    many(0, 5000);
    let before = pages();
    assert!(before.len() > 1, "there is something to read back to");
    many(5000, 5081);
    let after = pages();
    assert_eq!(after[1..], before[1..]);
    assert_eq!((teams(&before), teams(&after)), (126, 129), "with the one that was there");
    assert!(seqs(&after).windows(2).all(|w| w[0] > w[1]), "newest first, none twice");
    // Also after the newest page moved on.
    many(5081, 7100);
    assert_eq!(teams(&pages()), 179);
}

/// The owner cannot see into a private channel, and the audit log does not tell them either.
#[test]
fn ordinary_events_in_a_sealed_place_are_counted_and_not_shown() {
    let o = Org::new();
    let seal = |tx: &mut Tx| {
        let scope = Scope::team("core");
        tx.put(&Place { scope, name: "Core".into(), visibility: Visibility::Sealed })?;
        for g in tx.list::<Grant>(&("team:core",), None, 9)?.items {
            tx.remove(&g)?;
        }
        Ok(Value::Null)
    };
    let ana = o.add("Ana", "person", "member");
    o.ok(&o.owner, "tickets.create", json!({ "team": "core", "title": "T" }));
    assert_eq!(
        o.ok(&o.owner, "access.audit", json!({ "everything": true, "event": "ticket." }))["entries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    o.engine.system("r", "seal", 20, seal).unwrap();
    let page = o.ok(&o.owner, "access.audit", json!({ "everything": true, "event": "ticket." }));
    assert_eq!((page["entries"].as_array().unwrap().len(), &page["intact"]), (0, &json!(true)));
    assert_ne!(ana, o.owner);
}

#[test]
fn a_picture_is_a_picture() {
    let o = Org::new();
    let set = |p: &str| {
        let input = json!({ "member": o.owner, "picture": p });
        o.at(10, &Actor::member(&o.owner, "web"), "access.set_profile", input)
    };
    set("data:image/png;base64,iVBORw0KGgoAAAA=").unwrap();
    assert_eq!(o.ok(&o.owner, "access.who", json!({ "member": o.owner }))["has_picture"], true);
    for bad in [
        "data:image/svg+xml;base64,PHN2Zz4=",
        "data:image/png;base64,PHN2Zz4=",
        "https://example.com/a.png",
        "data:image/png;base64,iVBORw0KGgo\" onload=\"x",
    ] {
        assert!(set(bad).is_err(), "{bad}");
    }
    // The list says who has one and when it changed, so that nobody asks for a picture twice.
    let listed = || o.ok(&o.owner, "access.pictures", json!({}))["pictures"][&o.owner].clone();
    let before = listed();
    assert!(before.is_string());
    set("data:image/png;base64,iVBORw0KGgoAAAB=").unwrap();
    assert!(listed().is_string());
    assert_ne!(listed(), before);
    set("").unwrap();
    assert_eq!(o.ok(&o.owner, "access.picture", json!({ "member": o.owner }))["picture"], Value::Null);
    assert_eq!(listed(), Value::Null);
}

/// ACC-5: whoever leaves can hand all their agents to someone else at once, before or after, and only
/// if every one of them could be handed over alone.
#[test]
fn the_agents_of_someone_who_leaves_go_on_with_another() {
    let o = Org::new();
    let (ada, bo, cy) =
        (o.add("Ada", "person", "member"), o.add("Bo", "person", "member"), o.add("Cy", "person", "member"));
    let with = |sponsor: &str, name: &str| {
        let a = o.add(name, "agent", "member");
        o.ok(&o.owner, "access.set_sponsor", json!({ "agent": a, "sponsor": { "member": sponsor } }));
        a
    };
    let (one, two, other) = (with(&ada, "One"), with(&ada, "Two"), with(&bo, "Other"));
    let sponsor =
        |a: &str| o.ok(&o.owner, "access.member", json!({ "member": a }))["member"]["sponsor"]["member"].clone();
    let to = |m: &str| json!({ "member": m });

    // Someone who does not manage members cannot, and an agent is nobody who answers for others.
    assert!(!o.no(&bo, "access.hand_over", json!({ "from": ada, "to": to(&bo) })).is_empty());
    assert!(!o.no(&o.owner, "access.hand_over", json!({ "from": ada, "to": to(&other) })).is_empty());
    assert!(o.no(&o.owner, "access.hand_over", json!({ "from": ada, "to": to(&ada) })).contains("already"));
    assert_eq!((sponsor(&one), sponsor(&two)), (json!(ada), json!(ada)));

    let gone = o.ok(&o.owner, "access.remove_member", json!({ "member": ada, "agents_to": to(&bo) }));
    assert_eq!(gone["paused"], json!([]));
    assert_eq!((sponsor(&one), sponsor(&two), sponsor(&other)), (json!(bo), json!(bo), json!(bo)));

    // Without a name they pause, and all go on once somebody takes them.
    let gone = o.ok(&o.owner, "access.remove_member", json!({ "member": bo }));
    assert_eq!(gone["paused"].as_array().unwrap().len(), 3);
    let paused = |a: &str| o.ok(&o.owner, "access.member", json!({ "member": a }))["paused"].clone();
    assert_eq!(paused(&one), true);
    let all = o.ok(&cy, "access.hand_over", json!({ "from": bo, "to": to(&cy) }));
    assert_eq!(all["agents"].as_array().unwrap().len(), 3);
    assert_eq!((paused(&one), sponsor(&other)), (json!(false), json!(cy)));
}

#[test]
fn only_a_person_changes_a_rule_and_an_agent_still_gives_access() {
    let o = Org::new();
    let agent = o.add("Ada", "agent", "admin");
    o.ok(&o.owner, "access.set_sponsor", json!({ "agent": agent, "sponsor": { "member": o.owner } }));
    let trust = json!({ "trusts_members": true });
    // Not an agent that manages the organization, nor its owner through a program.
    for who in [Actor::member(&agent, "mcp"), Actor::member(&o.owner, "api")] {
        let r = o.at(10, &who, "access.change_organization", trust.clone()).unwrap_err();
        assert_eq!(r.code, RefusalCode::NeedsPerson, "{}", r.message);
    }
    assert_eq!(o.ok(&o.owner, "access.organization", json!({}))["trusts_members"], false);
    let person = Actor { in_person: true, ..Actor::member(&o.owner, "web") };
    o.at(10, &person, "access.change_organization", trust.clone()).unwrap();
    assert_eq!(o.ok(&o.owner, "access.organization", json!({}))["trusts_members"], true);

    // What is no rule stays open to the agent, also in the same operation.
    o.ok(&agent, "access.change_organization", json!({ "name": "Red", "trusts_members": true }));
    let bo = o.add("Bo", "person", "member");
    let give = json!({ "place": "team:core", "to": { "member": bo }, "level": "write" });
    o.ok(&agent, "access.give", give);
}

fn because(mut input: Value) -> Value {
    input["why"] = json!("Moved to another team");
    input
}

#[test]
fn an_agent_never_takes_manage_access_from_a_person() {
    let o = Org::new();
    let add_agent = |name: &str| {
        let input = json!({ "name": name, "kind": "agent", "role": "owner", "sponsor": { "member": o.owner } });
        o.ok(&o.owner, "access.add_member", input)["id"].as_str().unwrap().to_owned()
    };
    let (ada, kim) = (add_agent("Ada"), add_agent("Kim"));
    let (ana, bo) = (o.add("Ana", "person", "member"), o.add("Bo", "person", "admin"));
    let crew = json!({ "name": "Crew", "handle": "crew" });
    o.ok(&o.owner, "access.create_team", crew);
    let give = |to: Value, level: &str| json!({ "place": "team:core", "to": to, "level": level });
    let in_crew = |who: &str| json!({ "team": "crew", "member": who });
    o.ok(&ada, "access.give", give(json!({ "member": ana }), "manage"));
    o.ok(&ada, "access.give", give(json!({ "team": "crew" }), "manage"));
    let cleo = o.add("Cleo", "person", "member");
    o.ok(&ada, "access.add_to_team", in_crew(&cleo));

    // Directly, through the team, by role, and by removing them altogether.
    for (op, input) in [
        ("access.give", give(json!({ "member": ana }), "write")),
        ("access.give", give(json!({ "member": ana }), "none")),
        ("access.give", give(json!({ "team": "crew" }), "read")),
        ("access.remove_from_team", in_crew(&cleo)),
        ("access.set_role", json!({ "member": bo, "role": "member" })),
        ("access.remove_member", json!({ "member": bo })),
        ("access.remove_member", json!({ "member": ana })),
        ("access.remove_member", json!({ "member": cleo })),
    ] {
        let why = o.no(&ada, op, because(input.clone()));
        assert!(why.starts_with("An agent cannot take manage access away from a person."), "{op} {input}: {why}");
    }
    // Someone who has it in two ways keeps it when one ends.
    o.ok(&ada, "access.give", give(json!({ "member": cleo }), "manage"));
    o.ok(&ada, "access.give", because(give(json!({ "team": "crew" }), "read")));
    // Less than manage access, another agent, and what a person does stay open.
    let dan = o.add("Dan", "person", "member");
    o.ok(&ada, "access.give", give(json!({ "member": dan }), "write"));
    o.ok(&ada, "access.give", because(give(json!({ "member": dan }), "none")));
    o.ok(&ada, "access.remove_member", because(json!({ "member": dan })));
    o.ok(&ada, "access.set_role", because(json!({ "member": kim, "role": "member" })));
    o.ok(&o.owner, "access.give", give(json!({ "member": ana }), "none"));
    o.ok(&o.owner, "access.remove_member", json!({ "member": bo }));
}

#[test]
fn whoever_loses_access_is_told_who_took_it_why_and_who_can_give_it_back() {
    let o = Org::new();
    let named = |who: &str| o.ok(who, "access.member", json!({ "member": who }))["member"]["name"].clone();
    let owner = named(&o.owner).as_str().unwrap().to_owned();
    let (ana, gus) = (o.add("Ana", "person", "member"), o.add("Gus", "person", "guest"));
    for handle in ["crew", "vault"] {
        let private = json!({ "name": handle, "handle": handle, "visibility": "private" });
        o.ok(&o.owner, "access.create_team", private);
    }
    let give = |place: &str, to: &Value, level: &str| {
        o.ok(&o.owner, "access.give", because(json!({ "place": place, "to": to, "level": level })));
    };
    // Every place asks for more than they have, so that this is what refuses.
    let refused = |who: &str, team: &str| {
        o.at(10, &Actor::member(who, "web"), "access.change_team", json!({ "team": team, "name": "x" })).unwrap_err()
    };
    let told = |who: &str, team: &str| refused(who, team).message;
    let place =
        |team: &str| o.ok(&o.owner, "access.place", json!({ "place": format!("team:{team}") }))["taken"].clone();
    let (to_ana, crew) = (json!({ "member": ana }), json!({ "team": "crew" }));
    let ends = format!(" {owner} can give it to you.");

    // Nothing was taken: only what is missing, and who can give it.
    assert_eq!(told(&ana, "core"), format!("This needs manage access to Core.{ends}"));

    // From them.
    give("team:core", &to_ana, "manage");
    give("team:core", &to_ana, "write");
    let why = "with this reason: \u{201c}Moved to another team\u{201d}.";
    let direct = format!("This needs manage access to Core. {owner} took it away from you, {why}{ends}");
    assert_eq!(told(&ana, "core"), direct);
    assert_eq!(refused(&ana, "core").detail["taken"]["why"], "Moved to another team");
    assert_eq!(place("core")[0]["from"], to_ana);
    // Only whoever can give it back sees the list.
    assert_eq!(o.ok(&ana, "access.place", json!({ "place": "team:core" }))["taken"], json!([]));
    let asked = json!({ "member": ana, "object": "team:core", "action": "change_access" });
    assert_eq!(o.ok(&o.owner, "access.explain", asked)["taken"]["had"], "manage");
    // Something less than it had does not end it, and having it again does.
    give("team:core", &to_ana, "read");
    assert_eq!(told(&ana, "core"), direct);
    give("team:core", &to_ana, "manage");
    assert_eq!(place("core"), json!([]));
    give("team:core", &to_ana, "none");

    // From a team, and by taking them out of it.
    let (member, out) = (json!({ "team": "crew", "member": ana }), "access.remove_from_team");
    give("team:vault", &crew, "manage");
    o.ok(&o.owner, "access.add_to_team", member.clone());
    give("team:vault", &crew, "write");
    assert!(told(&ana, "vault").contains(&format!("{owner} took it away from crew, {why}")), "{}", told(&ana, "vault"));
    give("team:vault", &crew, "manage");
    give("team:vault", &to_ana, "read");
    o.ok(&o.owner, out, member.clone());
    let left = told(&ana, "vault");
    assert!(left.contains(&format!("{owner} took you out of crew, which has it, without giving a reason.")), "{left}");
    o.ok(&o.owner, "access.add_to_team", member.clone());
    assert_eq!(place("crew"), json!([]));
    // What someone gives up themselves was not taken.
    o.ok(&ana, out, member);
    assert_eq!(place("crew"), json!([]));

    // A place they cannot see any more stays unmentioned, exactly like one that never was.
    let to_gus = json!({ "member": gus });
    give("team:vault", &to_gus, "write");
    give("team:vault", &to_gus, "none");
    assert_eq!(told(&gus, "vault"), told(&gus, "nowhere"));
    // A guest who still sees it learns the reason, and no names.
    give("team:vault", &to_gus, "write");
    give("team:vault", &to_gus, "read");
    let write = json!({ "team": "vault", "title": "T", "text": "x" });
    let said = o.at(10, &Actor::member(&gus, "web"), "documents.create", write).unwrap_err();
    assert!(
        said.message.contains("Someone who manages it took it away from you, with this reason"),
        "{}",
        said.message
    );
    assert!(!serde_json::to_string(&said).unwrap().contains(&owner));
    assert_eq!(said.detail["taken"]["by"], Value::Null);

    // By role, and out of the organization, until they are back.
    let role = |role: &str| o.ok(&o.owner, "access.set_role", because(json!({ "member": ana, "role": role })));
    role("admin");
    role("member");
    let fell = o.no(&ana, "access.create_team", json!({ "name": "New", "handle": "new" }));
    assert!(fell.contains(&format!("{owner} took it away from you, {why}")), "{fell}");
    role("admin");
    let page = || o.ok(&o.owner, "access.member", json!({ "member": ana }))["taken"].clone();
    assert_eq!(page(), Value::Null);
    o.ok(&o.owner, "access.remove_member", because(json!({ "member": ana })));
    assert_eq!(page()["why"], "Moved to another team");
}

#[test]
fn an_agent_says_why_it_takes_access_away_and_untrusted_reasons_go_no_further() {
    let o = Org::new();
    let input = json!({ "name": "Ada", "kind": "agent", "role": "admin", "sponsor": { "member": o.owner } });
    let ada = o.ok(&o.owner, "access.add_member", input)["id"].as_str().unwrap().to_owned();
    let ana = o.add("Ana", "person", "member");
    let level = |level: &str| json!({ "place": "team:core", "to": { "member": ana }, "level": level });
    o.ok(&ada, "access.give", level("write"));
    assert!(o.no(&ada, "access.give", level("read")).starts_with("Say in `why`"));
    assert!(o.no(&ada, "access.remove_member", json!({ "member": ana })).starts_with("Say in `why`"));

    // In a run that has read something untrusted, the reason may be somebody else's words.
    let run = Actor { run: Some("r1".into()), ..Actor::member(&ada, "mcp") };
    o.engine
        .system("r", "test", 10, |tx| {
            tx.mark_untrusted("r1");
            Ok(Value::Null)
        })
        .unwrap();
    o.at(11, &run, "access.give", because(level("read"))).unwrap();
    let edit = json!({ "team": "core", "title": "T", "unrelated": true });
    let ticket = o.ok(&o.owner, "tickets.create", edit)["id"].clone();
    let said = o.no(&ana, "tickets.update", json!({ "ticket": ticket, "title": "Mine" }));
    assert!(
        said.contains("Ada took it away from you. The reason is left out here, because it is untrusted."),
        "{said}"
    );
    assert!(!said.contains("Moved"), "{said}");
}

#[test]
fn any_number_of_repositories_and_teams_leaves_every_team_to_be_found() {
    let o = Org::new();
    for i in 0..150 {
        o.ok(&o.owner, "code.create", json!({ "name": format!("repo-{i}") }));
        o.ok(&o.owner, "access.create_team", json!({ "name": format!("Team {i}"), "handle": format!("t{i}") }));
    }
    let first = o.ok(&o.owner, "access.teams", json!({}));
    let second = o.ok(&o.owner, "access.teams", json!({ "after": first["next"] }));
    assert_eq!(second["next"], json!(null));
    let scopes = |page: &Value| {
        page["items"].as_array().unwrap().iter().map(|t| t["scope"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    let (mut found, rest) = (scopes(&first), scopes(&second));
    assert_eq!(found.len(), 100);
    found.extend(rest);
    let mut all: Vec<_> = (0..150).map(|i| format!("team:t{i}")).chain(["team:core".into()]).collect();
    all.sort();
    assert_eq!(found, all);
}

/// A chain of teams with a place that the outermost was given: Refunds inside Payments inside Money.
struct Teams {
    o: Org,
    ada: String,
    bo: String,
}
impl Teams {
    fn new() -> Self {
        let o = Org::new();
        let [ada, bo] = ["Ada", "Bo"].map(|n| o.add(n, "person", "member"));
        for (name, handle, who) in
            [("Money", "money", None), ("Payments", "payments", Some(&bo)), ("Refunds", "refunds", Some(&ada))]
        {
            o.ok(&o.owner, "access.create_team", json!({ "name": name, "handle": handle, "visibility": "private" }));
            if let Some(who) = who {
                o.ok(&o.owner, "access.add_to_team", json!({ "team": handle, "member": who }));
            }
        }
        o.ok(&o.owner, "access.create_team", json!({ "name": "Vault", "handle": "vault", "visibility": "private" }));
        let give = json!({ "place": "team:vault", "to": { "team": "money" }, "level": "write" });
        o.ok(&o.owner, "access.give", give);
        Teams { o, ada, bo }
    }
    fn place(&self, team: &str, inside: Option<&str>) -> Value {
        self.o.ok(&self.o.owner, "access.place_team", json!({ "team": team, "inside": inside }))
    }
    fn level(&self, who: &str, place: &str) -> String {
        let look = json!({ "member": who, "object": format!("team:{place}") });
        self.o.ok(&self.o.owner, "access.explain", look)["level"].as_str().unwrap().into()
    }
}

/// ACC-15: what a team was given reaches the teams inside it, however deep, and never the other way.
#[test]
fn access_reaches_the_teams_inside_and_never_outward() {
    let t = Teams::new();
    let o = &t.o;
    assert_eq!((t.level(&t.ada, "vault"), t.level(&t.bo, "vault")), ("none".into(), "none".into()));
    t.place("payments", Some("money"));
    let said = t.place("refunds", Some("payments"));
    // The answer names who gains what. Ada already had Refunds.
    let gained = |place: &str| {
        let all = said["changes"].as_array().unwrap();
        let there = all.iter().find(|c| c["place"] == place).unwrap_or_else(|| panic!("{place}: {said}"));
        assert_eq!(there["lose"], json!([]));
        there["gain"].clone()
    };
    for place in ["team:vault", "team:money", "team:payments"] {
        assert_eq!(gained(place), json!([{ "member": t.ada, "before": "none", "after": "write" }]));
    }
    assert_eq!(said["changes"].as_array().unwrap().len(), 3);
    assert_eq!((t.level(&t.ada, "vault"), t.level(&t.bo, "vault")), ("write".into(), "write".into()));
    // Bo is in the outer team, and has nothing of the inner one.
    assert_eq!(t.level(&t.bo, "refunds"), "none");
    let why = o.ok(&t.ada, "access.explain", json!({ "member": t.ada, "object": "team:vault" }));
    assert!(why["because"].as_str().unwrap().contains("the money team was given write access"), "{why}");

    // The page of a team shows where it is, to those who can see that.
    let page = o.ok(&t.ada, "access.team", json!({ "team": "payments" }));
    assert_eq!((&page["inside"], &page["teams"]), (&json!("money"), &json!(["refunds"])));
    let page = o.ok(&t.bo, "access.team", json!({ "team": "payments" }));
    assert_eq!((&page["inside"], &page["teams"]), (&json!("money"), &json!([])));

    // Out again. Only what came from outside goes, and who did it is kept with the reason.
    let out = json!({ "team": "payments", "why": "On their own now" });
    let said = o.ok(&o.owner, "access.place_team", out);
    let lost = said["changes"].as_array().unwrap().iter().find(|c| c["place"] == "team:vault").unwrap();
    assert_eq!(lost["lose"].as_array().unwrap().len(), 2);
    assert_eq!((t.level(&t.ada, "vault"), t.level(&t.ada, "payments")), ("none".into(), "write".into()));
    let why = o.ok(&o.owner, "access.explain", json!({ "member": t.ada, "object": "team:vault" }));
    assert_eq!(why["taken"]["why"], "On their own now");
    t.place("payments", Some("money"));
    assert_eq!(o.ok(&o.owner, "access.place", json!({ "place": "team:money" }))["taken"], json!([]));
}

/// ACC-15: a circle is refused and shown, and nobody learns of a team they cannot see.
#[test]
fn a_circle_of_teams_is_refused_and_shown() {
    let t = Teams::new();
    let o = &t.o;
    t.place("payments", Some("money"));
    t.place("refunds", Some("payments"));
    let no = |who: &str, team: &str, inside: &str| {
        let i = json!({ "team": team, "inside": inside });
        o.at(10, &Actor::member(who, "web"), "access.place_team", i).err().unwrap()
    };
    let r = no(&o.owner, "money", "refunds");
    assert_eq!(r.message, "Money cannot go inside Refunds, because Refunds is inside Payments, which is inside Money.");
    assert_eq!(serde_json::to_value(&r).unwrap()["detail"]["circle"], json!(["money", "refunds", "payments"]));
    assert_eq!(no(&o.owner, "money", "money").message, "A team cannot be inside itself.");

    // It needs manage access to the outer team. To leave, manage access to either is enough.
    let give = |team: &str, who: &str| {
        let i = json!({ "place": format!("team:{team}"), "to": { "member": who }, "level": "manage" });
        o.ok(&o.owner, "access.give", i);
    };
    give("refunds", &t.ada);
    o.ok(&o.owner, "access.create_team", json!({ "name": "Other", "handle": "other" }));
    assert_eq!(no(&t.ada, "refunds", "other").code, RefusalCode::Forbidden);
    assert_eq!(no(&t.bo, "refunds", "money").code, RefusalCode::NotFound);
    o.ok(&t.ada, "access.place_team", json!({ "team": "refunds" }));
    t.place("refunds", Some("payments"));
    give("payments", &t.bo);
    give("other", &t.bo);
    // Bo cannot see Refunds, which is private. Once Bo can, Bo takes it out of the team Bo manages.
    assert_eq!(no(&t.bo, "refunds", "other").code, RefusalCode::NotFound);
    o.ok(&o.owner, "access.give", json!({ "place": "team:refunds", "to": { "member": t.bo }, "level": "read" }));
    let said = o.ok(&t.bo, "access.place_team", json!({ "team": "refunds", "inside": "other" }));
    assert_eq!(said["inside"], "other");
}

/// ACC-15, ACC-12: an agent does not bring access to itself by moving a team, nor take a person's.
#[test]
fn an_agent_does_not_raise_itself_by_moving_teams() {
    let t = Teams::new();
    let o = &t.o;
    let bot = o.add("Bot", "agent", "admin");
    o.ok(&o.owner, "access.add_to_team", json!({ "team": "refunds", "member": bot }));
    let refused = o.no(&bot, "access.place_team", json!({ "team": "refunds", "inside": "payments" }));
    assert!(refused.contains("cannot give more access to itself"), "{refused}");
    t.place("refunds", Some("payments"));
    // Nor the one that its own team is inside of.
    let refused = o.no(&bot, "access.place_team", json!({ "team": "payments", "inside": "money" }));
    assert!(refused.contains("cannot give more access to itself"), "{refused}");
    t.place("payments", Some("money"));
    let out = |why: Value| json!({ "team": "payments", "why": why });
    assert!(o.no(&bot, "access.place_team", out(Value::Null)).contains("Say in `why`"));
    o.ok(&o.owner, "access.give", json!({ "place": "team:vault", "to": { "team": "money" }, "level": "manage" }));
    assert!(
        o.no(&bot, "access.place_team", out(json!("Tidying"))).contains("cannot take manage access away from a person")
    );
    o.ok(&o.owner, "access.place_team", out(Value::Null));
}

/// ACC-15, CHAT-17: people in the teams inside count as in the team, where it answers for an agent
/// and where it is told something.
#[test]
fn people_in_a_team_inside_count_as_in_the_outer_one() {
    let t = Teams::new();
    let o = &t.o;
    // Nobody but Ada, who is in the inner team, answers for the agent.
    o.ok(&o.owner, "access.remove_from_team", json!({ "team": "money", "member": o.owner }));
    o.ok(&o.owner, "access.remove_from_team", json!({ "team": "refunds", "member": o.owner }));
    let bot = o.add("Bot", "agent", "member");
    let sponsor = json!({ "agent": bot, "sponsor": { "team": "money" } });
    assert!(o.at(10, &Actor::member(&o.owner, "web"), "access.set_sponsor", sponsor.clone()).is_err());
    t.place("refunds", Some("money"));
    o.ok(&o.owner, "access.set_sponsor", sponsor);
    assert_eq!(o.ok(&o.owner, "access.member", json!({ "member": bot }))["paused"], false);
    let direct = o.ok(&t.bo, "chat.open_direct", json!({ "members": [bot] }));
    let look = json!({ "channel": direct["id"] });
    let seen = o.ok(&t.ada, "chat.channel", look.clone());
    let here: Vec<&Value> = seen["members"].as_array().unwrap().iter().map(|m| &m["author"]["id"]).collect();
    assert!(here.contains(&&json!(t.ada)), "{seen}");
    assert_eq!(seen["sponsors"][0]["people"], 1);
    // Out of it, the agent has nobody, and Ada no longer reads the conversation.
    t.place("refunds", None);
    assert_eq!(o.ok(&o.owner, "access.member", json!({ "member": bot }))["paused"], true);
    o.no(&t.ada, "chat.channel", look);
}

/// ACC-5: before agents go to someone with less access, it says where they would lose some, and that one can be given
/// the same with it, by someone who may. What nobody may see is not told, and is not given.
#[test]
fn before_agents_go_to_someone_with_less_it_says_what_they_lose() {
    let o = Org::new();
    let (ada, cy, dee) =
        (o.add("Ada", "person", "member"), o.add("Cy", "person", "member"), o.add("Dee", "person", "member"));
    o.ok(&o.owner, "access.create_team", json!({ "name": "Glazes", "handle": "glazes", "visibility": "private" }));
    let give = |to: &str, level: &str| {
        o.ok(&o.owner, "access.give", json!({ "place": "team:glazes", "to": { "member": to }, "level": level }));
    };
    give(&ada, "write");
    let with = |name: &str| {
        let a = o.add(name, "agent", "member");
        o.ok(&o.owner, "access.set_sponsor", json!({ "agent": a, "sponsor": { "member": ada } }));
        a
    };
    let (mixer, idle) = (with("Mixer"), with("Idle"));
    // The agent was given more than Ada has, so only what she has is lost.
    give(&mixer, "manage");
    let before = |who: &str, to: &str| {
        o.ok(who, "access.before_hand_over", json!({ "from": ada, "to": { "member": to } }))["less"].clone()
    };
    let writes = || {
        let ticket = json!({ "team": "glazes", "title": "Mix the celadon", "unrelated": true });
        o.at(10, &Actor::member(&mixer, "mcp"), "tickets.create", ticket).is_ok()
    };
    assert!(writes());
    let less = before(&o.owner, &cy);
    assert_eq!(less.as_array().unwrap().len(), 1, "{less}");
    let one = &less[0];
    assert_eq!((&one["name"], &one["now"], &one["then"]), (&json!("Glazes"), &json!("write"), &json!("none")));
    assert_eq!((&one["agents"], &one["can_give"]), (&json!([mixer]), &json!(true)));
    // Dee does not know that there is such a team, and is told nothing of it.
    assert_eq!(before(&dee, &cy), json!([]));
    assert_eq!(before(&o.owner, &o.owner), json!([]));

    // Handed over without it, the agent can do nothing there, and the page of whoever had it says so.
    let to = json!({ "from": ada, "to": { "member": cy } });
    o.ok(&o.owner, "access.hand_over", to);
    assert!(!writes());
    let handed = |who: &str, of: &str| o.ok(who, "access.member", json!({ "member": of }))["handed_on"].clone();
    let h = handed(&o.owner, &ada);
    let mut both = vec![json!(mixer), json!(idle)];
    both.sort_by_key(ToString::to_string);
    let mut agents = h[0]["agents"].as_array().unwrap().clone();
    agents.sort_by_key(ToString::to_string);
    assert_eq!((agents, &h[0]["less"][0]["name"]), (both, &json!("Glazes")));
    assert_eq!(handed(&dee, &ada)[0]["less"], json!([]), "Dee may not know of it");
    // Once Cy has it, nothing is missing.
    give(&cy, "write");
    assert_eq!((writes(), &handed(&o.owner, &ada)[0]["less"]), (true, &json!([])));

    // In one step with the same access, no more than was there, and only by someone who may give it.
    let to = |give: bool| json!({ "from": cy, "to": { "member": dee }, "with_access": give });
    assert!(!o.no(&dee, "access.hand_over", to(true)).is_empty());
    o.ok(&o.owner, "access.hand_over", to(true));
    assert!(writes());
    let of_dee = o.ok(&o.owner, "access.member", json!({ "member": dee }))["access"].clone();
    assert_eq!(of_dee, json!([{ "scope": "team:glazes", "subject": { "member": dee }, "level": "write" }]));
    // They went on to Dee, so the list of what Cy took from Ada is empty.
    assert_eq!(handed(&o.owner, &ada), Value::Null);
}

/// ACC-5: whoever took on many agents is told once, and those who manage members are told of agents that stopped
/// because nobody was named, until somebody answers for them.
#[test]
fn agents_that_someone_left_behind_are_one_line_in_the_inbox() {
    let o = Org::new();
    let (ada, bo) = (o.add("Ada", "person", "member"), o.add("Bo", "person", "member"));
    for name in ["One", "Two", "Three"] {
        let a = o.add(name, "agent", "member");
        o.ok(&o.owner, "access.set_sponsor", json!({ "agent": a, "sponsor": { "member": ada } }));
    }
    let needs = |who: &str| {
        let all = o.ok(who, "home.show", json!({}))["needs"].as_array().unwrap().clone();
        all.into_iter().filter(|n| n["about"] == json!(format!("member:{ada}"))).collect::<Vec<_>>()
    };
    assert!(needs(&o.owner).is_empty());
    // Ada leaves by herself, and names nobody.
    o.ok(&ada, "access.remove_member", json!({ "member": ada }));
    let line = needs(&o.owner);
    assert_eq!(line.len(), 1);
    assert_eq!(line[0]["title"], "3 agents stopped, because Ada left");
    assert!(needs(&bo).is_empty(), "Bo manages nobody");
    let act = &line[0]["actions"][0];
    assert_eq!(act["op"], "access.hand_over");
    o.ok(&o.owner, act["op"].as_str().unwrap(), act["input"].clone());
    assert!(needs(&o.owner).is_empty());

    let told = |who: &str| {
        while world::follow(&o.engine, "r", 10).unwrap() {}
        let all = o.ok(who, "inbox.list", json!({}))["items"].as_array().unwrap().clone();
        all.iter().map(ToString::to_string).filter(|i| i.contains("answer for")).collect::<Vec<_>>()
    };
    o.ok(&o.owner, "access.hand_over", json!({ "from": o.owner, "to": { "member": bo } }));
    let news = told(&bo);
    assert_eq!(news.len(), 1, "{news:?}");
    assert!(news[0].contains("You answer for the 3 agents that they had now."), "{news:?}");
}
