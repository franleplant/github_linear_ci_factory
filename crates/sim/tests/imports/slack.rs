//! The export of a Slack workspace, made up from what Slack documents.

use super::*;
use std::io::Write as _;
use std::sync::Mutex;
use workflows::outside::{Answer, Ask, Fetched, Network, Outside, Unanswered};

/// Where Slack keeps files. It answers with a page to sign in on once a file is gone.
#[derive(Default)]
struct Kept {
    asked: Mutex<Vec<String>>,
}
impl Network for Kept {
    fn call(&self, ask: &Ask) -> Result<Answer, Unanswered> {
        panic!("nobody asks for {}", ask.url)
    }
    fn fetch(&self, ask: &Ask) -> Result<Fetched, Unanswered> {
        let mut asked = self.asked.lock().unwrap();
        asked.push(ask.url.clone());
        assert!(!ask.headers.contains_key("Authorization"));
        // The first try of each goes wrong.
        let tries = asked.iter().filter(|u| **u == ask.url).count();
        let body: &[u8] = if ask.url.contains("/F1/") { b"a plan" } else { b"<html>Sign in</html>" };
        let status = if tries == 1 { 503 } else { 200 };
        Ok(Fetched { status, location: None, body: Box::new(std::io::Cursor::new(body.to_vec())) })
    }
}

