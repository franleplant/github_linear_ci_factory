//! The guides are correct (QUAL-13): each example is run against the real server, and every
//! operation has one. An area added without a guide fails here.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

mod common;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use common::{OWNER, Said, Server, run};
use hmac::{Hmac, Mac};
use kernel::log::sha256_hex;
use serde_json::json;
use sha2::Sha256;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// As much of a shell as the examples use: words, quotes, `$NAME`, `NAME=$(…)`, a variable for
/// one command, and comments.
struct Shell {
    env: BTreeMap<String, String>,
    names: BTreeMap<String, String>,
    /// Shown in the guide with their names in a comment on the first line.
    files: BTreeMap<String, String>,
    made: u32,
    /// Where files and working copies are, and the folder inside it that `cd` went to.
    folder: PathBuf,
    inside: PathBuf,
    /// Milliseconds since 1970.
    now: u64,
}

impl Shell {
    fn words(&self, line: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut word: Option<String> = None;
        let mut chars = line.chars().peekable();
        let mut quote = None;
        while let Some(c) = chars.next() {
            match (quote, c) {
                (None, ' ') => words.extend(word.take()),
                (None, '#') if word.is_none() => break,
                (None, '\'' | '"') => {
                    quote = Some(c);
                    word.get_or_insert_default();
                }
                (Some(q), c) if c == q => quote = None,
                (Some('"') | None, '\\') => word.get_or_insert_default().extend(chars.next()),
                (Some('"') | None, '$') => {
                    let mut name = String::new();
                    while let Some(n) = chars.next_if(|n| n.is_ascii_alphanumeric() || *n == '_') {
                        name.push(n);
                    }
                    let value = self.names.get(&name).unwrap_or_else(|| panic!("${name} is not set in: {line}"));
                    word.get_or_insert_default().push_str(value);
                }
                (_, c) => word.get_or_insert_default().push(c),
            }
        }
        assert!(quote.is_none(), "a quote is not closed in: {line}");
        words.extend(word);
        words
    }

    /// Runs one line. Also gives the operation it was for.
    fn line(&mut self, line: &str) -> (Said, String) {
        let mut line = line.trim();
        let mut keep = None;
        if let Some((name, rest)) = line.split_once("=$(") {
            keep = Some(name.to_owned());
            line = rest.strip_suffix(')').unwrap_or_else(|| panic!("no closing bracket: {rest}"));
        }
        let (mut said, mut op) = (Said { code: 0, out: String::new(), err: String::new() }, String::new());
        for part in line.split(" | ") {
            assert_eq!(said.code, 0, "{line}\n{}", said.err);
            (said, op) = self.command(part, &said.out);
        }
        if let Some(name) = keep {
            self.names.insert(name, said.out.trim_end().to_owned());
        }
        (said, op)
    }

