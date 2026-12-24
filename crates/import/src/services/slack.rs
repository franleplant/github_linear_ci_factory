//! The export of a Slack workspace: a ZIP file with lists of people and channels, and in a folder
//! for each channel a file for each day. Files that were shared are not in it, only where they are.

use crate::item::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};
use zip::ZipArchive;

/// Messages read at a time, or one day of one channel if that has more.
const MANY: usize = 1000;
/// The most that one of the files in it may unpack to.
const LARGEST: u64 = 256 << 20;
/// What Slack itself says in a channel when something about it changes.
const NOTICES: [&str; 20] = [
    "channel_join",
    "channel_leave",
    "channel_topic",
    "channel_purpose",
    "channel_name",
    "channel_archive",
    "channel_unarchive",
    "channel_convert_to_private",
    "group_join",
    "group_leave",
    "group_topic",
    "group_purpose",
    "group_name",
    "group_archive",
    "group_unarchive",
    "pinned_item",
    "unpinned_item",
    "tombstone",
    "bot_add",
    "bot_remove",
];

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
fn some(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.trim().is_empty()).map(Into::into)
}
/// `1355517523.000005`, which is also what a message is known by in its channel.
fn moment(ts: &str) -> Option<u64> {
    let (s, more) = ts.split_once('.').unwrap_or((ts, "0"));
    let thousandths: String = format!("{more}000").chars().take(3).collect();
    s.parse::<u64>().ok()?.checked_mul(1000)?.checked_add(thousandths.parse().ok()?)
}

pub fn read(file: impl Read + Seek, after: Option<&str>) -> Result<Batch, String> {
    let not = "This is not an export of Slack. Choose the ZIP file that Slack gave you, as it is.";
    let mut zip = ZipArchive::new(file).map_err(|_| not.to_owned())?;
    let mut names: Vec<String> = zip.file_names().map(Into::into).collect();
    names.sort();
    // Some programs put everything in one more folder.
    let users = names.iter().filter(|n| *n == "users.json" || n.ends_with("/users.json")).min_by_key(|n| n.len());
    let top = users.ok_or(not)?.trim_end_matches("users.json").to_owned();
    let mut e =
        Export { zip: &mut zip, top, channels: BTreeMap::new(), people: BTreeMap::new(), out: Batch::default() };
    e.lists(after.is_none())?;
    let days: Vec<&String> = names.iter().filter(|n| e.channel_of(n).is_some()).collect();
    let mut at: usize = after.and_then(|a| a.parse().ok()).unwrap_or(0);
    if after.is_some() {
        while let Some(name) = days.get(at)
            && e.out.items.len() < MANY
        {
            e.day(name)?;
            at += 1;
        }
    }
    let mut out = e.out;
    out.next = (at < days.len()).then(|| at.to_string());
    Ok(out)
}