fn export(general: &[Value]) -> Vec<u8> {
    let user = |id: &str, name: &str, email: &str| json!({ "id": id, "name": name.to_lowercase(), "profile": { "real_name": name, "email": email } });
    let secret = |ts: &str, by: &str, text: &str| json!({ "type": "message", "user": by, "ts": ts, "text": text });
    let files = [
        (
            "users.json",
            json!([
                user("U1", "Ada", "Ada@shop.example"),
                user("U2", "Bo", "bo@shop.example"),
                user("U3", "Cy", "cy@else.example")
            ]),
        ),
        (
            "channels.json",
            json!([
                { "id": "C1", "name": "general", "created": 1_760_000_000, "creator": "U1", "is_archived": false, "members": ["U1", "U2", "U3"], "topic": { "value": "Hi <@U2>" }, "purpose": { "value": "Everything" } },
                { "id": "C2", "name": "old", "created": 1_750_000_000, "creator": "U3", "is_archived": true, "members": [], "topic": { "value": "" }, "purpose": { "value": "" } },
            ]),
        ),
        (
            "groups.json",
            json!([
                { "id": "G1", "name": "pay", "created": 1_760_000_000, "creator": "U1", "members": ["U1", "U3"] },
                { "id": "G2", "name": "strangers", "created": 1_760_000_000, "creator": "U3", "members": ["U3"] },
            ]),
        ),
        (
            "dms.json",
            json!([{ "id": "D1", "created": 1_760_000_000, "members": ["U1", "U2"] }, { "id": "D2", "created": 1_760_000_000, "members": ["U1", "U3"] }]),
        ),
        ("general/2025-10-10.json", json!(general)),
        ("pay/2025-10-10.json", json!([secret("1760090000.000100", "U1", "Between us")])),
        (
            "strangers/2025-10-10.json",
            json!([secret("1760090000.000100", "U3", "Hidden"), secret("1760090001.000100", "U3", "Hidden too")]),
        ),
        ("D1/2025-10-10.json", json!([secret("1760090000.000100", "U2", "Lunch?")])),
        ("integration_logs.json", json!([])),
    ];
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, all) in files {
        zip.start_file(format!("shop export/{name}"), zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(all.to_string().as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
fn general() -> Vec<Value> {
    let m = |ts: &str, by: &str, text: &str, more: Value| {
        let mut m = json!({ "type": "message", "user": by, "ts": ts, "text": text });
        m.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        m
    };
    let file = |id: &str, name: &str| json!({ "id": id, "name": name, "size": 6, "url_private_download": format!("https://files.slack.example/{id}/{name}?t=xoxe-secret") });
    vec![
        m("1760090000.000100", "U1", "<@U1> has joined the channel", json!({ "subtype": "channel_join" })),
        m(
            "1760090001.000200",
            "U3",
            "*Hello* <@U1> and <@U3>, see <#C2|old>",
            json!({ "thread_ts": "1760090001.000200", "reactions": [{ "name": "tada", "users": ["U1", "U2"], "count": 2 }] }),
        ),
        m("1760090002.000300", "U1", "Welcome &amp; hi", json!({ "thread_ts": "1760090001.000200" })),
        m("1760090003.000400", "U2", "", json!({ "files": [file("F1", "plan.txt"), file("F2", "gone.txt")] })),
        json!({ "type": "message", "subtype": "bot_message", "bot_id": "B1", "username": "Deploys", "ts": "1760090004.000500", "text": "", "attachments": [{ "title": "Shipped", "title_link": "https://ci.example/1", "text": "All good" }] }),
    ]
}

fn upload(o: &Org, bytes: &[u8]) -> Value {
    use base64::Engine as _;
    let base64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    o.ok("files.put", json!({ "name": "export.zip", "base64": base64 }))["id"].clone()
}
/// Members with accounts that have these addresses.
fn member(o: &Org, name: &str) -> Actor {
    let m = o.ok("access.add_member", json!({ "name": name, "kind": "person" }));
    Actor { in_person: true, ..Actor::member(m["id"].as_str().unwrap(), "web") }
}
fn channels(o: &Org, who: &Actor) -> BTreeMap<String, Value> {
    let of = |archived: bool| o.ask(who, "chat.channels", json!({ "archived": archived })).unwrap();
    let all = [of(false), of(true)];
    all.iter().flat_map(|a| list(&a["items"])).map(|c| (text(&c["name"]), c.clone())).collect()
}

/// ADM-4: channels, messages and files, and each is seen by those who saw it.
#[test]
fn channels_messages_and_files_arrive_from_slack_for_those_who_were_there() {
    let kept = Arc::new(Kept::default());
    let o = Org::with(app::engine(Arc::new(MemStore::default()), Files::memory()).with(Outside(kept.clone())));
    let (ada, bo) = (member(&o, "Ada"), member(&o, "Bo"));
    o.ok("chat.create_channel", json!({ "name": "general" }));
    let start = |bytes: &[u8]| json!({ "from": "slack", "file": upload(&o, bytes) });
    let i = o.ok("imports.start", start(&export(&general())));
    o.settle();
    let i = o.ok("imports.get", json!({ "import": i["id"] }));
    assert_eq!(
        (&i["state"], &i["counts"]["channel"]["found"], &i["counts"]["comment"]["found"]),
        (&json!("ready"), &json!(6), &json!(8)),
        "{i}"
    );
    for (key, who) in [("slack:U1", &ada), ("slack:U2", &bo)] {
        o.ok("imports.match_person", json!({ "import": i["id"], "person": key, "member": who.member }));
    }
    let i = o.write(&i["id"]);

    // There was a channel with that name.
    let all = channels(&o, &bo);
    let general = &all["general-2"];
    assert_eq!(
        (&general["purpose"], &general["topic"]),
        (&json!("Everything"), &json!(format!("Hi @member:{}", bo.member)))
    );
    assert!(all["old"]["archived"].as_bool().unwrap());
    assert!(!all.contains_key("pay"));
    let read = |who: &Actor, c: &str| o.ask(who, "chat.read", json!({ "conversation": c }));
    let id = format!("channel:{}", general["id"].as_str().unwrap());
    let talk = read(&bo, &id).unwrap();
    let texts: Vec<String> = list(&talk["messages"]).iter().map(|m| text(&m["text"])).collect();
    let hello = format!("**Hello** @member:{} and Cy, see channel:{}", ada.member, all["old"]["id"].as_str().unwrap());
    assert_eq!(texts, [hello, String::new(), "> [Shipped](https://ci.example/1)\n> All good".into()]);
    let first = &talk["messages"][0];
    assert_eq!(first["at"], 1_760_090_001_000u64);
    assert_eq!(
        (&first["reactions"][0]["emoji"], &first["reactions"][0]["names"]),
        (&json!("🎉"), &json!(["Bo", "Ada"]))
    );
    let answers = read(&bo, &format!("thread:{}", first["id"].as_str().unwrap())).unwrap();
    assert_eq!(answers["messages"][0]["text"], "Welcome & hi");

    // One file came, and the other is gone there. What opens them is kept nowhere.
    let files = list(&talk["messages"][1]["files"]);
    let file = o.ask(&bo, "files.get", json!({ "file": files[0] })).unwrap();
    assert_eq!((files.len(), &file["file"]["name"], &file["file"]["size"]), (1, &json!("plan.txt"), &json!(6)));
    let missed = o.missed(&i["id"]);
    assert!(missed.iter().any(|m| m["part"] == "gone.txt"), "{missed:?}");
    let carried = |v: &View| {
        v.as_system("a test", |v| Ok(json!(v.list::<import::model::Carried>(&(), None, usize::MAX)?.items).to_string()))
    };
    let carried = o.engine.look("r", Actor::nobody("system"), o.now.get(), carried).unwrap().0;
    assert!(carried.contains("F1") && !carried.contains("xoxe"), "{carried}");

    // Old messages are news to nobody.
    assert!(!o.ask(&bo, "chat.unread", json!({})).unwrap().to_string().contains("Shipped"));

    // What was private is seen by the members who were in it, and not by whoever imports it.
    let pay = format!("channel:{}", channels(&o, &ada)["pay"]["id"].as_str().unwrap());
    assert_eq!(read(&ada, &pay).unwrap()["messages"][0]["text"], "Between us");
    assert!(read(&bo, &pay).is_err() && read(&o.boss, &pay).is_err());
    let lunch = o.ask(&ada, "chat.open_direct", json!({ "members": [bo.member] })).unwrap();
    let lunch = format!("channel:{}", lunch["id"].as_str().unwrap());
    assert_eq!(read(&bo, &lunch).unwrap()["messages"][0]["text"], "Lunch?");
    assert!(read(&o.boss, &lunch).is_err());
    // A line for each that stays behind, and none for what was said there.
    let left: Vec<&Value> = missed.iter().filter(|m| m["why"].as_str().unwrap().contains("a member here")).collect();
    assert_eq!(left.len(), 2, "{missed:?}");
    assert_eq!(i["counts"]["comment"]["left_out"], 2);

    // A later export brings what is new, and nothing twice.
    let mut more = super::slack::general();
    more.push(json!({ "type": "message", "user": "U2", "ts": "1760090009.000100", "text": "One more" }));
    o.ok("imports.repeat", json!({ "import": i["id"], "file": upload(&o, &export(&more)) }));
    o.settle();
    let i = o.write(&i["id"]);
    assert_eq!((&i["counts"]["comment"]["made"], &i["counts"]["comment"]["changed"]), (&json!(1), &json!(0)), "{i}");
    assert_eq!(list(&read(&bo, &id).unwrap()["messages"]).len(), 4);
}
