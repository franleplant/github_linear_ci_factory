//! What someone chose to get by email and in the summary (NAV-4, NAV-13), up to the mailbox, and by
//! alerts while Plumbline is closed (NAV-17), up to the push service.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use access::account::model::Account;
use files::store::Files;
use identity::base64url;
use inbox::Notice;
use inbox::model::{Kind, Why};
use kernel::op::ACCOUNTS;
use kernel::store::MemStore;
use kernel::tx::Happened;
use kernel::{Actor, Engine, Event, Member, Scope, Tx};
use p256::ecdh::diffie_hellman;
use p256::elliptic_curve::sec1::ToSec1Point;
use p256::{PublicKey, SecretKey};
use ring::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::hkdf::{HKDF_SHA256, KeyType, Salt};
use serde_json::{Value, json};
use server::front::Front;
use server::mail::{self, Post};
use server::now;
use server::outgoing::Sender as Outgoing;
use server::push::{self, Key};
use sim::world;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

const MINUTE: u64 = 60_000;
const DAY: u64 = 24 * 60 * MINUTE;

/// Carries out what waits at a moment, and returns the letters in the folder, oldest first.
fn letters(engine: &Engine, at: u64, folder: &Path) -> Vec<(String, String, String)> {
    let post = Post::new(None, None, folder.to_str()).unwrap();
    while world::follow(engine, "r", at).unwrap() {}
    for kind in engine.registry().timers.keys() {
        while engine.ring("r", kind, at).unwrap() {}
    }
    while mail::work_at(engine, "r", &post, &|| at).unwrap() {}
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    let read = |f: std::path::PathBuf| {
        let v: Value = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        let part = |k: &str| v[k].as_str().unwrap().to_owned();
        (part("to"), part("subject"), part("body"))
    };
    files.into_iter().map(read).collect()
}

struct Org {
    engine: Engine,
    folder: std::path::PathBuf,
    start: u64,
    boss: Actor,
    ana: Actor,
}
impl Org {
    /// With Ana, who has a mailbox.
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("notice-mail-{name}-{}", std::process::id()));
        let front = Front::new("https://plumbline.example", &[[7; 32]]).unwrap();
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory()).with(front);
        // Always at ten, because the summary comes at eight.
        let start = now() / DAY * DAY + 10 * 60 * MINUTE;
        let boss = Actor::member(&world::found(&engine, "r").owner, "web");
        let mut o = Org { engine, folder, start, ana: boss.clone(), boss };
        let added = o.ask(&o.boss, start, "access.add_member", json!({ "name": "Ana", "kind": "person" }));
        o.ana = Actor::member(added["id"].as_str().unwrap(), "web");
        let to = json!({ "place": "team:core", "to": { "member": o.ana.member }, "level": "read" });
        o.ask(&o.boss, start, "access.give", to);
        let account = json!({ "id": "ana", "emails": ["ana@example.com", "old@example.com"], "created": start });
        let account: Account = serde_json::from_value(account).unwrap();
        o.engine.system(ACCOUNTS, "test", start, move |tx| tx.put(&account).map(|()| Value::Null)).unwrap();
        let id = o.ana.member.clone();
        let join = move |tx: &mut kernel::Tx| {
            let m = tx.get::<Member>(&id)?.unwrap();
            tx.put(&Member { account: Some("ana".into()), ..m }).map(|()| Value::Null)
        };
        o.engine.system("r", "test", start, join).unwrap();
        o
    }
    fn ask(&self, who: &Actor, at: u64, op: &str, input: Value) -> Value {
        world::ask(&self.engine, "r", who, op, input, None, at).unwrap_or_else(|e| panic!("{op}: {e:?}")).output
    }
    fn letters(&self, after: u64) -> Vec<(String, String, String)> {
        letters(&self.engine, self.start + after, &self.folder)
    }
}

