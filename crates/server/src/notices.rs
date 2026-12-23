//! Notifications by email and in the daily summary (NAV-4). What they say is read when they are
//! sent, as the one they go to, so they hold nothing that was closed to them in the meantime.

use crate::front::Front;
use crate::mail::{Post, one_line, send_next};
use crate::now;
use access::account::model::Account;
use inbox::routes::{self, MAIL, Written};
use kernel::op::ACCOUNTS;
use kernel::{Actor, Engine, Fault};

/// Sends one that waits in this organization's log, if any does.
pub fn work(engine: &Engine, realm: &str, post: &Post) -> Result<bool, Fault> {
    send_next(engine, realm, MAIL, post, |e| {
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
        _ if w.summary => format!("Your day in {org}"),
        [only] => title(&only.title),
        all => {
            format!("{} and {} more", all.first().map_or(String::new(), |a| title(&a.title)), all.len() - 1 + w.more)
        }
    };
    let mut parts = Vec::new();
    if w.summary {
        parts.push(format!("What happened in {org} since the last summary."));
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use inbox::routes::Paragraph;

    fn about(id: &str, title: &str, what: &[(&str, u64)]) -> Paragraph {
        let what = what.iter().map(|(w, n)| ((*w).to_owned(), *n)).collect();
        Paragraph { about: id.into(), title: Some(title.into()), what }
    }

    #[test]
    fn an_email_names_what_it_is_about_and_leads_there() {
        let one = about("ticket:k3f9", "Fix\r\nBcc: x@example.com", &[("This ticket was assigned to you.", 1)]);
        let w = Written { account: None, summary: false, about: vec![one.clone()], more: 0 };
        let (subject, body) = words(&w, "acme", "https://example.com");
        assert_eq!(subject, "Fix  Bcc: x@example.com");
        assert!(body.contains("- This ticket was assigned to you.\nhttps://example.com/acme/at/ticket:k3f9"), "{body}");
        let two = about("pull:2", "Two", &[("This run failed.", 3)]);
        let w = Written { summary: false, about: vec![two, one], more: 4, account: None };
        let (subject, body) = words(&w, "acme", "https://example.com");
        assert_eq!(subject, "Two and 5 more");
        assert!(body.contains("(3 times)") && body.contains("/acme/inbox\n"), "{body}");
        assert_eq!(words(&Written { summary: true, ..w }, "acme", "").0, "Your day in acme");
    }
}
