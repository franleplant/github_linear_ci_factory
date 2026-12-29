//! Channels shared between two organizations (CHAT-13): what each side sees and decides, and that
//! both agree in the end, whatever a worker did twice, late, or in another order.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use chat::sharing::{self, Answered, Wish};
use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault, Member};
use proptest::prelude::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;

const DAY: u64 = 86_400_000;
const HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

struct Two {
    engine: Engine,
    now: Cell<u64>,
}
impl Two {
    fn new() -> (Self, String, String) {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let (host, partner) = (world::found(&engine, "host").owner, world::found(&engine, "partner").owner);
        (Two { engine, now: Cell::new(1_000_000) }, host, partner)
    }
    fn try_as(&self, org: &str, who: &str, op: &str, input: Value) -> Result<Value, String> {
        self.now.set(self.now.get() + 1);
        match world::ask(&self.engine, org, &Actor::member(who, "web"), op, input, None, self.now.get()) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ask(&self, org: &str, who: &str, op: &str, input: Value) -> Value {
        self.try_as(org, who, op, input.clone()).unwrap_or_else(|e| panic!("{op} {input}: {e}"))
    }
    /// A person with an account, which is how another organization recognises them.
    fn person(&self, org: &str, boss: &str, name: &str) -> String {
        let m = id(&self.ask(org, boss, "access.add_member", json!({ "name": name, "kind": "person" })));
        let (who, account) = (m.clone(), format!("account of {name}"));
        let run = move |tx: &mut kernel::Tx| {
            let m = tx.get::<Member>(&who)?.unwrap();
            tx.put(&Member { account: Some(account), ..m })?;
            Ok(Value::Null)
        };
        self.engine.system(org, "signed up", self.now.get(), run).unwrap();
        m
    }
    /// Who someone is in another organization, if they are there now.
    fn there(&self, org: &str, name: &str) -> Option<Member> {
        let account = format!("account of {name}");
        let look = |v: &kernel::View| {
            v.as_system("a check", |v| {
                let all = v.by::<Member>("account", &(&account,), None, 2)?.items;
                assert!(all.len() < 2, "one membership for each account");
                Ok(all.into_iter().find(|m| m.active))
            })
        };
        self.engine.look(org, Actor::nobody("system"), self.now.get(), look).unwrap().0
    }
    fn carry(&self) {
        for _ in 0..100 {
            let work = self.engine.registry().workers["shared channels"];
            let any = ["host", "partner"].map(|r| work(&self.engine, r, self.now.get()).unwrap());
            if any == [false, false] {
                return;
            }
        }
        panic!("the two sides never settle");
    }
    fn channel(&self, boss: &str, name: &str, private: bool) -> String {
        id(&self.ask("host", boss, "chat.create_channel", json!({ "name": name, "private": private })))
    }
    fn texts(&self, org: &str, who: &str, channel: &str) -> Result<Vec<String>, String> {
        let read = self.try_as(org, who, "chat.read", json!({ "conversation": format!("channel:{channel}") }))?;
        Ok(read["messages"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap().to_owned()).collect())
    }
    fn post(&self, who: &str, channel: &str, text: &str) -> Result<Value, String> {
        self.try_as("host", who, "chat.post", json!({ "conversation": format!("channel:{channel}"), "text": text }))
    }
}
fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}