    fn command<'a>(&'a mut self, line: &str, mut input: &'a str) -> (Said, String) {
        let mut env = self.env.clone();
        let mut words = self.words(line);
        while let Some((name, value)) = words[0].split_once('=') {
            // With no program after it, it is for the lines that follow.
            if words.len() == 1 {
                self.names.insert(name.into(), value.into());
                return (Said { code: 0, out: String::new(), err: String::new() }, String::new());
            }
            env.insert(name.into(), value.into());
            words.remove(0);
        }
        let program = words.remove(0);
        if program != "plumbline" {
            let said = match program.as_str() {
                "git" => self.git(&words),
                _ => Said { code: 0, out: self.other(&program, &words, input), err: String::new() },
            };
            return (said, String::new());
        }
        if let Some(at) = words.iter().position(|w| w == "<") {
            input = self.files.get(&words[at + 1]).unwrap_or_else(|| panic!("the guide does not show {line}"));
            words.truncate(at);
        }
        env.insert("PLUMBLINE_FOLDER".into(), self.folder.join(&self.inside).display().to_string());
        let into = words.iter().position(|w| w == ">").map(|at| {
            let to = words[at + 1].clone();
            words.truncate(at);
            to
        });
        let mut said = run(&words, input, &env);
        if let Some(to) = into.filter(|_| said.code == 0) {
            std::fs::write(self.folder.join(&self.inside).join(to), std::mem::take(&mut said.out)).unwrap();
        }
        let mut plain = words.iter().filter(|w| !w.starts_with("--"));
        let op = plain.next().zip(plain.next()).map(|(a, b)| format!("{a}.{b}").replace('-', "_"));
        (said, op.unwrap_or_default())
    }

    /// The real program, as someone who has saved their access token in it.
    fn git(&self, words: &[String]) -> Said {
        let given = [
            ("http.extraHeader", format!("Authorization: Bearer {OWNER}")),
            ("user.name", "Sam".into()),
            ("user.email", "sam@example.com".into()),
            ("init.defaultBranch", "main".into()),
            ("core.autocrlf", "false".into()),
        ];
        let mut git = std::process::Command::new("git");
        git.args(words).current_dir(self.folder.join(&self.inside));
        git.env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1").env("NO_PROXY", "127.0.0.1");
        git.env("GIT_CONFIG_COUNT", given.len().to_string()).env("GIT_TERMINAL_PROMPT", "0");
        for (i, (key, value)) in given.iter().enumerate() {
            git.env(format!("GIT_CONFIG_KEY_{i}"), key).env(format!("GIT_CONFIG_VALUE_{i}"), value);
        }
        let done = git.output().unwrap();
        Said {
            code: u8::from(!done.status.success()),
            out: String::from_utf8_lossy(&done.stdout).into_owned(),
            err: String::from_utf8_lossy(&done.stderr).into_owned(),
        }
    }

    /// The few other programs that examples use, as far as they use them.
    fn other(&mut self, program: &str, words: &[String], input: &str) -> String {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        match (program, &words[..]) {
            ("printf", ["%s", text]) => (*text).to_owned(),
            ("cd", [to]) => {
                self.inside = if *to == ".." { PathBuf::new() } else { self.inside.join(to) };
                String::new()
            }
            ("mkdir", ["-p", at]) => {
                std::fs::create_dir_all(self.folder.join(&self.inside).join(at)).unwrap();
                String::new()
            }
            ("base64", ["-w0", name]) => {
                let text = self.files.get(*name).unwrap_or_else(|| panic!("the guide does not show {name}"));
                STANDARD.encode(text)
            }
            ("cp", [from, to]) => {
                let text = self.files.get(from.trim_start_matches("../"));
                let text = text.unwrap_or_else(|| panic!("the guide does not show {from}"));
                std::fs::write(self.folder.join(&self.inside).join(to), text).unwrap();
                String::new()
            }
            ("date", ["-d", "30 days", "+%s000"]) => (self.now + 30 * 86_400_000).to_string() + "\n",
            ("date", ["-d", "6 days", "+%s000"]) => (self.now + 6 * 86_400_000).to_string() + "\n",
            ("openssl", ["rand", "-hex", "32"]) => {
                self.made += 1;
                sha256_hex(&self.made.to_be_bytes()) + "\n"
            }
            ("openssl", ["dgst", "-sha256", "-r"]) => sha256_hex(input.as_bytes()) + " *stdin\n",
            ("openssl", ["dgst", "-sha256", "-hmac", key, "-r"]) => {
                let mut sum = Hmac::<Sha256>::new_from_slice(key.as_bytes()).unwrap();
                sum.update(input.as_bytes());
                sum.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect::<String>() + " *stdin\n"
            }
            ("cut", ["-d", " ", "-f", "1"]) => input.split(' ').next().unwrap_or_default().to_owned() + "\n",
            _ => panic!("the guides may use {program} {words:?} once this knows how"),
        }
    }
}