/// CHAT-11: nothing calls them before then. It is in their inbox all the same.
#[test]
fn an_email_about_a_message_waits_until_its_reader_wants_to_be_disturbed() {
    let o = Org::new("quiet");
    let ways = json!({ "app": true, "browser": true, "email": true, "summary": false });
    let routes: Vec<Value> =
        ["request", "mention"].iter().map(|k| json!({ "kind": k, "source": "person", "routes": ways })).collect();
    o.ask(&o.ana, o.start, "inbox.choose", json!({ "routes": routes }));
    o.ask(&o.ana, o.start, "chat.set_quiet", json!({ "do_not_disturb_until": o.start + 8 * 60 * MINUTE }));
    let new = json!({ "name": "night-shift", "members": [o.ana.member] });
    let channel = o.ask(&o.boss, o.start, "chat.create_channel", new)["id"].as_str().unwrap().to_owned();
    let text = format!("@member:{} the door sticks", o.ana.member);
    o.ask(&o.boss, o.start, "chat.post", json!({ "conversation": format!("channel:{channel}"), "text": text }));

    assert_eq!(o.letters(30 * MINUTE), []);
    let at = o.start + 30 * MINUTE;
    let arrived = o.ask(&o.ana, at, "inbox.arrived", json!({}));
    assert!(!arrived.to_string().contains("mentioned"), "{arrived}");
    assert_eq!(o.ask(&o.ana, at, "inbox.count", json!({}))["open"], 1);
    // What does not have to wait is not held back with it.
    let t = json!({ "team": "core", "title": "Fix the door", "assignee": o.ana.member });
    o.ask(&o.boss, at, "tickets.create", t);
    assert_eq!(o.letters(30 * MINUTE), []);
    let got = o.letters(60 * MINUTE);
    assert!(got.len() == 1 && got[0].1 == "Fix the door" && !got[0].2.contains("mentioned"), "{got:?}");
    let got = o.letters(8 * 60 * MINUTE + 5 * MINUTE);
    assert!(got.len() == 2 && got[1].1 == "night-shift" && got[1].2.contains("mentioned"), "{got:?}");
    assert_eq!(o.letters(20 * 60 * MINUTE).len(), 2, "sent once");
    std::fs::remove_dir_all(&o.folder).unwrap();
}

#[test]
fn email_and_the_daily_summary_reach_the_mailbox_of_whoever_chose_them() {
    let o = Org::new("daily");
    let (start, boss, ana) = (o.start, &o.boss, &o.ana);
    let ways = json!({ "app": true, "browser": false, "email": true, "summary": true });
    let routes = json!([{ "kind": "request", "source": "person", "routes": ways }]);
    o.ask(ana, start, "inbox.choose", json!({ "routes": routes }));
    let give = |title: &str| {
        let t = json!({ "team": "core", "title": title, "assignee": ana.member, "unrelated": true });
        o.ask(boss, start, "tickets.create", t)["id"].as_str().unwrap().to_owned()
    };
    let (door, lamp, gone) = (give("The door sticks"), give("The lamp flickers"), give("Not hers after all"));

    assert_eq!(o.letters(0), [], "a moment is left for more to happen");
    o.ask(boss, start, "tickets.update", json!({ "ticket": gone, "assignee": boss.member }));
    let got = o.letters(30 * MINUTE);
    assert_eq!(got.len(), 1, "{got:?}");
    let (to, subject, body) = &got[0];
    assert_eq!(to, "ana@example.com");
    assert_eq!(subject, "The lamp flickers and 1 more");
    for t in [&door, &lamp] {
        assert!(body.contains(&format!("https://plumbline.example/r/at/ticket:{t}")), "{body}");
    }
    assert!(!body.contains("Not hers") && body.contains("https://plumbline.example/r/inbox/settings"), "{body}");

    // The summary comes once, a day later at the most.
    let got = o.letters(25 * 60 * MINUTE);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got[1].1 == "Your day in r: 2 things wait for you" && got[1].2.contains("The door sticks"), "{got:?}");
    assert_eq!(o.letters(47 * 60 * MINUTE).len(), 2, "sent once");
    std::fs::remove_dir_all(&o.folder).unwrap();
}