#[test]
fn two_organizations_share_a_channel_and_each_controls_its_own() {
    let (o, hana, pia) = Two::new();
    let c = o.channel(&hana, "launch", true);
    let other = o.channel(&hana, "internal", false);
    o.post(&hana, &c, "Welcome").unwrap();
    let (lin, max) = (o.person("partner", &pia, "Lin"), o.person("partner", &pia, "Max"));
    let share = id(&o.ask("host", &hana, "chat.share_channel", json!({ "channel": c, "hash": HASH })));
    // Knowing that there is an offer is not enough.
    let wrong = json!({ "host": "host", "share": share, "hash": HASH.replace('a', "b"), "members": [lin] });
    o.ask("partner", &pia, "chat.connect_channel", wrong);
    o.carry();
    assert_eq!(o.ask("partner", &pia, "chat.shared", json!({}))[0]["state"], "refused");
    assert_eq!(o.there("host", "Lin"), None);
    let right = json!({ "host": "host", "share": share, "hash": HASH, "members": [lin] });
    assert!(o.try_as("partner", &lin, "chat.connect_channel", right.clone()).is_err(), "only administrators connect");
    o.ask("partner", &pia, "chat.connect_channel", right);
    o.carry();
    // Someone who is in it sees where it is. Someone who is not does not see that it exists.
    let mine = o.ask("partner", &lin, "chat.shared", json!({}));
    assert_eq!((&mine[0]["state"], &mine[0]["now"]["name"]), (&json!("open"), &json!("launch")));
    assert_eq!(mine[0]["path"], format!("/host/chat/c/{c}"));
    assert_eq!(o.ask("partner", &max, "chat.shared", json!({})), json!([]));
    // Lin takes part there as a guest, and sees nothing else.
    let guest = o.there("host", "Lin").unwrap();
    assert_eq!(guest.role, kernel::Role::Guest);
    assert_eq!(o.texts("host", &guest.id, &c).unwrap(), ["Welcome"]);
    o.post(&guest.id, &c, "Thank you").unwrap();
    assert!(o.texts("host", &guest.id, &other).is_err());
    // Everyone in the channel sees whom it is shared with.
    let seen = o.ask("host", &guest.id, "chat.channel", json!({ "channel": c }));
    assert_eq!(
        (&seen["shared"][0]["with"], &seen["shared"][0]["members"][0]["name"]),
        (&json!("partner"), &json!("Lin"))
    );
    // The offer was used up.
    let again = json!({ "channel": c, "hash": HASH.replace('a', "c") });
    let second = id(&o.ask("host", &hana, "chat.share_channel", again));
    assert_eq!(
        o.ask("host", &guest.id, "chat.channel", json!({ "channel": c }))["shared"].as_array().unwrap().len(),
        1
    );
    o.ask("host", &hana, "chat.stop_sharing", json!({ "share": second }));
    // The partner chooses who of its members is in it, and leaving the partner ends it too.
    o.ask("partner", &pia, "chat.set_shared_members", json!({ "share": share, "members": [lin, max] }));
    o.carry();
    let max_there = o.there("host", "Max").unwrap();
    o.ask("partner", &pia, "access.remove_member", json!({ "member": lin }));
    o.carry();
    assert_eq!(o.there("host", "Lin"), None);
    assert!(o.texts("host", &guest.id, &c).is_err() && o.texts("host", &max_there.id, &c).is_ok());
    assert_eq!(o.texts("host", &hana, &c).unwrap(), ["Welcome", "Thank you"], "what they wrote stays");
    // The host ends it at once, before anything is carried over.
    o.ask("host", &hana, "chat.stop_sharing", json!({ "share": share }));
    assert!(o.texts("host", &max_there.id, &c).is_err());
    o.carry();
    assert_eq!(o.there("host", "Max"), None);
    assert_eq!(o.ask("partner", &pia, "chat.shared", json!({}))[0]["state"], "ended");
}