struct Export<'a, F> {
    zip: &'a mut ZipArchive<F>,
    top: String,
    /// The key of each channel, by its folder, and its name by its identifier.
    channels: BTreeMap<String, (String, String)>,
    people: BTreeMap<String, Person>,
    out: Batch,
}
impl<F: Read + Seek> Export<'_, F> {
    fn channel_of(&self, file: &str) -> Option<&(String, String)> {
        let (folder, day) = file.strip_prefix(&self.top)?.split_once('/')?;
        let is_day =
            day.strip_suffix(".json").is_some_and(|d| d.len() == 10 && d.starts_with(|c: char| c.is_ascii_digit()));
        if is_day { self.channels.get(folder) } else { None }
    }
    /// Nothing if there is no such file, because Slack only writes some of them for some plans.
    fn json(&mut self, name: &str) -> Result<Value, String> {
        let Ok(f) = self.zip.by_name(name) else { return Ok(Value::Null) };
        let mut all = Vec::new();
        let read = f.take(LARGEST + 1).read_to_end(&mut all);
        if read.is_err() || all.len() as u64 > LARGEST {
            return Err(format!("{name} in this file is damaged or too large. Export it from Slack again."));
        }
        serde_json::from_slice(&all).map_err(|_| format!("{name} in this file is damaged. Export it from Slack again."))
    }
    /// People and channels, which are also needed to understand the messages.
    fn lists(&mut self, first: bool) -> Result<(), String> {
        for u in list(&self.json(&format!("{}users.json", self.top))?) {
            let p = &u["profile"];
            let name =
                some(&p["real_name"]).or(some(&p["display_name"])).or(some(&u["real_name"])).or(some(&u["name"]));
            let id = text(&u["id"]);
            let person = Person {
                key: format!("slack:{id}"),
                name: name.unwrap_or_else(|| "Someone".into()),
                email: some(&p["email"]).map(|e| e.to_lowercase()),
            };
            self.people.insert(id, person);
        }
        for (name, private, direct) in
            [("channels", false, false), ("groups", true, false), ("mpims", true, true), ("dms", true, true)]
        {
            for c in list(&self.json(&format!("{}{name}.json", self.top))?) {
                let (id, called) = (text(&c["id"]), text(&c["name"]));
                let folder = if called.is_empty() { id.clone() } else { called.clone() };
                let key = format!("channel {id}");
                self.channels.insert(folder, (key.clone(), called.clone()));
                if !first {
                    continue;
                }
                let members: Vec<String> = list(&c["members"]).filter_map(|m| self.who(m)).collect();
                let by = self.who(&c["creator"]);
                let at = c["created"].as_u64().unwrap_or(0) * 1000;
                let purpose = self.words(&text(&c["purpose"]["value"]));
                let topic = self.words(&text(&c["topic"]["value"]));
                let mentions = [purpose.1, topic.1].concat();
                let (purpose, topic) = (purpose.0, topic.0);
                let archived = c["is_archived"] == true;
                let label = match direct {
                    true => {
                        let names = members.iter().filter_map(|m| self.people.get(m.trim_start_matches("slack:")));
                        names.map(|p| p.name.clone()).collect::<Vec<_>>().join(", ")
                    }
                    false => called.clone(),
                };
                let data = Data::Channel(Channel { name: called, purpose, topic, private, direct, archived, members });
                self.out.items.push(Item { key, names: vec![label], url: None, by, at, mentions, data });
            }
        }
        if first {
            for (part, why, instead) in [
                (
                    "notices",
                    "That someone joined, left or renamed a channel is not kept.",
                    "Who is in a channel is taken from the list of its members.",
                ),
                (
                    "canvases, lists and emoji",
                    "Slack does not put them in an export in a way that can be read.",
                    "Copy the ones you need by hand.",
                ),
            ] {
                let (key, part) = ("Slack".into(), Some(part.into()));
                self.out.missed.push(Missed { key, part, why: why.into(), instead: Some(instead.into()) });
            }
        }
        Ok(())
    }
    /// Someone in the list, or a program, which is not in it.
    fn who(&mut self, id: &Value) -> Option<String> {
        let p = self.people.get(id.as_str()?)?.clone();
        Some(self.met(p))
    }
    fn met(&mut self, p: Person) -> String {
        let key = p.key.clone();
        if !self.out.people.iter().any(|o| o.key == key) {
            self.out.people.push(p);
        }
        key
    }
    fn author(&mut self, m: &Value) -> Option<String> {
        if let Some(p) = self.who(&m["user"]) {
            return Some(p);
        }
        let about = &m["user_profile"];
        let id = some(&m["user"]).or(some(&m["bot_id"]))?;
        let name = some(&about["real_name"]).or(some(&m["username"])).or(some(&m["bot_profile"]["name"]));
        // Someone of another workspace, or a program.
        Some(self.met(Person {
            key: format!("slack:{id}"),
            name: name.unwrap_or_else(|| "A program".into()),
            email: None,
        }))
    }

    fn day(&mut self, file: &str) -> Result<(), String> {
        let Some((on, channel)) = self.channel_of(file).cloned() else { return Ok(()) };
        for m in list(&self.json(file)?) {
            let subtype = m["subtype"].as_str().unwrap_or_default();
            let ts = text(&m["ts"]);
            let Some(at) = moment(&ts) else { continue };
            if m["type"] != "message" || NOTICES.contains(&subtype) || m["hidden"] == true {
                continue;
            }
            let (mut body, mut mentions) = self.words(&text(&m["text"]));
            for a in list(&m["attachments"]) {
                let (more, also) = self.card(a);
                if !more.is_empty() && !body.contains(&more) {
                    body = format!("{body}\n\n{more}").trim().to_owned();
                    mentions.extend(also);
                }
            }
            let mut files = Vec::new();
            for f in list(&m["files"]) {
                let name = some(&f["title"]).or(some(&f["name"])).unwrap_or_else(|| "file".into());
                match some(&f["url_private_download"]).or(some(&f["url_private"])) {
                    // A file on another service is only linked from here.
                    Some(url) if f["is_external"] == true => {
                        body = format!("{body}\n\n[{}]({url})", name.replace(['[', ']'], "")).trim().to_owned();
                    }
                    Some(url) if url.starts_with("https://") => {
                        files.push(Attached { url, name: some(&f["name"]).unwrap_or(name), size: f["size"].as_u64() })
                    }
                    _ => self.out.missed.push(Missed {
                        key: format!("#{channel}"),
                        part: Some(name),
                        why: "Slack does not have this file any more.".into(),
                        instead: None,
                    }),
                }
            }
            if body.trim().is_empty() && files.is_empty() {
                continue;
            }
            let mut reactions = BTreeSet::new();
            for r in list(&m["reactions"]) {
                // Some have a tone of skin after their name.
                let name = text(&r["name"]);
                let Some(e) = emojis::get_by_shortcode(name.split("::").next().unwrap_or_default()) else { continue };
                for who in list(&r["users"]) {
                    reactions.extend(self.who(who).map(|w| (e.as_str().to_owned(), w)));
                }
            }
            let root = some(&m["thread_ts"]).filter(|t| *t != ts);
            let by = self.author(m);
            let data = Data::Comment(Comment {
                under: root.map(|r| format!("{on} {r}")),
                on: on.clone(),
                text: body,
                files,
                reactions: reactions.into_iter().collect(),
                ..Comment::default()
            });
            self.out.items.push(Item { key: format!("{on} {ts}"), names: vec![], url: None, by, at, mentions, data });
        }
        Ok(())
    }
    /// What a program posts beside its text, or another message that was quoted.
    fn card(&mut self, a: &Value) -> (String, Vec<(String, String)>) {
        let title = match (some(&a["title"]), some(&a["title_link"]).or(some(&a["from_url"]))) {
            (Some(t), Some(l)) => format!("<{l}|{t}>"),
            (Some(t), None) => t,
            _ => String::new(),
        };
        let fields = list(&a["fields"]).map(|f| format!("{}: {}", text(&f["title"]), text(&f["value"])));
        let parts = [text(&a["pretext"]), title, text(&a["text"])].into_iter().chain(fields);
        let mut all = parts.filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join("\n");
        if all.is_empty() {
            all = text(&a["fallback"]);
        }
        let (all, mentions) = self.words(&all);
        let quoted: Vec<String> = all.lines().map(|l| format!("> {l}")).collect();
        (quoted.join("\n"), mentions)
    }

    /// Text as Slack keeps it, in Markdown.
    fn words(&mut self, text: &str) -> (String, Vec<(String, String)>) {
        let mut mentions = BTreeSet::new();
        let mut out = String::new();
        // Every second part is code, in which only a few characters are written differently.
        for (n, block) in text.split("```").enumerate() {
            if n % 2 == 1 {
                // The marks need lines of their own.
                out = format!("{}\n```\n{}\n```\n", out.trim_end(), plain(block.trim_matches('\n')));
                continue;
            }
            for (k, part) in block.split('`').enumerate() {
                match k % 2 {
                    1 => out.push_str(&format!("`{}`", plain(part))),
                    _ => self.prose(part, &mut out, &mut mentions),
                }
            }
        }
        (out.trim().to_owned(), mentions.into_iter().collect())
    }
    fn prose(&mut self, text: &str, out: &mut String, mentions: &mut BTreeSet<(String, String)>) {
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('<') {
            out.push_str(&marked(before));
            let Some((inside, after)) = after.split_once('>') else {
                rest = after;
                continue;
            };
            rest = after;
            let (what, label) = inside.split_once('|').map_or((inside, None), |(w, l)| (w, Some(plain(l))));
            let word = match what.split_at_checked(1) {
                Some(("@", id)) => {
                    let id = Value::from(id);
                    match self.who(&id) {
                        Some(key) => {
                            // What stands here until it is known who that is in the organization.
                            let word = format!("@{key}");
                            mentions.insert((word.clone(), format!("person {key}")));
                            word
                        }
                        None => label.unwrap_or_else(|| "someone".into()),
                    }
                }
                Some(("#", id)) => {
                    let key = format!("channel {id}");
                    let name = self.channels.values().find(|c| c.0 == key).map(|c| c.1.clone()).or(label);
                    let word = format!("#slack:{id}");
                    if self.channels.values().any(|c| c.0 == key) {
                        mentions.insert((word.clone(), key));
                        word
                    } else {
                        format!("#{}", name.unwrap_or_else(|| "a channel".into()))
                    }
                }
                // Everyone in the channel, or a group of people. Nobody is to be called again.
                Some(("!", what)) => match label {
                    Some(l) => l.trim_start_matches('@').to_owned(),
                    None => what.split('^').next().unwrap_or_default().to_owned(),
                },
                _ => match label.filter(|l| *l != plain(what)) {
                    Some(l) => format!("[{}]({})", l.replace(['[', ']'], ""), plain(what)),
                    None => plain(what),
                },
            };
            // Two names next to each other would become one word.
            if word.starts_with(['@', '#']) && out.ends_with(char::is_alphanumeric) {
                out.push(' ');
            }
            out.push_str(&word);
            if word.starts_with(['@', '#']) && rest.starts_with(char::is_alphanumeric) {
                out.push(' ');
            }
        }
        out.push_str(&marked(rest));
    }
}
fn plain(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}
/// `*bold*`, `~gone~` and `:tada:`, which are written differently here.
fn marked(text: &str) -> String {
    let mut out = String::new();
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push('\n');
        }
        let line = twice(&twice(line, '*'), '~');
        let mut rest = line.as_str();
        while let Some((before, after)) = rest.split_once(':') {
            out.push_str(before);
            let end = after.find(|c: char| !(c.is_ascii_alphanumeric() || "_-+".contains(c))).unwrap_or(after.len());
            match emojis::get_by_shortcode(&after[..end]).filter(|_| after[end..].starts_with(':')) {
                Some(e) => {
                    out.push_str(e.as_str());
                    rest = &after[end + 1..];
                    // A tone of skin comes as an emoji of its own.
                    if let Some(tone) = rest.strip_prefix(":skin-tone-") {
                        rest = tone.split_once(':').map_or("", |(_, r)| r);
                    }
                }
                None => {
                    out.push(':');
                    rest = after;
                }
            }
        }
        out.push_str(rest);
    }
    plain(&out)
}
/// A mark around some words, written twice.
fn twice(line: &str, mark: char) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(mark) {
        let (before, after) = (&rest[..at], &rest[at + 1..]);
        let starts = !before.ends_with(char::is_alphanumeric) && !after.starts_with([' ', mark]);
        let end = after.find(mark).filter(|e| *e > 0 && !after[..*e].ends_with(' ') && starts);
        let end = end.filter(|e| !after[e + 1..].starts_with(char::is_alphanumeric));
        out.push_str(before);
        match end {
            Some(e) => {
                out.push_str(&format!("{mark}{mark}{}{mark}{mark}", &after[..e]));
                rest = &after[e + 1..];
            }
            None => {
                out.push(mark);
                rest = after;
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_becomes_markdown() {
        let users = r#"[{"id":"U1","name":"ada","profile":{"real_name":"Ada L"}}]"#;
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in [("users.json", users), ("channels.json", r#"[{"id":"C1","name":"ops"}]"#)] {
            w.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut w, text.as_bytes()).unwrap();
        }
        let mut zip = ZipArchive::new(w.finish().unwrap()).unwrap();
        let mut e = Export {
            zip: &mut zip,
            top: String::new(),
            channels: BTreeMap::new(),
            people: BTreeMap::new(),
            out: Batch::default(),
        };
        e.lists(true).unwrap();
        for (slack, want) in [
            ("*Ship it* now, 2*3*4", "**Ship it** now, 2*3*4"),
            ("~old~ a ~ b", "~~old~~ a ~ b"),
            (
                "<https://x.example/a?b=1&amp;c=2|here> and <https://x.example>",
                "[here](https://x.example/a?b=1&c=2) and https://x.example",
            ),
            (
                "<@U1><@U1> in <#C1|ops>, <#C9|old> <!channel> <@U9>",
                "@slack:U1 @slack:U1 in #slack:C1, #old channel someone",
            ),
            (":tada: at 10:30, :shipit-x:", "🎉 at 10:30, :shipit-x:"),
            (":+1::skin-tone-2: ok", "👍 ok"),
            ("run `a *b* &lt;c&gt;` ```x &amp; y``` done", "run `a *b* <c>`\n```\nx & y\n```\n done"),
            ("&gt; quoted\na &lt; b", "> quoted\na < b"),
        ] {
            assert_eq!(e.words(slack).0, want, "{slack}");
        }
        assert_eq!(moment("1355517523.000005"), Some(1_355_517_523_000));
        assert_eq!(moment("1355517523.12"), Some(1_355_517_523_120));
    }
}
