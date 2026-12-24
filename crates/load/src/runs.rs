use crate::measure::{Caller, Times, agent, millis};
use crate::secret;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub struct Plan {
    pub servers: Vec<String>,
    /// How many runs there are at once, each with a step on a machine.
    pub runs: usize,
    /// How long each step takes. It writes some lines each second, as a test run does.
    pub seconds: usize,
    /// How many of the events that start them happen in a second.
    pub rate: usize,
}

/// How many steps a machine does at once.
const EACH: usize = 10;
/// How often the runner program says that it still works on a step, in seconds.
const RENEW: usize = 10;

/// What all machines share.
struct Work<'a> {
    seconds: usize,
    times: &'a Times,
    /// When each ticket was asked for.
    made: Mutex<BTreeMap<String, Instant>>,
    now: AtomicUsize,
    most: AtomicUsize,
    done: AtomicUsize,
}

/// One of the steps that a machine does at once.
struct Turn<'a> {
    c: Caller<'a>,
    machine: &'a str,
    /// What the machine works on, listed when it takes more, as the runner program does.
    doing: &'a Mutex<Vec<Value>>,
}
impl Turn<'_> {
    fn ask(&self, op: &str, mut input: Value) -> Option<Value> {
        input["machine"] = json!(self.machine);
        input["key"] = json!(secret("machine", 0));
        let begun = Instant::now();
        let got = self.c.ask(op, &input);
        self.c.times.note(op, begun.elapsed().as_secs_f64() * 1000.0);
        got
    }
    fn take(&self) -> Option<Value> {
        let mut doing = self.doing.lock().unwrap();
        let work = self.ask("machines.take", json!({ "doing": &*doing }))?["work"].take();
        doing.push(work.get("attempt")?.clone());
        Some(work)
    }
    fn go_on(&self, w: &Work, runs: usize) {
        while w.done.load(Ordering::Relaxed) < runs {
            if !self.ask("machines.waiting", json!({})).is_some_and(|v| v["work"] == true) {
                std::thread::sleep(Duration::from_secs(1));
            } else if let Some(work) = self.take() {
                self.work(w, &work);
            }
        }
    }
    fn work(&self, w: &Work, work: &Value) {
        let took = Instant::now();
        let ticket = work["env"]["TICKET"].as_str().unwrap().trim_start_matches("ticket:");
        let made = loop {
            // The step can be here before the answer that says the ticket's id.
            if let Some(t) = w.made.lock().unwrap().get(ticket) {
                break *t;
            }
            assert!(took.elapsed() < Duration::from_secs(30), "nobody made {ticket}");
            std::thread::sleep(Duration::from_millis(5));
        };
        w.times.note("a machine has the step", took.saturating_duration_since(made).as_secs_f64() * 1000.0);
        w.most.fetch_max(w.now.fetch_add(1, Ordering::Relaxed) + 1, Ordering::Relaxed);
        let attempt = &work["attempt"];
        for second in 0..w.seconds {
            std::thread::sleep(Duration::from_secs(second as u64).saturating_sub(took.elapsed()));
            let text = format!("test {second} of the billing service passed\n").repeat(5);
            self.ask("machines.say", json!({ "attempt": attempt, "part": second, "text": text }));
            if second % RENEW == RENEW - 1 {
                self.ask("machines.renew", json!({ "attempt": attempt }));
            }
        }
        self.ask("machines.finish", json!({ "attempt": attempt, "ok": true }));
        self.doing.lock().unwrap().retain(|a| a != attempt);
        w.now.fetch_sub(1, Ordering::Relaxed);
        w.done.fetch_add(1, Ordering::Relaxed);
    }
}

/// Attaches machines, turns on a workflow that each new ticket starts, makes tickets, and answers as
/// machines do. Only the commands are not run, so that it measures the server and not them.
pub fn measure(p: &Plan) {
    let times = Times::default();
    let caller = |n: usize, token: String| Caller {
        agent: agent(),
        server: &p.servers[n % p.servers.len()],
        token,
        times: &times,
        turn: AtomicUsize::new(0),
    };
    let owner = caller(0, secret("owner", 0));
    let must = |op: &str, input: Value| {
        owner.ask(op, &input).unwrap_or_else(|| panic!("{op}: {:?}", times.failed.lock().unwrap()))
    };
    // A team of its own, so that nothing else starts the workflow or waits for these machines.
    let team = format!("runs{}", millis());
    must("access.create_team", json!({ "handle": team, "name": "Measuring runs" }));
    let place = format!("team:{team}");
    let hash = kernel::log::sha256_hex(secret("machine", 0).as_bytes());
    let attach = |n: usize| {
        let m = must("machines.add", json!({ "place": place, "name": format!("Machine {n}"), "hash": hash }));
        m["id"].as_str().unwrap().to_owned()
    };
    let machines: Vec<String> = (0..p.runs.div_ceil(EACH)).map(attach).collect();
    let limits = format!("limits = {{ at_once = {}, per_hour = {} }}", p.runs, p.runs * 2);
    let text = format!(
        "name = 'Test'\non = [{{ event = 'ticket.created' }}]\n{limits}\n[[steps]]\nid = 'test'\nrun = 'true'\n\
         env = {{ TICKET = '{{{{ event.subject }}}}' }}\n"
    );
    let flow = must("workflows.save", json!({ "place": place, "text": text, "on": true }))["id"].take();

    let w = Work {
        seconds: p.seconds,
        times: &times,
        made: Mutex::default(),
        now: AtomicUsize::new(0),
        most: AtomicUsize::new(0),
        done: AtomicUsize::new(0),
    };
    times.on.store(true, Ordering::Relaxed);
    let start = Instant::now();
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        let small = || std::thread::Builder::new().stack_size(256 << 10);
        for (n, machine) in machines.iter().enumerate() {
            let doing: &Mutex<Vec<Value>> = Box::leak(Box::default());
            for _ in 0..EACH {
                let t = Turn { c: caller(n, String::new()), machine, doing };
                small()
                    .spawn_scoped(s, || {
                        let t = t;
                        t.go_on(&w, p.runs)
                    })
                    .unwrap();
            }
        }
        for n in 0..50 {
            let c = caller(n, secret("owner", 0));
            let (w, next, team, times) = (&w, &next, &team, &times);
            let make = move || loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                if n >= p.runs {
                    break;
                }
                let due = Duration::from_secs_f64(n as f64 / p.rate as f64);
                std::thread::sleep(due.saturating_sub(start.elapsed()));
                let got = c.ask("tickets.create", &json!({ "team": team, "title": format!("Change {n}") }));
                times.note("tickets.create", (start.elapsed() - due).as_secs_f64() * 1000.0);
                let id = got.expect("a ticket is made")["id"].as_str().unwrap().to_owned();
                w.made.lock().unwrap().insert(id, start + due);
            };
            small().spawn_scoped(s, make).unwrap();
        }
    });
    let took = start.elapsed().as_secs();
    println!("{} runs, up to {} at once, in {took} s", p.runs, w.most.load(Ordering::Relaxed));
    must("workflows.remove", json!({ "workflow": flow }));
    for m in &machines {
        must("machines.remove", json!({ "machine": m }));
    }
    times.print();
}
