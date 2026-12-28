//! Notifications by email and in the daily summary (NAV-4). What they say is read when they are
//! sent, as the one they go to, so they hold nothing that was closed to them in the meantime.

use crate::front::Front;
use crate::mail::{Post, one_line, send_next};
use access::account::model::Account;
use inbox::away::{AwayOut, AwayPart};
use inbox::routes::{self, MAIL, Paragraph, Written};
use kernel::op::ACCOUNTS;
use kernel::{Actor, Engine, Fault};
use std::collections::BTreeMap;

/// Sends one that waits in this organization's log, if any does.
pub fn work(engine: &Engine, realm: &str, post: &Post, now: &dyn Fn() -> u64) -> Result<bool, Fault> {
    send_next(engine, realm, MAIL, post, now, |e| {
        let Some(w) = routes::write(engine, realm, &e.payload, now())? else { return Ok(None) };
        // Whoever has no account, as a founder with only a token, has no address.
        let Some(account) = w.account.clone() else { return Ok(None) };
        let (address, _) = engine.look(ACCOUNTS, Actor::nobody("mail"), now(), |v| {
            v.as_system("a letter needs the address of whom it is to", |v| {
                Ok(v.get::<Account>(&account)?.and_then(|a| a.emails.into_iter().next()))
            })
        })?;
        let origin = crate::auth::front(engine, |f: &Front| Ok(f.site.origin.clone()))?;
        Ok(address.map(|to| {
            let (subject, body) = words(&w, realm, &origin);
            (to, subject, body)
        }))
    })
}

fn title(t: &Option<String>) -> String {
    // A subject is one line, whatever the title holds.
    t.as_deref().map_or("Something you follow".into(), |t| one_line(t).chars().take(200).collect())
}

/// The subject and the text.
fn words(w: &Written, org: &str, origin: &str) -> (String, String) {
    let waiting = match w.waiting {
        0 => String::new(),
        1 => ": 1 thing waits for you".into(),
        n => format!(": {n} things wait for you"),
    };
    let subject = match w.about.as_slice() {
        _ if w.weekly => format!("Your week in {org}{waiting}"),
        _ if w.summary => format!("Your day in {org}{waiting}"),
        [only] => title(&only.title),
        all => {
            format!("{} and {} more", all.first().map_or(String::new(), |a| title(&a.title)), all.len() - 1 + w.more)
        }
    };
    let mut parts = Vec::new();
    if let Some(away) = &w.away {
        parts.extend(without_them(away, w, &format!("{origin}/{org}")));
    }
    let home = format!("{origin}/{org}");
    if w.summary {
        parts.extend(summed(w, &home));
    } else {
        parts.extend(w.about.iter().map(|a| {
            let mut lines = vec![title(&a.title)];
            lines.extend(a.what.iter().map(|w| format!("- {}", happened(w))));
            lines.extend(repeated(a));
            lines.push(format!("{home}/at/{}", a.about));
            lines.join("\n")
        }));
    }
    if w.more > 0 {
        parts.push(format!("There is more in your inbox: {origin}/{org}/inbox"));
    }
    parts.push(format!("--\nChoose what reaches you by email: {origin}/{org}/inbox/settings"));
    (subject, parts.join("\n\n"))
}

fn happened((what, times): &(String, u64)) -> String {
    match times {
        0 | 1 => what.clone(),
        n => format!("{what} ({n} times)"),
    }
}
fn repeated(a: &Paragraph) -> Option<String> {
    match a.same {
        0 => None,
        1 => Some("- 1 more asks the same. You can answer both at once.".into()),
        n => Some(format!("- {n} more ask the same. You can answer them at once.")),
    }
}

/// So many to which the same happened are one line of a summary.
const ALIKE: usize = 3;
/// How many of them it names.
const NAMED: usize = 5;