/// The end of a line that is refused, because it is for a person on a page. Then they do it there,
/// so that the guide can go on from it.
const ON_ITS_PAGE: &str = "# refused, so do it on its page";
fn on_its_page(server: &Server, op: &str, words: &[String]) {
    let input = match (op, words) {
        ("workflows.turn_on", [w]) => json!({ "workflow": w }),
        ("workflows.accept", [w, version]) => json!({ "workflow": w, "version": version.parse::<u64>().unwrap() }),
        ("runs.record_step", [run, at, _]) => json!({ "run": run, "at": at.parse::<u64>().unwrap(), "done": true }),
        ("workbenches.allow_secret", [repo, member, secret, _]) => {
            json!({ "repo": repo, "member": member, "secret": secret, "they_can_read_it": true })
        }
        ("decisions.set_standing", [operation, places, most, until, reason]) => json!({
            "operation": operation, "places": serde_json::from_str::<serde_json::Value>(places).unwrap(), "reason": reason,
            "most": most.parse::<u64>().unwrap(), "until": until.parse::<u64>().unwrap(),
        }),
        _ => panic!("say here how {op} is done on a page"),
    };
    server.in_person(op, input).unwrap();
}

/// Blocks of `kind` in a page.
fn blocks<'a>(text: &'a str, kind: &str) -> impl Iterator<Item = &'a str> {
    text.split(&format!("```{kind}\n")).skip(1).filter_map(|b| b.split("\n```").next()).collect::<Vec<_>>().into_iter()
}
/// Files whose name is beside their kind, because they have no room for a comment.
fn beside(text: &str) -> impl Iterator<Item = (String, String)> {
    let block = |b: &str| {
        let (name, rest) = b.split_once('\n')?;
        Some((name.to_owned(), rest.split("\n```").next()?.to_owned()))
    };
    let named = ["```jsonl ", "```markdown "].into_iter().flat_map(|kind| text.split(kind).skip(1));
    named.filter_map(block).collect::<Vec<_>>().into_iter()
}
fn examples(text: &str) -> impl Iterator<Item = &str> {
    blocks(text, "sh").flat_map(str::lines)
}

/// Stands in examples where a person has to agree to a proposed rule. Someone does then.
const AGREES: &str = "# A person agrees to it in Plumbline, under Agents, Rules.";