#[test]
fn a_shared_channel_keeps_messages_for_the_shorter_time_of_the_two() {
    let (o, hana, pia) = Two::new();
    let c = o.channel(&hana, "launch", false);
    let lin = o.person("partner", &pia, "Lin");
    let share = id(&o.ask("host", &hana, "chat.share_channel", json!({ "channel": c, "hash": HASH })));
    let link = json!({ "host": "host", "share": share, "hash": HASH, "members": [lin] });
    o.ask("host", &hana, "chat.set_retention", json!({ "public": 30 }));
    o.ask("partner", &pia, "chat.connect_channel", link);
    o.carry();
    let days = |here: u32| {
        o.carry();
        let ours = o.ask("host", &hana, "chat.channel", json!({ "channel": c }))["keep_days"].clone();
        let theirs = o.ask("partner", &lin, "chat.shared", json!({}))[0]["now"]["keep_days"].clone();
        assert_eq!((ours, theirs), (json!(here), json!(here)), "both are shown the same");
    };
    days(30);
    o.ask("partner", &pia, "chat.set_retention", json!({ "public": 10 }));
    days(10);
    o.ask("host", &hana, "chat.edit_channel", json!({ "channel": c, "keep_days": 3 }));
    days(3);
    o.post(&hana, &c, "Old").unwrap();
    o.now.set(o.now.get() + 4 * DAY);
    assert_eq!(o.texts("host", &hana, &c).unwrap(), Vec::<String>::new());
    // A longer time does not bring anything back.
    o.ask("host", &hana, "chat.edit_channel", json!({ "channel": c, "keep_days": 0 }));
    days(10);
    assert_eq!(o.texts("host", &hana, &c).unwrap(), Vec::<String>::new());
    o.post(&hana, &c, "Newer").unwrap();
    o.now.set(o.now.get() + 11 * DAY);
    o.ask("host", &hana, "chat.stop_sharing", json!({ "share": share }));
    assert_eq!(o.texts("host", &hana, &c).unwrap(), Vec::<String>::new());
    assert_eq!(o.ask("host", &hana, "chat.channel", json!({ "channel": c }))["keep_days"], 30);
}

#[test]
fn an_answer_that_arrives_late_does_not_replace_a_newer_one() {
    let (o, hana, pia) = Two::new();
    let c = o.channel(&hana, "launch", false);
    let share = id(&o.ask("host", &hana, "chat.share_channel", json!({ "channel": c, "hash": HASH })));
    let link = json!({ "host": "host", "share": share, "hash": HASH });
    o.ask("partner", &pia, "chat.connect_channel", link);
    o.carry();
    let wish = sharing::ask(&o.engine, "partner", &share, o.now.get()).unwrap().unwrap();
    let old = sharing::tell_host::<app::objects::Product>(&o.engine, "host", &share, wish, o.now.get()).unwrap();
    o.ask("host", &hana, "chat.edit_channel", json!({ "channel": c, "name": "launched" }));
    o.carry();
    sharing::tell_partner(&o.engine, "partner", &share, old, o.now.get()).unwrap();
    assert_eq!(o.ask("partner", &pia, "chat.shared", json!({}))[0]["now"]["name"], "launched");
}

#[test]
fn a_wish_that_arrives_after_they_left_lets_nobody_in() {
    let (o, hana, pia) = Two::new();
    let c = o.channel(&hana, "launch", true);
    let lin = o.person("partner", &pia, "Lin");
    let share = id(&o.ask("host", &hana, "chat.share_channel", json!({ "channel": c, "hash": HASH })));
    let link = json!({ "host": "host", "share": share, "hash": HASH, "members": [lin] });
    o.ask("partner", &pia, "chat.connect_channel", link);
    // A worker is held up here. Meanwhile they leave, before the host ever heard of them.
    let wish = sharing::ask(&o.engine, "partner", &share, o.now.get()).unwrap().unwrap();
    o.ask("partner", &pia, "chat.disconnect_channel", json!({ "share": share }));
    o.carry();
    let answer = sharing::tell_host::<app::objects::Product>(&o.engine, "host", &share, wish, o.now.get()).unwrap();
    sharing::tell_partner(&o.engine, "partner", &share, answer, o.now.get()).unwrap();
    o.carry();
    assert_eq!(o.there("host", "Lin"), None);
    assert_eq!(o.ask("host", &hana, "chat.channel", json!({ "channel": c }))["members"].as_array().unwrap().len(), 1);
    // The offer is used up, as it is when the host hears of both.
    assert_eq!(o.ask("host", &hana, "chat.channel", json!({ "channel": c }))["shared"], json!([]));
}

