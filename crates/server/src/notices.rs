//! Notifications by email and in the daily summary (NAV-4). What they say is read when they are
//! sent, as the one they go to, so they hold nothing that was closed to them in the meantime.

use crate::front::Front;
use crate::mail::{Post, one_line, send_next};
use access::account::model::Account;
use inbox::away::{AwayOut, AwayPart};
use inbox::routes::{self, MAIL, Written};
use kernel::op::ACCOUNTS;
use kernel::{Actor, Engine, Fault};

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

/// The subject and the text.
fn words(w: &Written, org: &str, origin: &str) -> (String, String) {
    let title = |t: &Option<String>| {
        // A subject is one line, whatever the title holds.
        t.as_deref().map_or("Something you follow".into(), |t| one_line(t).chars().take(200).collect::<String>())
    };
    let subject = match w.about.as_slice() {
        _ if w.weekly => format!("Your week in {org}"),
        _ if w.summary => format!("Your day in {org}"),
        [only] => title(&only.title),
        all => {
            format!("{} and {} more", all.first().map_or(String::new(), |a| title(&a.title)), all.len() - 1 + w.more)
        }
    };
    let mut parts = Vec::new();
    if let Some(away) = &w.away {
        parts.extend(without_them(away, w, &format!("{origin}/{org}")));
    }
    if w.summary && !w.about.is_empty() {
        parts.push(format!("What reached you in {org} since the last summary."));
    }
    for a in &w.about {
        let mut lines = vec![title(&a.title)];
        lines.extend(a.what.iter().map(|(what, times)| match times {
            0 | 1 => format!("- {what}"),
            n => format!("- {what} ({n} times)"),
        }));
        lines.push(format!("{origin}/{org}/at/{}", a.about));
        parts.push(lines.join("\n"));
    }
    if w.more > 0 {
        parts.push(format!("There is more in your inbox: {origin}/{org}/inbox"));
    }
    parts.push(format!("--\nChoose what reaches you by email: {origin}/{org}/inbox/settings"));
    (subject, parts.join("\n\n"))
}

/// What happened without them (NAV-13), in the order of its screen. Parts with nothing in them are left
/// out, because an email has no screen to fill.
fn without_them(a: &AwayOut, w: &Written, home: &str) -> Vec<String> {
    let part = |heading: &str, p: &AwayPart| {
        let mut lines = vec![heading.to_owned()];
        for l in &p.lines {
            let answer = l.answer.as_deref().map_or(String::new(), |a| format!(" {}.", one_line(a)));
            let by = l.by.as_ref().and_then(|b| w.names.get(&b.member));
            let by = by.map_or(String::new(), |n| format!(" ({})", one_line(n)));
            lines.push(format!("- {}: {}{answer}{by}\n  {home}/at/{}", one_line(&l.title), l.what, l.about));
        }
        match (p.more, p.at_least) {
            (0, _) => {}
            (n, false) => lines.push(format!("- and {n} more")),
            (n, true) => lines.push(format!("- and at least {n} more")),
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
        part("Decided without you", &a.decided),
        (!a.goals.is_empty()).then(|| goals.join("\n")),
        part("Went live with no person involved", &a.alone),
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
    use inbox::routes::Paragraph;
    use std::collections::BTreeMap;

    fn about(id: &str, title: &str, what: &[(&str, u64)]) -> Paragraph {
        let what = what.iter().map(|(w, n)| ((*w).to_owned(), *n)).collect();
        Paragraph { about: id.into(), title: Some(title.into()), what }
    }

    #[test]
    fn an_email_names_what_it_is_about_and_leads_there() {
        let one = about("ticket:k3f9", "Fix\r\nBcc: x@example.com", &[("This ticket was assigned to you.", 1)]);
        let (all, names) = (vec![one.clone()], BTreeMap::new());
        let w = Written { account: None, summary: false, about: all, more: 0, weekly: false, away: None, names };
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
}