/// Shown only as refused, until what they need is there. Take them out then, and show them working.
const NOT_YET: &[(&str, &str)] = &[
    ("agents.ask_access", "is for an agent that was refused something, and guides act as a person"),
    ("agents.give_access", "needs an agent that asked for access"),
    ("connections.try_again", "needs an agent that waits for a service that does not answer"),
    ("connections.go_without", "needs an agent that waits for a service that does not answer"),
    ("agents.give_more", "needs a task that cost all that it may"),
    ("agents.end_tasks", "needs a task that cost all that it may"),
    ("agents.tell_these", "needs an agent at work, and here it finishes at once"),
    ("agents.refuse_access", "needs an agent that asked for access"),
    ("chat.connect_channel", "needs a second organization, and guides have one"),
    ("fleet.take_back", "needs an agent that did something, and guides act as a person"),
    ("holds.confirm", "needs a hold, which only an owner begins, with their own sign-in"),
    ("holds.end", "needs a hold, which only an owner begins, with their own sign-in"),
    ("access.follow_group", "needs a group that an identity provider told about"),
    ("access.answer_review", "a person answers with their own sign-in"),
    ("chat.disconnect_channel", "needs a channel of a second organization"),
    ("chat.set_shared_members", "needs a channel of a second organization"),
    ("account.restore_organization", "needs one that is being deleted, which only a person does"),
    ("security.advisory", "needs an advisory, which only a person publishes"),
    ("security.hold_advisory", "needs a person who agreed to publish one"),
    ("start.remove_sample", "needs a sample that is made, which takes a while"),
    ("account.cancel_recovery", "needs someone recovering the account, and nobody is"),
    ("tickets.hand_back", "needs a pull request, and there are none yet"),
    ("pulls.approve", "needs a change by someone else, and only one person is here"),
    ("flags.get", "needs an agent that did something odd, and guides have no model"),
    ("evidence.question_test", "needs a test that failed in a run of ours"),
    ("corrections.get", "needs the work of an agent that somebody corrected"),
    ("corrections.propose", "needs the work of an agent to correct"),
    ("corrections.earlier", "needs a correction, and so the work of an agent"),
    ("corrections.same_belief", "needs the work of an agent that took something for granted"),
    ("corrections.redo", "needs a correction, and so the work of an agent"),
    ("spotchecks.get", "needs work of an agent that nobody looked at"),
    ("freedom.give", "needs a policy that an agent fell out of, which takes many merged changes"),
    ("freedom.take", "needs a policy for merging without a person, which only a person can set"),
    ("moves.get", "needs work that was sent, and guides have no agent to send it to"),
    ("moves.send", "needs an agent that works here, and guides have no model"),
    ("moves.decline", "needs work that was sent"),
    ("moves.look", "needs an agent at work, and guides have no model"),
    ("moves.take", "needs an agent at work, and guides have no model"),
    ("assistant.hand", "only an agent of someone's own can, while it works, and guides have no model"),
    ("assistant.set_standing", "needs an agent of one's own, which only a person can begin"),
    ("assistant.end_standing", "needs an agent of one's own, which only a person can begin"),
    ("trouble.get", "needs agents that get in each other's way, and only a person is here"),
    ("agents.improve", "needs a task of an agent that went wrong, and guides have no model"),
    ("agents.compare_workflow", "needs a finished run of a workflow, and this guide has none"),
    ("approvals.get", "needs something that waits for an approval, and only a person on screen can set which does"),
    ("exchanges.get", "needs something that an agent wrote, and only a person is here"),
    ("exchanges.retell", "needs something that an agent wrote, and a model"),
    ("queue.allow_try", "needs a change that failed too often, and nothing fails here"),
    ("queue.let_cases_go", "needs a test that failed and is gone, and nothing fails here"),
    ("programs.remove", "needs a connected program, and guides connect none"),
    ("evidence.accept_warning", "needs a check that became weaker, and none did"),
    ("evidence.repeat", "needs evidence from a run, and this was handed in"),
    ("evidence.try_without", "needs a claim that rests on a test from a workflow, and this one was handed in"),
    ("code.allow_secret", "needs a password in the history"),
    ("code.write_descriptions", "needs a model, and guides connect none"),
    ("code.dismiss_vulnerability", "needs a package with a known vulnerability"),
    ("code.undismiss_vulnerability", "needs one that was dismissed"),
    ("agent_programs.remove", "needs a program that a person chose"),
    ("machines.think", "needs an agent at work with a program of its own"),
    ("machines.thought", "needs an agent at work with a program of its own"),
    ("machines.errand", "needs an agent at work on a machine"),
    ("machines.errand_done", "needs an agent at work on a machine"),
    ("deployments.approve", "a person approves it with their own sign-in"),
    ("agents.tell", "needs an agent at work, and here it finishes at once"),
    ("agents.set_limit", "needs an agent at work, and here it finishes at once"),
    ("agents.correct_memory", "needs something that an agent remembers"),
    ("exports.get", "needs an export, which only a person starts"),
    ("exports.delete", "needs an export, which only a person starts"),
    ("search.ask", "needs a model, and guides connect none"),
    ("search.answer", "needs a question that was asked"),
    ("search.suggest", "needs a model, and guides connect none"),
    ("search.suggestion", "needs a suggestion that was asked for"),
    ("tickets.guidance", "needs a repository with files in it, and guides push nothing"),
];