#[test]
fn an_offer_works_once_and_only_people_with_accounts_come() {
    let (o, hana, pia) = Two::new();
    let zoe = world::found(&o.engine, "third").owner;
    let c = o.channel(&hana, "launch", false);
    let share = id(&o.ask("host", &hana, "chat.share_channel", json!({ "channel": c, "hash": HASH })));
    let link = |members: Value| json!({ "host": "host", "share": share, "hash": HASH, "members": members });
    let bot = json!({ "name": "Bot", "kind": "agent", "sponsor": { "member": pia } });
    let bot = id(&o.ask("partner", &pia, "access.add_member", bot));
    assert!(o.try_as("partner", &pia, "chat.connect_channel", link(json!([bot]))).unwrap_err().contains("agent"));
    assert!(o.try_as("partner", &pia, "chat.connect_channel", link(json!([pia]))).unwrap_err().contains("account"));
    assert!(o.try_as("host", &hana, "chat.connect_channel", link(json!([]))).is_err());
    // An organization that does not exist is not created by asking it.
    let nowhere = json!({ "host": "nowhere", "share": "x", "hash": HASH });
    o.ask("partner", &pia, "chat.connect_channel", nowhere);
    o.ask("partner", &pia, "chat.connect_channel", link(json!([])));
    o.carry();
    assert!(!o.engine.realms().unwrap().contains(&"nowhere".to_owned()));
    o.ask("third", &zoe, "chat.connect_channel", link(json!([])));
    let work = o.engine.registry().workers["shared channels"];
    while work(&o.engine, "third", o.now.get()).unwrap() {}
    assert_eq!(o.ask("third", &zoe, "chat.shared", json!({}))[0]["state"], "refused");
    let states: BTreeSet<String> = o
        .ask("partner", &pia, "chat.shared", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["state"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(states, BTreeSet::from(["open".to_owned(), "refused".to_owned()]));
}

#[derive(Clone, Debug)]
enum Do {
    /// Which channel, and who of the partner's four is in it from now on.
    Members(usize, u8),
    /// The host changes how long messages are kept.
    Days(usize, u8),
    Stop(usize),
    Leave(usize),
    Remove(usize),
    /// One worker takes one piece of work and does it, or does it and dies before saying so.
    Carry(bool, bool),
    /// Another worker takes a step of its own, slowly: it begins, or goes on with one of those
    /// that are under way.
    Slowly(usize, usize),
    Later,
}
/// How far a slow worker is.
enum Way {
    Asked(usize, Wish),
    Told(usize, Answered),
}
fn step() -> impl Strategy<Value = Do> {
    prop_oneof![
        6 => (0..2_usize, 0..16_u8).prop_map(|(c, m)| Do::Members(c, m)),
        2 => (0..2_usize, 1..90_u8).prop_map(|(c, d)| Do::Days(c, d)),
        1 => (0..2_usize).prop_map(Do::Stop),
        1 => (0..2_usize).prop_map(Do::Leave),
        1 => (0..4_usize).prop_map(Do::Remove),
        6 => (any::<bool>(), any::<bool>()).prop_map(|(h, dies)| Do::Carry(h, dies)),
        8 => (0..2_usize, 0..4_usize).prop_map(|(c, i)| Do::Slowly(c, i)),
        2 => Just(Do::Later),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 400, failure_persistence: None, ..ProptestConfig::default() })]

    /// Whatever happens in which order, once everything has been carried over exactly those are
    /// in each channel whom the partner last chose and still has, and nobody else is left.
    #[test]
    fn both_organizations_agree_in_the_end(steps in proptest::collection::vec(step(), 1..40)) {
        let (o, hana, pia) = Two::new();
        let names = ["Lin", "Max", "Noa", "Oli"];
        let ids: Vec<String> = names.iter().map(|n| o.person("partner", &pia, n)).collect();
        let channels = [o.channel(&hana, "one", true), o.channel(&hana, "two", false)];
        let mut shares = Vec::new();
        for c in &channels {
            let share = id(&o.ask("host", &hana, "chat.share_channel", json!({ "channel": c, "hash": HASH })));
            o.ask("partner", &pia, "chat.connect_channel", json!({ "host": "host", "share": share, "hash": HASH }));
            shares.push(share);
        }
        let mut wanted = [BTreeSet::new(), BTreeSet::new()];
        let mut gone = BTreeSet::new();
        let mut over = [false, false];
        let mut ways = Vec::new();
        for s in steps {
            match s {
                Do::Members(c, bits) => {
                    let who: BTreeSet<usize> = (0..4).filter(|i| bits & (1 << i) != 0 && !gone.contains(i)).collect();
                    let members: Vec<&String> = who.iter().map(|i| &ids[*i]).collect();
                    let r = o.try_as("partner", &pia, "chat.set_shared_members", json!({ "share": shares[c], "members": members }));
                    if r.is_ok() && !over[c] {
                        wanted[c] = who;
                    }
                }
                Do::Days(c, d) => {
                    o.ask("host", &hana, "chat.edit_channel", json!({ "channel": channels[c], "keep_days": d }));
                }
                // Before the partner took it up, this takes back the offer.
                Do::Stop(c) => over[c] |= o.try_as("host", &hana, "chat.stop_sharing", json!({ "share": shares[c] })).is_ok(),
                Do::Leave(c) => over[c] |= o.try_as("partner", &pia, "chat.disconnect_channel", json!({ "share": shares[c] })).is_ok(),
                Do::Remove(i) => {
                    if gone.insert(i) {
                        o.ask("partner", &pia, "access.remove_member", json!({ "member": ids[i] }));
                    }
                }
                Do::Carry(host, dies) => {
                    let realm = if host { "host" } else { "partner" };
                    if dies {
                        // It is held, and the same is done again when the hold runs out.
                        o.engine.take_effect(realm, "chat.carry_share", "dead", 60_000, o.now.get()).unwrap();
                    } else {
                        o.engine.registry().workers["shared channels"](&o.engine, realm, o.now.get()).unwrap();
                    }
                }
                Do::Slowly(c, i) => {
                    let (share, now) = (&shares[c], o.now.get());
                    if i >= ways.len() {
                        if let Some(w) = sharing::ask(&o.engine, "partner", share, now).unwrap() {
                            ways.push(Way::Asked(c, w));
                        }
                        continue;
                    }
                    match ways.remove(i) {
                        Way::Asked(c, w) => {
                            let told = sharing::tell_host::<app::objects::Product>(&o.engine, "host", &shares[c], w, now);
                            ways.push(Way::Told(c, told.unwrap()));
                        }
                        Way::Told(c, a) => sharing::tell_partner(&o.engine, "partner", &shares[c], a, now).unwrap(),
                    }
                }
                Do::Later => o.now.set(o.now.get() + 61_000),
            }
        }
        o.now.set(o.now.get() + 61_000);
        o.carry();
        let mut anywhere = BTreeSet::new();
        for c in 0..2 {
            let expected: BTreeSet<usize> = if over[c] { BTreeSet::new() } else { &wanted[c] - &gone };
            for (i, name) in names.iter().enumerate() {
                let reads = o.there("host", name).is_some_and(|m| {
                    let seen = o.ask("host", &hana, "chat.channel", json!({ "channel": channels[c] }));
                    seen["members"].as_array().unwrap().iter().any(|x| x["author"]["id"] == m.id.as_str())
                });
                prop_assert_eq!(reads, expected.contains(&i), "{} in {}", name, c);
            }
            anywhere.extend(expected);
            let states = o.ask("partner", &pia, "chat.shared", json!({}));
            let mine = states.as_array().unwrap().iter().find(|l| l["id"] == shares[c].as_str()).unwrap();
            prop_assert_eq!(mine["state"] == "open", !over[c]);
            if !over[c] {
                let here = o.ask("host", &hana, "chat.channel", json!({ "channel": channels[c] }));
                prop_assert_eq!(&mine["now"]["keep_days"], &here["keep_days"]);
            }
        }
        for (i, name) in names.iter().enumerate() {
            prop_assert_eq!(o.there("host", name).is_some(), anywhere.contains(&i), "{} is a guest", name);
        }
    }
}