/// NAV-14: the same question from several calls its reader once, until it is answered.
#[test]
fn a_question_that_several_ask_is_mailed_once() {
    let o = Org::new("same");
    let ask = |who: usize, at: u64, question: &str| {
        let bot =
            o.ask(&o.boss, o.start, "access.add_member", json!({ "name": format!("Bot {who}"), "kind": "agent" }));
        let bot = Actor::member(bot["id"].as_str().unwrap(), "agent");
        let to = json!({ "place": "team:core", "to": { "member": bot.member }, "level": "write" });
        o.ask(&o.boss, o.start, "access.give", to);
        let t = json!({ "team": "core", "title": format!("Part {who}"), "unrelated": true });
        let t = o.ask(&o.boss, o.start, "tickets.create", t)["id"].as_str().unwrap().to_owned();
        let options = json!([{ "label": "Yes" }, { "label": "No" }]);
        let conversation = format!("ticket:{t}");
        let input =
            json!({ "conversation": conversation, "question": question, "options": options, "ask": [o.ana.member] });
        o.ask(&bot, o.start + at, "decisions.ask", input)["id"].clone()
    };
    // An email leaves a few minutes after the inbox has it.
    let letters = |at: u64| {
        o.letters(at);
        o.letters(at + 5 * MINUTE)
    };
    let first = ask(1, 0, "May we pay?");
    let second = ask(2, MINUTE, "May we pay?");
    let got = letters(2 * MINUTE);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].1 == "May we pay?" && got[0].2.contains("- 1 more asks the same."), "{got:?}");
    let third = ask(3, 20 * MINUTE, "may we  pay?");
    assert_eq!(letters(21 * MINUTE).len(), 1, "they were called to it already");
    ask(4, 30 * MINUTE, "May we stop?");
    assert_eq!(letters(31 * MINUTE).len(), 2, "another question");
    // Once all are answered, whoever asks again is heard again.
    let all = json!({ "decisions": [first, second, third], "option": 0 });
    o.ask(&o.ana, o.start + 40 * MINUTE, "decisions.answer_together", all);
    assert_eq!(letters(41 * MINUTE).len(), 2);
    ask(5, 50 * MINUTE, "May we pay?");
    assert_eq!(letters(51 * MINUTE).len(), 3);
    std::fs::remove_dir_all(&o.folder).unwrap();
}

/// NAV-13: the screen that tells what happened without them, as a letter.
#[test]
fn what_happened_without_someone_reaches_their_mailbox_every_day_or_every_monday() {
    let o = Org::new("away");
    let choose = |at: u64, weekly: bool, away: bool| {
        let summary = json!({ "hour": 8, "zone": "UTC", "weekly": weekly, "away": away });
        o.ask(&o.ana, o.start + at, "inbox.choose", json!({ "summary": summary }))
    };
    let ways = json!({ "app": true, "browser": false, "email": false, "summary": false });
    let routes = json!([{ "kind": "request", "source": "person", "routes": ways }]);
    o.ask(&o.ana, o.start, "inbox.choose", json!({ "routes": routes }));
    let next = choose(0, false, true)["next_summary"].as_u64().unwrap();
    assert!(next > o.start && next <= o.start + DAY, "it comes although nothing waits for it");
    assert_eq!(o.letters(DAY), [], "nothing happened");

    let t = json!({ "team": "core", "title": "Ask Ana\nabout it", "assignee": o.ana.member });
    let t = o.ask(&o.boss, o.start + DAY, "tickets.create", t)["id"].as_str().unwrap().to_owned();
    let got = o.letters(2 * DAY);
    assert_eq!(got.len(), 1, "{got:?}");
    let (to, subject, body) = &got[0];
    assert_eq!((to.as_str(), subject.as_str()), ("ana@example.com", "Your day in r: 1 thing waits for you"));
    assert!(body.starts_with("Waits for you now\n- Ask Ana about it: "), "{body}");
    assert!(body.contains(&format!("https://plumbline.example/r/at/ticket:{t}")), "{body}");
    assert!(body.contains("https://plumbline.example/r/home/away") && !body.contains("What reached you"), "{body}");
    assert_eq!(o.letters(3 * DAY).len(), 2, "and the next day again");

    // Every Monday: 1970 began on a Thursday, so Mondays are 4 days after its weeks begin.
    let next = choose(3 * DAY, true, true)["next_summary"].as_u64().unwrap();
    assert_eq!((next / DAY % 7, next % DAY), (4, 8 * 60 * MINUTE));
    assert_eq!(o.letters(next - 1 - o.start).len(), 2);
    let got = o.letters(next - o.start);
    assert!(got.len() == 3 && got[2].1 == "Your week in r: 1 thing waits for you", "{got:?}");
    let after = next - o.start + 7 * DAY;
    assert_eq!((o.letters(after - 1).len(), o.letters(after).len()), (3, 4));

    assert!(choose(after, true, false)["next_summary"].is_null());
    assert_eq!(o.letters(after + 8 * DAY).len(), 4, "they no longer want it");
    std::fs::remove_dir_all(&o.folder).unwrap();
}