/// A summary: first what waits for them, then what is theirs, then what they follow. Of what they
/// only follow, it says what happened last.
fn summed(w: &Written, home: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let (waits, rest): (Vec<_>, Vec<_>) = w.about.iter().partition(|a| a.waits);
    // The part about what happened without them begins with what waits.
    let said = |a: &&&Paragraph| w.away.iter().any(|x| x.waits.lines.iter().any(|l| l.about == a.about));
    let mut lines: Vec<String> = waits.iter().filter(|a| !said(a)).map(|a| one(a, true, home)).collect();
    if !lines.is_empty() || (w.away.is_none() && w.waiting > 0) {
        let more = w.waiting.saturating_sub(waits.len());
        if more > 0 && w.away.is_none() {
            let who = if waits.is_empty() { "" } else { " more" };
            let verb = if more == 1 { "waits" } else { "wait" };
            lines.push(format!("- {more}{who} {verb} in your inbox\n  {home}/inbox"));
        }
        parts.push(format!("Waits for you\n{}", lines.join("\n")));
    }
    let (theirs, follows): (Vec<_>, Vec<_>) = rest.into_iter().partition(|a| a.theirs);
    for (heading, all, whole) in
        [("Happened to what is yours", theirs, true), ("Happened to what you follow", follows, false)]
    {
        if !all.is_empty() {
            parts.push(format!("{heading}\n{}", listed(&all, whole, home).join("\n")));
        }
    }
    parts
}
/// One object, with all that happened to it or only the last.
fn one(a: &Paragraph, whole: bool, home: &str) -> String {
    let what: Vec<String> = a.what.iter().take(if whole { usize::MAX } else { 1 }).map(happened).collect();
    let same = repeated(a).map_or(String::new(), |r| format!("\n  {}", r.trim_start_matches("- ")));
    format!("- {}: {}{same}\n  {home}/at/{}", title(&a.title), what.join(" "), a.about)
}
/// Objects in the order in which they come. Those to which only the same happened are together.
fn listed(all: &[&Paragraph], whole: bool, home: &str) -> Vec<String> {
    let key = |a: &Paragraph| {
        let (what, times) = a.what.first()?;
        let only = !whole || (a.what.len() == 1 && *times <= 1);
        only.then(|| (a.about.split(':').next().unwrap_or_default().to_owned(), what.clone()))
    };
    let mut alike = BTreeMap::<(String, String), Vec<&Paragraph>>::new();
    for a in all {
        if let Some(k) = key(a) {
            alike.entry(k).or_default().push(a);
        }
    }
    alike.retain(|_, a| a.len() >= ALIKE);
    let mut lines = Vec::new();
    for a in all {
        match key(a).filter(|k| alike.contains_key(k)) {
            None => lines.push(one(a, whole, home)),
            Some(k) => {
                lines.extend(alike.get_mut(&k).map(std::mem::take).filter(|g| !g.is_empty()).map(|g| many(&k.1, &g)))
            }
        }
    }
    lines
}
/// Many to which the same happened, by name.
fn many(what: &str, all: &[&Paragraph]) -> String {
    let mut names: Vec<String> = all.iter().take(NAMED).map(|a| title(&a.title)).collect();
    if all.len() > NAMED {
        names.push(format!("and {} more", all.len() - NAMED));
    }
    let n = all.len();
    // "This ticket was finished." is "9 tickets were finished." of nine.
    let of_many = what.strip_prefix("This ").and_then(|w| w.split_once(" was "));
    let said = of_many.map_or(format!("{what} ({n} times)"), |(noun, w)| format!("{n} {noun}s were {w}"));
    format!("- {said}\n  {}", names.join("; "))
}

