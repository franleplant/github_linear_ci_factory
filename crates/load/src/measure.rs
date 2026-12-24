use crate::{ORG, secret, words};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use ureq::Agent;

pub struct Plan {
    /// Servers of one installation. Requests take turns, and a page stays with one.
    pub servers: Vec<String>,
    /// Open pages of people, which show what is current.
    pub pages: usize,
    /// What people and agents ask besides, for each second, whether or not answers keep up.
    pub rate: usize,
    pub seconds: usize,
}

const TEAMS: usize = 50;
const PEOPLE: usize = 1000;
const AGENTS: usize = 5000;
/// Before anything counts, so that servers have read what they need all the time.
const WARM: Duration = Duration::from_secs(8);

pub fn millis() -> u64 {
    u64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis()).unwrap()
}
/// One for all, because each has memory of its own. It keeps a connection for everyone.
pub fn agent() -> Agent {
    static AGENT: LazyLock<Agent> = LazyLock::new(|| {
        let config = Agent::config_builder().http_status_as_error(false);
        let config = config.input_buffer_size(8 << 10).output_buffer_size(8 << 10);
        config.max_idle_connections(10_000).max_idle_connections_per_host(10_000).build().into()
    });
    AGENT.clone()
}

#[derive(Default)]
pub struct Times {
    /// Whether it counts yet.
    pub on: AtomicBool,
    all: Mutex<BTreeMap<String, Vec<f64>>>,
    pub failed: Mutex<BTreeMap<String, usize>>,
    counted: Mutex<BTreeMap<&'static str, usize>>,
}
impl Times {
    pub fn note(&self, what: &str, ms: f64) {
        if self.on.load(Ordering::Relaxed) {
            self.all.lock().unwrap().entry(what.to_owned()).or_default().push(ms);
        }
    }
    /// Something of which only the number matters.
    pub fn count(&self, what: &'static str) {
        if self.on.load(Ordering::Relaxed) {
            *self.counted.lock().unwrap().entry(what).or_default() += 1;
        }
    }
    pub fn print(&self) {
        println!("{:<34}{:>9}{:>9}{:>9}{:>9}{:>9}", "", "count", "half", "95 %", "99 %", "all");
        for (what, times) in self.all.lock().unwrap().iter_mut() {
            times.sort_by(f64::total_cmp);
            let at = |p: usize| times[(times.len() * p / 100).min(times.len() - 1)];
            println!("{what:<34}{:>9}{:>9.1}{:>9.1}{:>9.1}{:>9.1}", times.len(), at(50), at(95), at(99), at(100));
        }
        for (what, many) in self.counted.lock().unwrap().iter() {
            println!("{what:<34}{many:>9}");
        }
        for (what, many) in self.failed.lock().unwrap().iter() {
            println!("FAILED {many} times: {what}");
        }
    }
}

pub struct Caller<'a> {
    pub agent: Agent,
    pub server: &'a str,
    pub token: String,
    pub times: &'a Times,
    /// Counts what is asked for a page, because the server can hear it in another order.
    pub turn: AtomicUsize,
}
impl Caller<'_> {
    pub fn ask(&self, op: &str, input: &Value) -> Option<Value> {
        self.ask_as(op, input, None).map(|v| v["output"].clone())
    }
    fn ask_as(&self, op: &str, input: &Value, page: Option<(&str, usize, &str)>) -> Option<Value> {
        let mut r = self.agent.post(format!("{}/api/v1/{ORG}/{op}", self.server));
        // Machines say who they are in the input.
        if !self.token.is_empty() {
            r = r.header("authorization", format!("Bearer {}", self.token));
        }
        if let Some((page, n, shows)) = page {
            let turn = self.turn.fetch_add(1, Ordering::Relaxed);
            r = r.header("page", page).header("question", n).header("turn", turn).header("shows", shows);
        }
        let r = r.send_json(input);
        let why = match r {
            Ok(mut r) if r.status() == 200 => return r.body_mut().read_json::<Value>().ok(),
            Ok(mut r) => {
                let said = r.body_mut().read_json::<Value>().unwrap_or_default();
                format!("{op}: {}, {}", r.status(), said["code"])
            }
            Err(e) => format!("{op}: {e}"),
        };
        *self.times.failed.lock().unwrap().entry(why).or_default() += 1;
        None
    }
}

struct World {
    channels: Vec<String>,
    tickets: Vec<String>,
}

