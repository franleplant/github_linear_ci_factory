//! Sending email. What to send is an effect in the log; here it gets its words and goes out.

use crate::front::Front;
use crate::health::Health;
use crate::now;
use access::account::model::{Change, Letter, MAIL, Mail};
use agents::reach::Mailer;
use kernel::outbox::Effect;
use kernel::{Actor, Engine, Fault};
use lettre::message::Mailbox;
use lettre::{Message, SmtpTransport, Transport};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tickets::customers;
use tickets::intake::{self, Progress, Update};

pub enum Post {
    /// A mail server, and whom it is from.
    Smtp(Box<SmtpTransport>, Mailbox),
    /// Files, for trying Plumbline out and for its own tests. Their names begin with a number that
    /// counts up, because the time of a file does not tell apart what was written within milliseconds.
    Directory(PathBuf, AtomicU64),
    /// Printed where the server runs.
    Print,
}
impl Post {
    /// `smtp` is such as `smtps://user:password@smtp.example`.
    pub fn new(smtp: Option<&str>, from: Option<&str>, directory: Option<&str>) -> Result<Self, String> {
        match (smtp, directory) {
            (Some(url), _) => {
                let from = from.ok_or("MAIL_FROM is not set. It is the address that mail comes from.")?;
                let from = from.parse().map_err(|e| format!("MAIL_FROM is not an address: {e}"))?;
                let to = SmtpTransport::from_url(url).map_err(|e| format!("SMTP_URL cannot be used: {e}"))?.build();
                Ok(Post::Smtp(Box::new(to), from))
            }
            (None, Some(d)) => {
                std::fs::create_dir_all(d).map_err(|e| format!("Cannot use {d} for mail: {e}"))?;
                let next = next(Path::new(d)).map_err(|e| format!("Cannot read {d}: {e}"))?;
                Ok(Post::Directory(d.into(), AtomicU64::new(next)))
            }
            (None, None) => Ok(Post::Print),
        }
    }
}
impl agents::reach::Mailer for Post {
    fn send(&self, id: &str, to: &str, subject: &str, body: &str) -> Result<(), String> {
        match self {
            Post::Smtp(server, from) => {
                let host = from.email.domain();
                let m = Message::builder()
                    // The same letter sent twice has the same identifier, and most readers show it once.
                    .message_id(Some(format!("<{id}@{host}>")))
                    .from(from.clone())
                    .to(to.parse().map_err(|e| format!("{e}"))?)
                    .subject(subject)
                    .body(body.to_owned())
                    .map_err(|e| e.to_string())?;
                server.send(&m).map(|_| ()).map_err(|e| e.to_string())
            }
            Post::Directory(d, next) => {
                let text = json!({ "to": to, "subject": subject, "body": body }).to_string();
                // Under another name first, so that nobody reads half of it.
                let half = d.join(format!("{id}.part"));
                std::fs::write(&half, text).map_err(|e| e.to_string())?;
                std::fs::rename(&half, d.join(format!("{:08}-{id}.json", next.fetch_add(1, Ordering::Relaxed))))
                    .map_err(|e| e.to_string())
            }
            Post::Print => {
                println!("--- Mail to {to}: {subject}\n{body}\n---");
                Ok(())
            }
        }
    }
}

/// The number after the last one in a directory of mail.
fn next(d: &Path) -> std::io::Result<u64> {
    let mut last = 0;
    for f in std::fs::read_dir(d)? {
        let name = f?.file_name();
        last = last.max(name.to_str().and_then(|n| n.split('-').next()?.parse().ok()).unwrap_or(0));
    }
    Ok(last + 1)
}

/// The subject and the text.
fn words(m: &Mail, address: &str, origin: &str) -> (String, String) {
    let look =
        format!("If this was not you, sign in at {origin}, change how you sign in, and sign out your other devices.");
    let to = match m {
        Mail::Invitation { team: Some(team), .. } => format!(", and to its team {team}"),
        _ => String::new(),
    };
    match m {
        Mail::Code { code } => (
            format!("{code} is your Plumbline code"),
            format!(
                "Type this code where you were asked for it:\n\n{code}\n\nIt works for 15 minutes. If you did not ask for it, ignore this email. Never tell anyone the code."
            ),
        ),
        Mail::Invitation { org, name, by, invitation, .. } => {
            // After the #, so that no server and no record of one sees it. The page fills it in.
            let address = crate::files::percent(address);
            let text = format!(
                "{by} invited you to {name} on Plumbline{to}.\n\nTo join, open:\n{origin}/join/{org}/{invitation}#to={address}\n\nThe invitation is for this address and can be used once."
            );
            (format!("{by} invited you to {name}"), text)
        }
        Mail::RecoveryStarted { ready } => {
            let hours = ready.saturating_sub(now()).div_ceil(3_600_000);
            (
                "Someone asked to get your Plumbline account back".into(),
                format!(
                    "Someone who can read this mailbox asked to get your account back without its recovery code.\n\nIf it was you, come back in {hours} hours and show your address again.\n\nIf it was not, sign in at {origin}/account and stop it. Then change the password of this mailbox."
                ),
            )
        }
        Mail::Changed { what } => {
            let what = match what {
                Change::PasskeyAdded => "A passkey was added to your account",
                Change::PasskeyRemoved => "A passkey was removed from your account",
                Change::PasswordSet => "Your password was set",
                Change::PasswordRemoved => "Your password was removed",
                Change::EmailAdded => "An email address was added to your account",
                Change::EmailRemoved => "An email address was removed from your account",
                Change::Recovered => "Your account was recovered, and every other way into it was closed",
                Change::Deleted => {
                    return (
                        "Your Plumbline account was deleted".into(),
                        "Your account was deleted. What you wrote and made in organizations stays there under a neutral name.".into(),
                    );
                }
            };
            (what.into(), format!("{what}.\n\n{look}"))
        }
    }
}