/// A push service with one phone. It keeps what it is sent, opened with the phone's keys.
struct Phone {
    address: String,
    key: SecretKey,
    got: Receiver<(String, Value)>,
    /// What it answers.
    status: Sender<u16>,
}
const SECRET: [u8; 16] = [9; 16];
impl Phone {
    fn new() -> Self {
        let key = SecretKey::from_slice(&[5; 32]).unwrap();
        let service = TcpListener::bind("localhost:0").unwrap();
        let address = format!("http://localhost:{}/send/ana", service.local_addr().unwrap().port());
        let ((sent, got), (status, says), own) = (channel(), channel(), key.clone());
        std::thread::spawn(move || {
            for (stream, status) in service.incoming().zip(says) {
                let mut stream = BufReader::new(stream.unwrap());
                let (mut head, mut line) = (String::new(), String::new());
                while stream.read_line(&mut line).unwrap() > 2 {
                    head += &line.to_lowercase();
                    line.clear();
                }
                let long = head.split("content-length: ").nth(1).unwrap().lines().next().unwrap().trim();
                let mut body = vec![0; long.parse().unwrap()];
                stream.read_exact(&mut body).unwrap();
                let answer = format!("HTTP/1.1 {status} X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
                // Kept before it answers, since a test looks as soon as there is an answer.
                sent.send((head, opened(&own, &body))).unwrap();
                stream.get_mut().write_all(answer.as_bytes()).unwrap();
            }
        });
        Phone { address, key, got, status }
    }
    fn added(&self) -> Value {
        let key = base64url(self.key.public_key().to_sec1_point(false).as_bytes());
        json!({ "name": "Phone", "address": self.address, "key": key, "secret": base64url(&SECRET) })
    }
}
/// Opens a sealed alert as a browser does (RFC 8291).
fn opened(own: &SecretKey, body: &[u8]) -> Value {
    struct Long(usize);
    impl KeyType for Long {
        fn len(&self) -> usize {
            self.0
        }
    }
    let derive = |salt: &[u8], secret: &[u8], info: &[u8], long: usize| {
        let mut out = vec![0; long];
        Salt::new(HKDF_SHA256, salt).extract(secret).expand(&[info], Long(long)).unwrap().fill(&mut out).unwrap();
        out
    };
    let (salt, theirs, sealed) = (&body[..16], &body[21..86], &body[86..]);
    let point = PublicKey::from_sec1_bytes(theirs).unwrap();
    let shared = diffie_hellman(own.to_nonzero_scalar(), point.as_affine());
    let mine = own.public_key().to_sec1_point(false);
    let info = [b"WebPush: info\0", mine.as_bytes(), theirs].concat();
    let first = derive(&SECRET, shared.raw_secret_bytes(), &info, 32);
    let key = derive(salt, &first, b"Content-Encoding: aes128gcm\0", 16);
    let nonce = derive(salt, &first, b"Content-Encoding: nonce\0", 12);
    let mut text = sealed.to_vec();
    let key = LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &key).unwrap());
    let nonce = Nonce::try_assume_unique_for_key(&nonce).unwrap();
    let text = key.open_in_place(nonce, Aad::empty(), &mut text).unwrap();
    serde_json::from_slice(text.strip_suffix(&[2]).unwrap()).unwrap()
}