#[test]
fn every_example_in_the_guides_works() {
    let registry = app::registry();
    let mut shown = BTreeSet::new();
    let mut ran = 0;
    let mut wrong = Vec::new();
    for (page, text) in docs::PAGES
        .iter()
        .filter(|(p, _)| p.starts_with("guide/") && std::env::var("GUIDE").map_or(true, |g| p.ends_with(&g)))
    {
        // Each guide starts in an organization with one team and nothing in it.
        let now = server::now();
        let server = Server::start_at(now);
        assert_eq!(server.run(&["access", "create-team", "Core", "core"]).code, 0);
        let folder = std::env::temp_dir().join(format!("plumbline-guide-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut env = server.env();
        env.insert("PLUMBLINE_FOLDER".into(), folder.display().to_string());
        let name = |b: &str| {
            let first = b.lines().next()?;
            let xml = || first.strip_prefix("<!-- ")?.strip_suffix(" -->");
            first.strip_prefix("# ").or_else(xml).map(str::to_owned)
        };
        let shows = ["toml", "xml", "yaml"].into_iter().flat_map(|kind| blocks(text, kind));
        let files = shows.filter_map(|b| Some((name(b)?, b.to_owned()))).chain(beside(text)).collect();
        let names = [("TOKEN".to_owned(), OWNER.to_owned()), ("SERVER".to_owned(), server.url.clone())].into();
        let mut shell = Shell { env, names, files, made: 0, folder: folder.clone(), inside: PathBuf::new(), now };
        // What the tests say, one run after another, for guides that show it.
        let mut reports: Vec<&str> = blocks(text, "xml").filter(|b| name(b).is_none()).collect();
        let machine = (!reports.is_empty()).then(|| server.attach());
        for line in examples(text).filter(|l| !l.trim().is_empty()) {
            if line.starts_with(AGREES) {
                server.a_person_agrees();
                continue;
            }
            if line.starts_with('#') {
                continue;
            }
            let (said, op) = shell.line(line);
            let refused = line.contains("# refused");
            if line.ends_with(ON_ITS_PAGE) && said.code == 1 {
                on_its_page(&server, &op, &shell.words(line)[3..]);
            }
            server.nothing_answers();
            if let Some(m) = &machine {
                let next = || if reports.len() > 1 { reports.remove(0) } else { reports[0] }.to_owned();
                server.carry_out(m, next);
            }
            if said.code != u8::from(refused) {
                wrong.push(format!("{page}: {line}\n{}{}", said.out, said.err));
                break;
            }
            ran += 1;
            // What only a person can confirm is shown as refused, because nobody is here in person.
            let person = said.err.starts_with("A person has to confirm this")
                || registry.ops.get(op.as_str()).is_some_and(|o| o.needs_person);
            if !refused || person || NOT_YET.iter().any(|(o, _)| *o == op) {
                shown.insert(op);
            }
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    println!("{ran} examples");
    // While writing a guide: GUIDE=chat cargo test -p cli --test guides
    if std::env::var("GUIDE").is_ok() {
        return;
    }
    let missing: Vec<&&str> = registry.ops.keys().filter(|o| !shown.contains(**o)).collect();
    assert!(
        missing.is_empty(),
        "No example of {missing:?}. Add one that works to docs/guide/AREA.md, in a ```sh block, then run `cargo xtask generate`."
    );
}

#[test]
fn every_area_has_a_guide_that_starts_by_saying_what_it_is() {
    let pages: BTreeMap<&str, &str> = docs::PAGES.iter().copied().collect();
    let areas: BTreeSet<&str> = app::registry().ops.keys().map(|o| o.split('.').next().unwrap()).collect();
    for area in areas {
        for page in [format!("guide/{area}"), format!("reference/{area}")] {
            let text = pages.get(page.as_str());
            assert!(
                text.is_some(),
                "docs/{page}.md is missing. A guide is written by whoever builds the area; `cargo xtask generate` makes the reference."
            );
        }
        let guide = pages[format!("guide/{area}").as_str()];
        let mut lines = guide.lines();
        assert!(lines.next().unwrap().starts_with("# "), "guide/{area} starts with its title");
        assert!(lines.nth(1).unwrap().ends_with('.'), "guide/{area} says in a sentence what the area is");
    }
}

#[test]
fn links_between_pages_lead_somewhere() {
    let pages: BTreeSet<&str> = docs::PAGES.iter().map(|(p, _)| *p).collect();
    for (page, text) in docs::PAGES {
        for link in text.split("](").skip(1).filter_map(|l| l.split(')').next()) {
            if link.starts_with("http") || link.starts_with('#') {
                continue;
            }
            let link = link.split('#').next().unwrap();
            let here = page.split('/').next().unwrap();
            let to = link.trim_end_matches(".md");
            let to = to.strip_prefix("../").map_or_else(|| format!("{here}/{to}"), Into::into);
            assert!(pages.contains(to.as_str()), "{page} links to {link}");
        }
    }
}