/// The subject and the text of an update for whoever sent a ticket from outside. Their link holds
/// a secret that Plumbline does not keep, so the email cannot repeat it.
fn update_words(u: &Update) -> (String, String) {
    // A subject is one line, whatever the title holds.
    let title: String = one_line(&u.title).chars().take(200).collect();
    let end =
        "To follow it or to answer, open the link you got when you sent it. If you did not send it, ignore this email.";
    if let Some(said) = &u.said {
        return (format!("{} answered: {title}", one_line(&u.team)), format!("{said}\n\n--\n{end}"));
    }
    let news = match u.progress {
        Progress::Received => "is waiting to be looked at again",
        Progress::Planned => "was accepted. Nobody has begun on it yet",
        Progress::Started => "is being worked on",
        Progress::Done => "is done",
        Progress::Closed => "was closed. It will not be worked on, or it was asked for before",
    };
    let team = one_line(&u.team);
    (format!("{team} has news about: {title}"), format!("What you sent to {team} {news}.\n\n{title}\n\n--\n{end}"))
}
pub(crate) fn one_line(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// The part of [`Health`] that says whether letters go out.
pub const SENDING: &str = "sending mail";

/// Sends one letter that waits in this log, if any does.
pub fn work(engine: &Engine, realm: &str, post: &Post) -> Result<bool, Fault> {
    work_at(engine, realm, post, &now)
}
/// The same by another clock.
pub fn work_at(engine: &Engine, realm: &str, post: &Post, now: &dyn Fn() -> u64) -> Result<bool, Fault> {
    let account = send_next(engine, realm, MAIL, post, now, |e| {
        let letter: Letter = serde_json::from_value(e.payload.clone())?;
        let origin = crate::auth::front(engine, |f: &Front| Ok(f.site.origin.clone()))?;
        let (subject, body) = words(&letter.mail, &letter.to, &origin);
        Ok(Some((letter.to, subject, body)))
    })?;
    let ticket = send_next(engine, realm, intake::MAIL, post, now, |e| {
        let (update, _) = engine.look(realm, Actor::nobody("mail"), now(), |v| intake::update(v, &e.payload))?;
        Ok(update.map(|u| {
            let (subject, body) = update_words(&u);
            (u.to, subject, body)
        }))
    })?;
    // A person, or a workflow that a person allowed to, sent this one (PLAN-17).
    let customer = send_next(engine, realm, customers::MAIL, post, now, |e| {
        let (letter, _) = engine.look(realm, Actor::nobody("mail"), now(), |v| customers::letter(v, &e.payload))?;
        Ok(letter.map(|l| (l.to, format!("News from {}", l.from), l.text)))
    })?;
    let notice = crate::notices::work(engine, realm, post, now)?;
    Ok(account || ticket || customer || notice)
}

/// Sends the next one of a kind. `write` gives whom it is to, the subject and the text, or
/// nothing if there is no longer a reason to send it.
pub(crate) fn send_next(
    engine: &Engine,
    realm: &str,
    kind: &str,
    post: &Post,
    now: &dyn Fn() -> u64,
    write: impl Fn(&Effect) -> Result<Option<(String, String, String)>, Fault>,
) -> Result<bool, Fault> {
    const HOLD: u64 = 60_000;
    /// One each minute, for about as long as a code is good.
    const TRIES: u64 = 15;
    let Some(e) = engine.take_effect(realm, kind, "mail", HOLD, now())? else { return Ok(false) };
    let sent = match write(&e)? {
        Some((to, subject, body)) => {
            let sent = post.send(&e.id, &to, &subject, &body);
            if let Ok(h) = engine.service::<Health>() {
                h.went(SENDING, sent.is_ok(), now());
            }
            sent
        }
        None => Ok(()),
    };
    match sent {
        Err(why) if e.attempts < TRIES => {
            // It is held for a minute, so it is not tried again before that.
            eprintln!("mail: {why}");
            Ok(true)
        }
        Err(why) => {
            eprintln!("mail: gave up: {why}");
            engine.finish_effect(realm, &e, json!(null), now())
        }
        Ok(()) => engine.finish_effect(realm, &e, json!(null), now()),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// However fast they are written, and after a restart.
    #[test]
    fn letters_in_a_directory_sort_in_the_order_they_were_sent() {
        let d = std::env::temp_dir().join(format!("mail-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for start in [0, 20] {
            let post = Post::new(None, None, d.to_str()).unwrap();
            for n in start..start + 20 {
                // Identifiers are in no order.
                post.send(&format!("{}", 99 - n), "ana@example.com", &n.to_string(), "").unwrap();
            }
        }
        let mut files: Vec<_> = std::fs::read_dir(&d).unwrap().map(|f| f.unwrap().path()).collect();
        files.sort();
        let subject = |f: &PathBuf| -> serde_json::Value {
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(f).unwrap()).unwrap()["subject"].clone()
        };
        let got: Vec<_> = files.iter().map(subject).collect();
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(got, (0..40).map(|n| json!(n.to_string())).collect::<Vec<_>>());
    }
}