#[test]
fn a_phone_is_alerted_of_what_its_owner_chose_and_can_answer_from_there() {
    let key = Key::new(&[[7; 32]]).unwrap();
    let mut o = Org::new("alerts");
    o.engine = o.engine.with(key.public()).with(key);
    // An alert is no news after ten minutes.
    let at = now();
    let (phone, by) = (Phone::new(), Outgoing::new(true));
    let send = || {
        while world::follow(&o.engine, "r", at).unwrap() {}
        while push::next(&o.engine, "r", &by, &|| at + MINUTE).unwrap() {}
    };
    let ways = |browser: bool| json!({ "app": true, "browser": browser, "email": false, "summary": false });
    let routes: Vec<Value> = ["request", "decision"]
        .iter()
        .map(|k| json!({ "kind": k, "source": "person", "routes": ways(true) }))
        .collect();
    o.ask(&o.ana, at, "inbox.choose", json!({ "routes": routes }));
    let all = o.ask(&o.ana, at, "inbox.add_device", phone.added());
    assert!(all["items"][0]["name"] == "Phone" && all["public_key"].as_str().unwrap().len() == 87, "{all}");
    assert!(!all.to_string().contains("/send/ana"), "its address is a secret");

    let give = |title: &str| {
        let t = json!({ "team": "core", "title": title, "assignee": o.ana.member, "unrelated": true });
        o.ask(&o.boss, at, "tickets.create", t)["id"].as_str().unwrap().to_owned()
    };
    // First a test, and then alerts that hide what they are about until she wants to see that.
    let device = all["items"][0]["id"].clone();
    phone.status.send(201).unwrap();
    assert_eq!(o.ask(&o.ana, at, "inbox.test_alert", json!({ "device": device }))["name"], "Phone");
    send();
    assert_eq!(phone.got.try_recv().unwrap().1["what"], "Alerts from Plumbline arrive here.");
    phone.status.send(201).unwrap();
    give("Hidden from the bus");
    send();
    let alert = phone.got.try_recv().unwrap().1;
    assert!(!alert.to_string().contains("bus") && alert["title"].is_string(), "{alert}");
    o.ask(&o.ana, at, "inbox.show_in_alerts", json!({ "device": device, "whole": true }));

    phone.status.send(201).unwrap();
    let door = give("The door sticks");
    send();
    let (head, alert) = phone.got.try_recv().unwrap();
    assert!(head.starts_with("post /send/ana ") && head.contains("authorization: vapid t="), "{head}");
    assert!(head.contains("urgency: high") && !head.contains("door"), "{head}");
    assert_eq!((&alert["org"], &alert["title"]), (&json!("r"), &json!("The door sticks")));
    assert_eq!((&alert["about"], &alert["answers"]), (&json!(format!("ticket:{door}")), &json!([])));

    // A decision with two options is answered from there, one with three is opened.
    for options in [2, 3] {
        phone.status.send(201).unwrap();
        let options: Vec<Value> = ["Yes", "No", "Later"][..options].iter().map(|l| json!({ "label": l })).collect();
        let d = json!({ "conversation": format!("ticket:{door}"), "question": format!("Oil it {}?", options.len()), "options": options, "ask": [o.ana.member] });
        let d = o.ask(&o.boss, at, "decisions.ask", d)["id"].as_str().unwrap().to_owned();
        send();
        let answers = phone.got.try_recv().unwrap().1["answers"].clone();
        if options.len() == 3 {
            assert_eq!(answers, json!([]));
            continue;
        }
        assert_eq!((&answers[0]["label"], &answers[1]["label"]), (&json!("Yes"), &json!("No")));
        o.ask(&o.ana, at, answers[0]["op"].as_str().unwrap(), answers[0]["input"].clone());
        assert_eq!(o.ask(&o.ana, at, "decisions.get", json!({ "decision": d }))["decision"]["chosen"], 0);
    }

    // Told for two reasons, it rings once.
    phone.status.send(201).unwrap();
    let (about, to, boss) = (format!("ticket:{door}"), o.ana.member.clone(), o.boss.clone());
    let twice = move |tx: &mut Tx| {
        let place = Scope("team:core".into());
        let event = Event {
            kind: "ticket.updated".into(),
            subject: about.clone(),
            scope: place.clone(),
            data: json!({}),
            untrusted: false,
            audited: false,
        };
        let h = Happened { seq: tx.seq(), at, actor: boss, event };
        let what = "Oil it soon.".to_owned();
        let n = Notice { about, place, what, kind: Kind::Request, waits_for: None };
        inbox::tell(tx, &h, &to, Why::Yours, &n)?;
        inbox::tell(tx, &h, &to, Why::Manages, &n)?;
        Ok(json!(null))
    };
    o.engine.system("r", "inbox", at, twice).unwrap();
    send();
    assert_eq!(phone.got.try_recv().unwrap().1["title"], "The door sticks");
    assert!(phone.got.try_recv().is_err(), "it rang twice");

    // What is taken back before it is sent is not sent.
    let gone = give("Not hers after all");
    while world::follow(&o.engine, "r", at).unwrap() {}
    o.ask(&o.boss, at, "tickets.update", json!({ "ticket": gone, "assignee": o.boss.member }));
    send();
    assert!(phone.got.try_recv().is_err());

    // The browser is gone, and is not sent anything more.
    phone.status.send(410).unwrap();
    give("The lamp flickers");
    send();
    assert_eq!(phone.got.try_recv().unwrap().1["title"], "The lamp flickers");
    assert_eq!(o.ask(&o.ana, at, "inbox.devices", json!({}))["items"], json!([]));
    give("The floor creaks");
    send();
    assert!(phone.got.try_recv().is_err());
    std::fs::remove_dir_all(&o.folder).ok();
}
