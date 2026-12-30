use crate::{ORG, secret, words};
use access::members::Founder;
use files::store::Files;
use kernel::log::sha256_hex;
use kernel::{Actor, Engine, Member, Request, Token};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use store_pg::PgStore;

pub struct Size {
    pub people: usize,
    pub agents: usize,
    pub teams: usize,
    pub repositories: usize,
    pub channels: usize,
    pub tickets: usize,
    pub messages: usize,
}

/// As many as fit in one commit, so that filling is as fast as it can be.
const AT_ONCE: usize = 256;

fn now() -> u64 {
    u64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis()).unwrap()
}

struct Filling {
    engine: Engine,
}
impl Filling {
    fn ask(&self, who: &str, op: &str, input: Value) -> Value {
        let actor = Actor::member(who, "web");
        let request = Request { actor, op: op.into(), input, key: None, expect: None, preview: false };
        self.engine.run(ORG, request, now()).unwrap_or_else(|e| panic!("{op}: {e:?}")).output
    }
    /// How many of these there are already.
    fn made(&self, what: &str) -> usize {
        let key = format!("load:{what}");
        let look = |v: &kernel::View| v.as_system("measuring", |v| v.get::<Token>(&key));
        let known = self.engine.look(ORG, Actor::nobody("system"), now(), look).unwrap().0;
        known.map_or(0, |t| t.name.parse().unwrap())
    }
    /// Makes those from the ones there are to `wanted`, many at once, and says how fast.
    fn up_to(&self, what: &str, wanted: usize, one: impl Fn(usize) + Sync) {
        const STRETCH: usize = 20_000;
        let mut from = self.made(what);
        while from < wanted {
            let to = wanted.min(from + STRETCH);
            let (next, start) = (AtomicUsize::new(from), Instant::now());
            std::thread::scope(|s| {
                for _ in 0..AT_ONCE.min(to - from) {
                    s.spawn(|| {
                        loop {
                            let n = next.fetch_add(1, Ordering::Relaxed);
                            if n >= to {
                                break;
                            }
                            one(n);
                        }
                    });
                }
            });
            // Kept as a token that signs nobody in, because that needs no record of its own.
            self.token(&format!("load:{what}"), String::new(), &to.to_string());
            let each_second = (to - from) as f64 / start.elapsed().as_secs_f64();
            println!("{to} {what}, {each_second:.0} a second");
            from = to;
        }
    }
    fn token(&self, hash: &str, member: String, name: &str) {
        let t = Token {
            hash: hash.into(),
            member,
            name: name.into(),
            caps: vec![],
            expires: None,
            created: 1,
            last_used: None,
            made_by: None,
            for_run: None,
            connection: None,
            may_end: false,
        };
        let put = move |tx: &mut kernel::Tx| tx.put(&t).map(|()| Value::Null);
        self.engine.system(ORG, "load.token", now(), put).unwrap();
    }
    fn member(&self, kind: &str, n: usize) -> String {
        let hash = sha256_hex(secret(kind, n).as_bytes());
        let look = |v: &kernel::View| v.as_system("measuring", |v| v.get::<Token>(&hash));
        self.engine.look(ORG, Actor::nobody("system"), now(), look).unwrap().0.unwrap().member
    }
    fn channels(&self, owner: &str) -> Vec<String> {
        let mut all = Vec::new();
        let mut after = Value::Null;
        loop {
            let page = self.ask(owner, "chat.channels", json!({ "after": after }));
            for c in page["items"].as_array().unwrap() {
                let number = c["name"].as_str().unwrap().rsplit('-').next().unwrap().parse::<usize>().unwrap();
                all.push((number, c["id"].as_str().unwrap().to_owned()));
            }
            after = page["next"].clone();
            if after.is_null() {
                all.sort();
                return all.into_iter().map(|(_, id)| id).collect();
            }
        }
    }
}

pub fn fill(size: &Size) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL says where");
    let engine = app::engine(Arc::new(PgStore::open(&url).unwrap()), Files::memory());
    let f = Filling { engine };
    let owner = f
        .engine
        .system(ORG, "org.found", now(), |tx| {
            Ok(match tx.list::<Member>(&(), None, 1)?.items.first() {
                Some(_) => Value::Null,
                None => access::found(tx, ORG, "Owner", Founder::Token(sha256_hex(secret("owner", 0).as_bytes())))?
                    .id
                    .into(),
            })
        })
        .unwrap()
        .output;
    let owner = owner.as_str().map_or_else(|| f.member("owner", 0), str::to_owned);

    f.up_to("teams", size.teams, |n| {
        f.ask(&owner, "access.create_team", json!({ "name": format!("Team {n}"), "handle": format!("t{n}") }));
    });
    for (kind, name, many) in [("person", "people", size.people), ("agent", "agents", size.agents)] {
        f.up_to(name, many, |n| {
            let m = f.ask(&owner, "access.add_member", json!({ "name": format!("{kind} {n}"), "kind": kind }));
            let id = m["id"].as_str().unwrap();
            f.ask(&owner, "access.add_to_team", json!({ "team": format!("t{}", n % size.teams), "member": id }));
            f.token(&sha256_hex(secret(kind, n).as_bytes()), id.to_owned(), "load");
        });
    }
    let members = |kind: &str, many: usize| -> Vec<String> { (0..many).map(|n| f.member(kind, n)).collect() };
    let (people, agents) = (members("person", size.people), members("agent", size.agents));
    // Someone in a team. Every third is an agent.
    let someone = |team: usize, n: usize| {
        let all = if n.is_multiple_of(3) { &agents } else { &people };
        &all[(n * size.teams + team) % all.len()]
    };

    f.up_to("repositories", size.repositories, |n| {
        f.ask(&owner, "code.create", json!({ "name": format!("repository-{n}"), "description": words(n, 8) }));
    });
    f.up_to("tickets", size.tickets, |n| {
        // Somebody in the team, most of whose work is finished.
        let team = n % size.teams;
        let who = someone(team, n / size.teams);
        let input = json!({ "team": format!("t{team}"), "title": words(n, 6), "description": words(n ^ 0xffff_ffff, 40),
            "criteria": [words(n + 7, 8)], "priority": n % 5 });
        let t = f.ask(who, "tickets.create", input);
        if !n.is_multiple_of(10) {
            f.ask(who, "tickets.cancel", json!({ "ticket": t["id"], "reason": "Not needed any more." }));
        }
    });
    f.up_to("channels", size.channels, |n| {
        let input = json!({ "name": format!("channel-{n}"), "purpose": words(n, 6), "teams": [format!("t{}", n % size.teams)] });
        f.ask(&owner, "chat.create_channel", input);
    });
    if size.messages > 0 {
        let channels = f.channels(&owner);
        f.up_to("messages", size.messages, |n| {
            // A few channels have most of the messages.
            let c = if n.is_multiple_of(2) { n / 2 % 5 } else { n / 2 % channels.len() };
            let who = someone(c % size.teams, n / 2);
            let c = &channels[c];
            f.ask(who, "chat.post", json!({ "conversation": format!("channel:{c}"), "text": words(n, 14) }));
        });
    }
}