/// What happened without them (NAV-13), in the order of its screen. Parts with nothing in them are left
/// out, because an email has no screen to fill.
fn without_them(a: &AwayOut, w: &Written, home: &str) -> Vec<String> {
    let part = |heading: &str, p: &AwayPart| {
        let mut lines = vec![heading.to_owned()];
        let ordinary = p.lines.iter().filter(|l| l.ordinary).count();
        for l in p.lines.iter().filter(|l| !l.ordinary) {
            let answer = l.answer.as_deref().map_or(String::new(), |a| format!(" {}.", one_line(a)));
            let by = l.by.as_ref().and_then(|b| w.names.get(&b.member));
            let by = by.map_or(String::new(), |n| format!(" ({})", one_line(n)));
            lines.push(format!("- {}: {}{answer}{by}\n  {home}/at/{}", one_line(&l.title), l.what, l.about));
        }
        // Those that nothing stands out about are one line, however many they are.
        let more = (p.more + ordinary).saturating_sub(p.ordinary);
        match (more, p.at_least) {
            (0, _) => {}
            (n, false) => lines.push(format!("- and {n} more")),
            (n, true) => lines.push(format!("- and at least {n} more")),
        }
        if p.ordinary > 0 {
            lines.push(format!("- {} in which nothing stands out", p.ordinary));
        }
        (!p.lines.is_empty()).then(|| lines.join("\n"))
    };
    let mut goals = vec!["How your goals moved".to_owned()];
    for g in &a.goals {
        let moved = format!("{} finished, {} added, {} still open", g.done, g.added, g.open);
        goals.push(format!("- {}: {moved}\n  {home}/at/{}", one_line(&g.title), g.about));
    }
    if a.more_goals > 0 {
        goals.push(format!("- and {} more", a.more_goals));
    }
    // Millionths of a dollar, to the nearest cent.
    let cents = a.spent.cost.saturating_add(5_000) / 10_000;
    let spent = format!("Spent\n- ${}.{:02} for {} runs", cents / 100, cents % 100, a.spent.runs);
    [
        part("Waits for you now", &a.waits),
        part("Merged or deployed without a person", &a.alone),
        part("Decided without you", &a.decided),
        (!a.goals.is_empty()).then(|| goals.join("\n")),
        part("Flags on the work of agents", &a.flags),
        (a.spent.runs > 0).then_some(spent),
        Some(format!("All of it on one screen: {home}/home/away")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn about(id: &str, title: &str, what: &[(&str, u64)]) -> Paragraph {
        let what = what.iter().map(|(w, n)| ((*w).to_owned(), *n)).collect();
        Paragraph { about: id.into(), title: Some(title.into()), what, waits: false, theirs: true, same: 0 }
    }

    #[test]
    fn an_email_names_what_it_is_about_and_leads_there() {
        let one = about("ticket:k3f9", "Fix\r\nBcc: x@example.com", &[("This ticket was assigned to you.", 1)]);
        let (all, names) = (vec![one.clone()], BTreeMap::new());
        let (away, waiting) = (None, 0);
        let w = Written { account: None, summary: false, about: all, more: 0, weekly: false, away, names, waiting };
        let (subject, body) = words(&w, "acme", "https://example.com");
        assert_eq!(subject, "Fix  Bcc: x@example.com");
        assert!(body.contains("- This ticket was assigned to you.\nhttps://example.com/acme/at/ticket:k3f9"), "{body}");
        let two = about("pull:2", "Two", &[("This run failed.", 3)]);
        let w = Written { about: vec![two, one], more: 4, ..w };
        let (subject, body) = words(&w, "acme", "https://example.com");
        assert_eq!(subject, "Two and 5 more");
        assert!(body.contains("(3 times)") && body.contains("/acme/inbox\n"), "{body}");
        assert_eq!(words(&Written { summary: true, ..w }, "acme", "").0, "Your day in acme");
    }

    #[test]
    fn a_summary_begins_with_what_waits_and_says_the_same_of_many_once() {
        let follows = |n: usize| {
            let what = [("This ticket was finished.", 1), ("Someone began to work on this ticket.", 1)];
            Paragraph { theirs: false, ..about(&format!("ticket:{n}"), &format!("Tea {n}"), &what) }
        };
        let mut all: Vec<Paragraph> = (0..7).map(follows).collect();
        all.push(about("pull:3", "Mine", &[("This pull request was approved.", 2), ("It has new commits.", 1)]));
        let flag = about("flag:x", "Nothing ran", &[("Look at it.", 1)]);
        all.push(Paragraph { waits: true, ..flag });
        let names = BTreeMap::new();
        let w =
            Written { account: None, summary: true, about: all, more: 0, weekly: false, away: None, names, waiting: 3 };
        let (subject, body) = words(&w, "acme", "https://x");
        assert_eq!(subject, "Your day in acme: 3 things wait for you");
        let want = "Waits for you\n- Nothing ran: Look at it.\n  https://x/acme/at/flag:x\n- 2 more wait in your inbox\n  \
                    https://x/acme/inbox\n\n\
                    Happened to what is yours\n- Mine: This pull request was approved. (2 times) It has new commits.\n  \
                    https://x/acme/at/pull:3\n\n\
                    Happened to what you follow\n- 7 tickets were finished.\n  \
                    Tea 0; Tea 1; Tea 2; Tea 3; Tea 4; and 2 more\n\n";
        assert!(body.starts_with(want), "{body}");
        // One that asks what others ask says so, in a letter of its own too.
        let asked = Paragraph { waits: true, same: 5, ..about("decision:d", "May we pay?", &[("Decide this.", 1)]) };
        let (_, body) = words(&Written { summary: false, about: vec![asked], ..w }, "acme", "https://x");
        assert!(
            body.contains("- 5 more ask the same. You can answer them at once.\nhttps://x/acme/at/decision:d"),
            "{body}"
        );
    }
}
