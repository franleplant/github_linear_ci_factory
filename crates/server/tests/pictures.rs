//! Agents can read a recording: what happens in it and what it looks like, as pictures (MCP-13).
//! With the real ffmpeg, which also makes the recording.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

mod common;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use common::{How, NEW, OLD, Side, Way};
use serde_json::{Value, json};
use server::pictures::Camera;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let at = std::env::temp_dir().join(format!("recordings-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&at).unwrap();
        Folder(at)
    }
    fn ffmpeg(&self, args: &str) -> Vec<u8> {
        let mut c = Command::new("ffmpeg");
        c.args(["-nostdin", "-v", "error", "-y"]).args(args.split(' '));
        let out = c.current_dir(&self.0).output().expect("ffmpeg, which `nix develop` has");
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        out.stdout
    }
    /// Two seconds of red, then green, then blue.
    fn film(&self, name: &str, codec: &str) -> Vec<u8> {
        let color = |c: &str| format!("-f lavfi -i color=c={c}:s=320x240:r=10:d=2");
        let inputs = ["red", "lime", "blue"].map(color).join(" ");
        self.ffmpeg(&format!("{inputs} -filter_complex concat=n=3:v=1 -c:v {codec} -pix_fmt yuv420p {name}"));
        std::fs::read(self.0.join(name)).unwrap()
    }
    /// Which of red, green and blue a picture mostly is.
    fn color(&self, picture: &str) -> &'static str {
        std::fs::write(self.0.join("shown.jpg"), STANDARD.decode(picture).unwrap()).unwrap();
        let dot = self.ffmpeg("-i shown.jpg -vf scale=1:1 -f rawvideo -pix_fmt rgb24 -");
        let most = dot.iter().max().unwrap();
        ["red", "green", "blue"][dot.iter().position(|c| c == most).unwrap()]
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A version of a repository, to hand in evidence for.
async fn version(s: &Side) -> Value {
    must(s, "code.create", json!({ "name": "shop", "visibility": "private" })).await;
    let changes = json!([{ "do": "add", "path": "a.txt", "text": "a\n" }]);
    must(s, "code.edit", json!({ "repo": "shop", "message": "Begin", "changes": changes })).await["commit"].clone()
}
async fn must(s: &Side, op: &str, input: Value) -> Value {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let key = format!("k{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let how = How { key: Some(key), ..Default::default() };
    s.ask(Way::Api, "owner", op, &input, &how).await.unwrap_or_else(|e| panic!("{op}: {e}"))
}
/// Hands in a recording and returns what names it.
async fn hand_in(s: &Side, commit: &Value, kind: &str, file: &str, bytes: &[u8], captions: Value) -> String {
    let recording = json!({ "scene": "colors", "file": file, "length": 6000, "captions": captions,
        "account": "Red, then green, then blue.", "chapters": [{ "at": 0, "text": "All of it" }] });
    let result = json!({ "name": "colors change", "kind": kind, "ended": "passed", "recording": recording });
    let said = json!({ "evidence": 1, "tool": "film", "results": [result] }).to_string();
    let mut files = Vec::new();
    for (name, bytes) in [("film.json", said.as_bytes()), (file, bytes)] {
        files.push(must(s, "files.put", json!({ "name": name, "base64": STANDARD.encode(bytes) })).await["id"].clone());
    }
    let input = json!({ "repo": "shop", "commit": commit, "format": "evidence", "files": files });
    format!("{}.0", must(s, "evidence.submit", input).await["id"].as_str().unwrap())
}
/// What an agent gets: the answer as data, and the pictures it can see.
async fn read(s: &Side, version: &str, evidence: &str) -> (Value, Vec<String>) {
    let call = json!({ "name": "evidence_pictures", "arguments": { "evidence": evidence } });
    let r = s.mcp("owner", version, "tools/call", call).await["result"].take();
    assert_eq!(r["isError"], false, "{r}");
    let shown = r["content"].as_array().unwrap().iter().filter(|c| c["type"] == "image");
    let shown = shown.inspect(|c| assert_eq!(c["mimeType"], "image/jpeg"));
    let shown = shown.map(|c| c["data"].as_str().unwrap().to_owned()).collect();
    (r["structuredContent"].clone(), shown)
}
fn captions() -> Value {
    json!([{ "at": 0, "text": "It is red" }, { "at": 2000, "text": "It turns green" }, { "at": 4000, "text": "It turns blue" }])
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_sees_what_happens_in_a_recording() {
    let f = Folder::new("seen");
    let s = Side::new().await;
    let commit = version(&s).await;
    for (name, codec) in [("film.mp4", "libx264"), ("film.webm", "libvpx")] {
        let e = hand_in(&s, &commit, "video", name, &f.film(name, codec), captions()).await;
        let (before, none) = read(&s, NEW, &e).await;
        assert!(none.is_empty() && before["missing"].as_str().unwrap().contains("being taken"), "{before}");
        assert_eq!(before["steps"][1]["text"], "It turns green", "what happens is there before the pictures are");

        let camera = Camera::new(None);
        assert!(camera.work(&s.engine, "r").unwrap());
        assert!(!camera.work(&s.engine, "r").unwrap(), "each is taken once");
        for version in [NEW, OLD] {
            let (said, pictures) = read(&s, version, &e).await;
            assert_eq!(said["missing"], Value::Null, "{said}");
            assert_eq!(said["steps"][1]["chapter"], "All of it");
            let colors: Vec<_> = pictures.iter().map(|p| f.color(p)).collect();
            assert_eq!(colors, ["red", "green", "blue"], "{name}: each at the end of its step");
            assert!(said["steps"][0]["picture"]["base64"].is_null(), "not a second time as letters");
        }
        // A program that is not a model gets the same as data.
        let said = must(&s, "evidence.pictures", json!({ "evidence": e, "from": 2 })).await;
        assert_eq!(said["steps"].as_array().unwrap().len(), 1);
        assert_eq!(f.color(said["steps"][0]["picture"]["base64"].as_str().unwrap()), "blue");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_screenshot_is_seen_too_and_other_evidence_says_where_to_look() {
    let f = Folder::new("still");
    let s = Side::new().await;
    let commit = version(&s).await;
    f.ffmpeg("-f lavfi -i color=c=lime:s=64x64 -frames:v 1 still.jpg");
    let bytes = std::fs::read(f.0.join("still.jpg")).unwrap();
    let e = hand_in(&s, &commit, "screenshot", "still.jpg", &bytes, json!([])).await;
    let (_, pictures) = read(&s, NEW, &e).await;
    assert_eq!(pictures.iter().map(|p| f.color(p)).collect::<Vec<_>>(), ["green"]);

    // The same for any small file that is a picture.
    let file = must(&s, "files.put", json!({ "name": "still.jpg", "base64": STANDARD.encode(&bytes) })).await;
    let call = json!({ "name": "files_get", "arguments": { "file": file["id"] } });
    let r = s.mcp("owner", NEW, "tools/call", call).await;
    assert_eq!(r["result"]["content"][1]["data"], STANDARD.encode(&bytes), "{r}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recording_that_cannot_be_read_says_so_and_is_still_told_in_words() {
    let f = Folder::new("bad");
    let s = Side::new().await;
    let commit = version(&s).await;
    f.film("secret.mp4", "libx264");
    // Begins like a video, and is a list that tells ffmpeg to open another file.
    let other = f.0.join("secret.mp4");
    let list = format!(
        "\0\0\0\x18ftypmp42\n#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXTINF:6,\nfile://{}\n#EXT-X-ENDLIST\n",
        other.display()
    );
    let mut torn = f.film("torn.mp4", "libx264");
    torn.truncate(torn.len() / 3);
    for bytes in [list.into_bytes(), torn] {
        let e = hand_in(&s, &commit, "video", "film.mp4", &bytes, captions()).await;
        assert!(Camera::new(None).work(&s.engine, "r").unwrap());
        let (said, pictures) = read(&s, NEW, &e).await;
        assert!(pictures.is_empty());
        assert!(said["missing"].as_str().unwrap().contains("may be damaged"), "{said}");
        assert_eq!(said["account"], "Red, then green, then blue.");
    }
    for (program, why) in [("off", "takes no pictures"), ("/no/such/program", "could not start ffmpeg")] {
        let e = hand_in(&s, &commit, "video", "film.mp4", &f.film("film.mp4", "libx264"), captions()).await;
        assert!(Camera::new(Some(program)).work(&s.engine, "r").unwrap());
        let (said, _) = read(&s, NEW, &e).await;
        assert!(said["missing"].as_str().unwrap().contains(why), "{said}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_gets_results_and_a_failing_case_as_data() {
    let s = Side::new().await;
    let commit = version(&s).await;
    let change = json!({ "name": "holder", "before": "Ada", "after": "Ben" });
    let case =
        json!({ "steps": [{ "action": "Take", "changes": [change] }], "broke_at": 0, "replay": "check --seed 7" });
    let result = json!({ "name": "one holds it", "kind": "property_test", "ended": "failed", "cases": 41,
        "why": "Two held it.", "limits": ["5 steps"], "counterexample": case });
    let said = json!({ "evidence": 1, "tool": "check", "results": [result] }).to_string();
    let file = must(&s, "files.put", json!({ "name": "said.json", "base64": STANDARD.encode(said) })).await;
    let input = json!({ "repo": "shop", "commit": commit, "format": "evidence", "files": [file["id"]] });
    let e = format!("{}.0", must(&s, "evidence.submit", input).await["id"].as_str().unwrap());
    for version in [NEW, OLD] {
        let call = json!({ "name": "evidence_get", "arguments": { "evidence": e } });
        let said = s.mcp("owner", version, "tools/call", call).await["result"]["structuredContent"].take();
        let item = &said["result"];
        let short = (&item["ended"], &item["cases"], &item["limits"][0]);
        assert_eq!(short, (&json!("failed"), &json!(41), &json!("5 steps")), "{said}");
        let step = &item["counterexample"]["steps"][0];
        assert_eq!((&step["action"], &step["changes"][0]), (&json!("Take"), &change), "{said}");
    }
}