/// What someone asks. Half of it looks at things, as most of what people and agents do.
fn action(c: &Caller, w: &World, n: usize, who: usize, agent: bool) -> (&'static str, Option<Value>) {
    // In a team they are in, because only there they can change things.
    let team = format!("t{}", who % TEAMS);
    let conversation =
        || format!("channel:{}", w.channels[who % TEAMS + TEAMS * (n / 100 % (w.channels.len() / TEAMS))]);
    let common = || words(n, 2);
    let rare = || format!("item{}", n * 7919 % 40_000);
    let ticket = || &w.tickets[n * 31 % w.tickets.len()];
    let ask = |name: &'static str, op: &str, input: Value| (name, c.ask(op, &input));
    match n / 7 % if agent { 5 } else { 10 } {
        0 => {
            let (name, got) = ask("agent claims the next ticket", "tickets.claim_next", json!({ "team": team }));
            // There may be nothing to claim.
            if let Some(g) = got.as_ref().filter(|g| g["ticket"].is_object()) {
                c.ask(
                    "tickets.release",
                    &json!({ "ticket": g["ticket"]["id"], "epoch": g["ticket"]["hold"]["epoch"] }),
                );
            }
            (name, got)
        }
        1 => ask("make a ticket", "tickets.create", json!({ "team": team, "title": words(n, 6) })),
        2 => ask("ticket", "tickets.get", json!({ "ticket": ticket() })),
        3 => ask(
            "post a message",
            "chat.post",
            json!({ "conversation": conversation(), "text": format!("at:{}", millis()) }),
        ),
        4 => ask("ready tickets", "tickets.ready", json!({ "team": team })),
        5 => ask("tickets of a team", "tickets.list", json!({ "team": team })),
        6 => ask("messages of a channel", "chat.read", json!({ "conversation": conversation() })),
        7 => ask("search messages, common words", "chat.search", json!({ "text": common() })),
        8 => ask("search messages, a rare word", "chat.search", json!({ "text": rare() })),
        _ => ask("everything unread", "chat.unread", json!({})),
    }
}

/// Something a page keeps on screen. What it shows straight from one answer, the server sends again.
/// What it puts together from several, it asks again when the server says that one of them changed.
struct Question {
    op: &'static str,
    input: Value,
    together: bool,
    number: usize,
    kept: bool,
}

/// What the web app asks for its pages, as a browser showed on 2026-12-23.
fn questions(w: &World, n: usize) -> Vec<Question> {
    let q = |op, input, together| Question { op, input, together, number: 0, kept: false };
    let mut all: Vec<Question> = ["access.me", "access.organization", "access.pictures", "access.teams", "home.count"]
        .map(|op| q(op, json!({}), false))
        .into();
    all.push(q("access.members", json!({ "limit": 10_000 }), false));
    let team = format!("t{}", n % TEAMS);
    match n % 3 {
        0 => {
            for op in ["overview", "scheduled", "status", "shared", "emoji", "drafts", "groups"] {
                all.push(q(CHAT.iter().find(|x| x.ends_with(op)).unwrap(), json!({}), false));
            }
            let channel = &w.channels[n % w.channels.len()];
            all.push(q("chat.channel", json!({ "channel": channel }), false));
            all.push(q("decisions.list", json!({ "mine": true }), false));
            all.push(q("chat.changes", json!({ "conversation": format!("channel:{channel}"), "after": 0 }), true));
        }
        1 => {
            all.push(q("teams.workflow", json!({ "team": team }), false));
            all.push(q("tickets.ready", json!({ "team": team, "limit": 100 }), false));
            all.push(q("tickets.conflicts", json!({ "team": team }), false));
            all.push(q("tickets.flagged", json!({ "team": team }), false));
            let look = json!({ "teams": [team], "filter": { "categories": ["triage"] }, "sort": "created" });
            all.push(q("views.show", json!({ "look": look, "limit": 200 }), false));
        }
        _ => {
            let ticket = &w.tickets[n * 31 % w.tickets.len()];
            let subject = format!("ticket:{ticket}");
            all.push(q("tickets.get", json!({ "ticket": ticket, "full": false }), false));
            all.push(q("teams.workflow", json!({ "team": team }), false));
            all.push(q("projects.list", json!({ "team": team }), false));
            for op in ["tickets.conflicts", "tickets.history"] {
                all.push(q(op, json!({ "ticket": ticket }), false));
            }
            all.push(q("inbox.follows", json!({ "subject": subject }), false));
            all.push(q("trace.show", json!({ "of": subject }), false));
            all.push(q("evidence.about", json!({ "of": subject }), false));
            all.push(q("chat.linked", json!({ "object": subject }), true));
            all.push(q("documents.list", json!({ "about": subject }), true));
            all.push(q("decisions.list", json!({ "about": subject }), true));
        }
    }
    all
}
const CHAT: [&str; 7] =
    ["chat.overview", "chat.scheduled", "chat.status", "chat.shared", "chat.emoji", "chat.drafts", "chat.groups"];

/// A page that shows a channel, a ticket list or a ticket. It keeps itself current as
/// `web/src/api/client.ts` does.
fn page(c: &Caller, w: &World, n: usize, over: &AtomicBool, read: &AtomicUsize, open: &AtomicUsize) {
    let name = format!("load-{}-{n}", millis());
    let (tell, told) = channel();
    let (address, token) = (format!("{}/api/v1/{ORG}/follow?page={name}", c.server), c.token.clone());
    std::thread::Builder::new()
        .stack_size(256 << 10)
        .spawn(move || {
            let r = agent().get(address).header("authorization", format!("Bearer {token}")).call();
            let mut kind = String::new();
            let _ = tell.send(News::Open);
            for line in BufReader::new(r.unwrap().into_body().into_reader()).lines() {
                let Ok(line) = line else { break };
                if let Some(k) = line.strip_prefix("event: ") {
                    k.clone_into(&mut kind);
                } else if let Some(data) = line.strip_prefix("data: ") {
                    // Only the number counts here. A browser would show the rest.
                    let number = || serde_json::from_str::<Numbered>(data).unwrap();
                    if tell.send(if kind == "read" { News::Read(number()) } else { News::Happened }).is_err() {
                        break;
                    }
                } else if line.is_empty() {
                    kind.clear();
                }
            }
        })
        .unwrap();
    let mut all = questions(w, n);
    let mut numbers = 0;
    for q in &mut all {
        if q.op == "chat.changes" {
            let now = c.ask("chat.read", &json!({ "conversation": q.input["conversation"] }));
            q.input["after"] = now.map_or(json!(0), |r| r["about"]["changed"].clone());
        }
        (q.number, numbers) = (numbers, numbers + 1);
    }
    let (mut again, mut happened, mut ready) = (false, false, false);
    let mut last = Instant::now();
    while !over.load(Ordering::Relaxed) {
        let mut wait = Duration::from_millis(500);
        while let Ok(news) = told.recv_timeout(wait) {
            // An answer that counts is taken in at once. A sign that something happened can wait.
            wait = Duration::ZERO;
            match news {
                News::Open => {
                    all.iter_mut().for_each(|q| q.kept = false);
                    again = true;
                }
                News::Happened => happened = true,
                News::Read(v) => {
                    c.times.count("server sends an answer again");
                    if let Some(q) = all.iter_mut().find(|q| q.number == v.number) {
                        q.kept = !q.together && v.current.is_some();
                        again |= !q.kept;
                    }
                }
            }
        }
        // What the server does not keep current is asked for twice a second at most.
        if happened && last.elapsed() > Duration::from_millis(500) {
            (again, happened, last) = (true, false, Instant::now());
        }
        if !std::mem::take(&mut again) {
            continue;
        }
        let start = Instant::now();
        let shows = all.iter().map(|q| q.number.to_string()).collect::<Vec<_>>().join(",");
        for q in all.iter_mut().filter(|q| !q.kept) {
            read.fetch_add(1, Ordering::Relaxed);
            let begun = Instant::now();
            let Some(got) = c.ask_as(q.op, &q.input, Some((&name, q.number, &shows))) else { continue };
            c.times.note("a page reads", begun.elapsed().as_secs_f64() * 1000.0);
            q.kept = got["current"].is_u64();
            if q.op == "chat.changes" {
                let now = millis();
                let texts = got["output"]["messages"].as_array().into_iter().flatten();
                for at in texts.filter_map(|m| m["text"].as_str()?.strip_prefix("at:")?.parse::<u64>().ok()) {
                    c.times.note("message is on others' pages", now.saturating_sub(at) as f64);
                }
                let changed = &got["output"]["about"]["changed"];
                if q.input["after"] != *changed {
                    // Asked anew from here, which is another question.
                    q.input["after"] = changed.clone();
                    (q.number, numbers, q.kept) = (numbers, numbers + 1, false);
                    again = true;
                }
            }
        }
        if !std::mem::replace(&mut ready, true) {
            open.fetch_add(1, Ordering::Relaxed);
        }
        if !again {
            std::thread::sleep(Duration::from_millis(30).saturating_sub(start.elapsed()));
        }
    }
}
#[derive(serde::Deserialize)]
struct Numbered {
    number: usize,
    current: Option<u64>,
}
enum News {
    Open,
    Happened,
    Read(Numbered),
}

pub fn measure(p: &Plan) {
    let times = Arc::new(Times::default());
    let caller = |server: usize, token: String| Caller {
        agent: agent(),
        server: &p.servers[server % p.servers.len()],
        token,
        times: &times,
        turn: AtomicUsize::new(0),
    };
    let owner = caller(0, secret("person", 0));
    let ids = |v: Option<Value>| -> Vec<String> {
        let v = v.expect("the server answers");
        let mut all = v["items"].as_array().unwrap().clone();
        // Channels are called after their number, which says which team is in them.
        all.sort_by_key(|i| i["name"].as_str().and_then(|n| n.rsplit('-').next()?.parse::<usize>().ok()));
        all.iter().map(|i| i["id"].as_str().unwrap().to_owned()).collect()
    };
    let world = World {
        channels: {
            let (mut all, mut after) = (Vec::new(), Value::Null);
            loop {
                let page = owner.ask("chat.channels", &json!({ "after": after })).expect("the server answers");
                all.extend(page["items"].as_array().unwrap().clone());
                after = page["next"].clone();
                if after.is_null() {
                    break ids(Some(json!({ "items": all })));
                }
            }
        },
        tickets: (0..TEAMS).flat_map(|t| ids(owner.ask("tickets.list", &json!({ "team": format!("t{t}") })))).collect(),
    };
    assert!(world.channels.len() >= TEAMS, "Fill it with at least {TEAMS} channels, one for each team.");
    let (over, next, read) = (AtomicBool::new(false), AtomicUsize::new(0), AtomicUsize::new(0));
    let open = AtomicUsize::new(0);
    std::thread::scope(|s| {
        let small = || std::thread::Builder::new().stack_size(512 << 10);
        for n in 0..p.pages {
            let c = caller(n, secret("person", n % PEOPLE));
            let (world, over, read, open) = (&world, &over, &read, &open);
            small().spawn_scoped(s, move || page(&c, world, n, over, read, open)).unwrap();
        }
        // They come one after another in life too, and not a thousand in the same moment.
        let begun = Instant::now();
        while open.load(Ordering::Relaxed) < p.pages && begun.elapsed() < Duration::from_secs(120) {
            std::thread::sleep(Duration::from_millis(50));
        }
        println!("{} pages open after {:.0} s", open.load(Ordering::Relaxed), begun.elapsed().as_secs_f64());
        let start = Instant::now();
        let each = Duration::from_secs(1) / u32::try_from(p.rate.max(1)).unwrap();
        for w in 0..if p.rate == 0 { 0 } else { 1000 } {
            let mut c = caller(w, String::new());
            let (world, over, next, times) = (&world, &over, &next, &times);
            small()
                .spawn_scoped(s, move || {
                    while !over.load(Ordering::Relaxed) {
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        let due = each * u32::try_from(n).unwrap();
                        std::thread::sleep(due.saturating_sub(start.elapsed()));
                        // Half are agents, of whom there are more.
                        let agent = n.is_multiple_of(2);
                        let who = n * 17 % if agent { AGENTS } else { PEOPLE };
                        c.token = secret(if agent { "agent" } else { "person" }, who);
                        let (what, _) = action(&c, world, n, who, agent);
                        // From when it was due, so that a server that falls behind can not hide it.
                        times.note(what, (start.elapsed().saturating_sub(due)).as_secs_f64() * 1000.0);
                    }
                })
                .unwrap();
        }
        std::thread::sleep(WARM);
        times.on.store(true, Ordering::Relaxed);
        let before = (next.load(Ordering::Relaxed), read.load(Ordering::Relaxed));
        std::thread::sleep(Duration::from_secs(p.seconds as u64));
        times.on.store(false, Ordering::Relaxed);
        over.store(true, Ordering::Relaxed);
        println!(
            "{} pages, {} asked a second, and {} read again by pages",
            p.pages,
            (next.load(Ordering::Relaxed) - before.0) / p.seconds,
            (read.load(Ordering::Relaxed) - before.1) / p.seconds
        );
        times.print();
        // Pages only listen, and would do so for good.
        std::process::exit(0);
    });
}
