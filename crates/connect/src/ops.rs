use crate::model::*;
use crate::tokens::{BUILT_IN, HOUR, built_in, end, forget_later};
use crate::{LOOK_UP, tokens};
use kernel::access::names::LevelName;
use kernel::op::RefusalCode;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// How long a document about a program is taken to be right.
const FRESH: u64 = 24 * HOUR;
/// Programs that were looked up or registered, so that nobody fills the store with them.
pub(crate) const MOST: usize = 2000;

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $flag:ident)*) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $flag: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}

/// The host of a web address with TLS.
pub fn host_of(url: &str) -> Option<&str> {
    let host = url.strip_prefix("https://")?.split(['/', '?', '#']).next()?;
    // Nothing before an @, which could look like another host.
    let host = if host.contains('@') { return None } else { host.split(':').next()? };
    let fine = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-.".contains(c);
    (!host.is_empty() && host.chars().all(fine)).then_some(host)
}
/// The rest of an address on the person's own machine, after the port.
fn local(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("http://")?;
    let host = ["127.0.0.1", "localhost", "[::1]"]
        .into_iter()
        .find(|h| rest.strip_prefix(h).is_some_and(|r| r.is_empty() || r.starts_with([':', '/', '?'])))?;
    let rest = &rest[host.len()..];
    let after = rest.strip_prefix(':').map_or(rest, |r| r.trim_start_matches(|c: char| c.is_ascii_digit()));
    (after.is_empty() || after.starts_with(['/', '?'])).then_some((host, after))
}
/// Whether a person may be sent to this address with a code in it.
pub(crate) fn back_is_sound(url: &str) -> bool {
    let scheme = url.split(':').next().unwrap_or_default();
    // An app on their machine that opens addresses of its own, such as `cursor://`.
    let app = url.contains("://")
        && !["http", "https", "javascript", "data", "file", "blob", "about", "vbscript", "ws", "wss", "ftp"]
            .contains(&scheme)
        && scheme.starts_with(|c: char| c.is_ascii_lowercase())
        && scheme.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c));
    let written = url.len() <= 2000
        && url.is_ascii()
        && !url.contains(|c: char| c.is_whitespace() || c.is_control() || "#\"<>\\".contains(c));
    written && (host_of(url).is_some() || local(url).is_some() || app)
}
/// On the person's own machine a program takes whatever port is free (RFC 8252).
fn same_place(known: &str, asked: &str) -> bool {
    known == asked || matches!((local(known), local(asked)), (Some(a), Some(b)) if a == b)
}

/// What a program sends a person here with. The names are those of OAuth 2.1.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct Asking {
    pub client_id: String,
    pub redirect_uri: String,
    pub code_challenge: String,
    /// Always `S256`.
    pub code_challenge_method: String,
    /// `read`, `write` or `manage`. Several are written with spaces between them, and the strongest counts. `read write` if left out.
    #[serde(default)]
    pub scope: Option<String>,
}
fn wants(scope: Option<&str>) -> LevelName {
    let all: Vec<&str> = scope.unwrap_or("write").split_whitespace().collect();
    let has = |s: &str| all.contains(&s);
    if has("manage") {
        LevelName::Manage
    } else if has("write") || !has("read") {
        LevelName::Write
    } else {
        LevelName::Read
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ProgramView {
    pub name: String,
    pub website: Option<String>,
    /// The host it belongs to. Absent for a program on your own machine, where nobody can check what it says about itself.
    pub host: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProgramReview")]
pub struct Reviewed {
    /// Absent if Plumbline does not know it yet. `programs.look_up` finds out.
    pub program: Option<ProgramView>,
    /// Being looked up right now. Ask again in a moment.
    pub looking: bool,
    /// The access it asks for. You can give less.
    pub access: LevelName,
    /// Why it cannot be connected, if it cannot.
    pub problem: Option<String>,
}

/// The host that answers for a program, once it is known where it wants people sent.
fn host(p: &Program, back: &str) -> Option<String> {
    let its = if p.registered { host_of(back) } else { host_of(&p.id) };
    its.map(Into::into)
}
/// The program, if it is known and this request is one it could have made.
fn fits(v: &View, i: &Asking) -> Result<Result<(Program, Option<String>), Reviewed>, Fault> {
    let no = |program, looking, problem: Option<&str>| {
        Ok(Err(Reviewed { program, looking, access: wants(i.scope.as_deref()), problem: problem.map(Into::into) }))
    };
    let challenge = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    if i.code_challenge_method != "S256" || i.code_challenge.len() != 43 || !i.code_challenge.chars().all(challenge) {
        return no(
            None,
            false,
            Some("This program did not ask in a safe way: it needs a code_challenge with the method S256."),
        );
    }
    let known = if i.client_id == BUILT_IN {
        Some(built_in())
    } else {
        v.as_system("what programs say about themselves is for whoever is asked", |v| v.get::<Program>(&i.client_id))?
    };
    let Some(p) = known else {
        let can = host_of(&i.client_id).is_some_and(|h| i.client_id.len() > "https://".len() + h.len() + 1);
        let gone = "Plumbline does not know this program. Remove the connection there and connect again.";
        return no(None, false, (!can).then_some(gone));
    };
    if p.looking {
        return no(None, true, None);
    }
    if let Some(why) = &p.problem {
        return no(None, false, Some(why));
    }
    if !p.registered && p.at + FRESH <= v.now() {
        return no(None, false, None);
    }
    let host = host(&p, &i.redirect_uri);
    let view = ProgramView { name: p.name.clone(), website: p.website.clone(), host: host.clone() };
    if !p.back.iter().any(|b| same_place(b, &i.redirect_uri)) {
        // Someone else may be trying to have the answer sent to them.
        return no(
            Some(view),
            false,
            Some(
                "This request would send the answer to an address that is not the program's own. Do not go on, and start again from the program itself.",
            ),
        );
    }
    if !rules(v)?.lets(host.as_deref()) {
        return no(
            Some(view),
            false,
            Some("Your organization does not allow this program. An administrator can change that."),
        );
    }
    Ok(Ok((p, host)))
}

operation!(Review: Asking => Reviewed, "programs.review", "A program that asks for access", "Says which program is asking to act for you, what it asks for, and whether it may be connected. Its web page sends you here with these values.");
impl Query for Review {
    fn run(v: &View, i: Asking) -> Result<Reviewed, Fault> {
        v.require(&Scope::member(&v.actor().member), Level::Read)?;
        Ok(match fits(v, &i)? {
            Err(r) => r,
            Ok((p, host)) => Reviewed {
                program: Some(ProgramView { name: p.name, website: p.website, host }),
                looking: false,
                access: wants(i.scope.as_deref()),
                problem: None,
            },
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LookUpIn {
    /// Its `client_id`, which is the web address of a page that describes it.
    pub program: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProgramLookUp")]
pub struct LookingUp {
    /// False if it was looked up lately.
    pub looking: bool,
}
operation!(LookUp: LookUpIn => LookingUp, "programs.look_up", "Look up a program", "Reads the page on which a program describes itself, before you decide whether to connect it. `programs.review` then shows what it says.");
impl Command for LookUp {
    fn run(tx: &mut Tx, i: LookUpIn) -> Result<LookingUp, Fault> {
        tx.require(&Scope::member(&tx.actor().member.clone()), Level::Write)?;
        if host_of(&i.program).is_none() || i.program.len() > 2000 || !back_is_sound(&i.program) {
            return Err(Fault::invalid("Give the web address of the page that describes the program, with https."));
        }
        tx.as_system("reading a public page about a program", |tx| {
            let known = tx.get::<Program>(&i.program)?;
            // One that failed can be tried again at once, but not again and again.
            let wait = |p: &Program| if p.problem.is_some() { 10_000 } else { FRESH };
            if let Some(p) = known.as_ref().filter(|p| p.looking || tx.now() < p.at + wait(p)) {
                return Ok(LookingUp { looking: p.looking });
            }
            if known.is_none() {
                tokens::room(tx)?;
            }
            let mut p = known.unwrap_or(Program {
                id: i.program.clone(),
                name: String::new(),
                website: None,
                back: Vec::new(),
                registered: false,
                problem: None,
                looking: true,
                at: tx.now(),
            });
            (p.looking, p.problem) = (true, None);
            tx.put(&p)?;
            let now = tx.now();
            tx.effect(LOOK_UP, &Scope::org(), json!({ "program": i.program }), now)?;
            forget_later(tx, "program", &i.program, now + 2 * FRESH)?;
            Ok(LookingUp { looking: true })
        })
    }
}

operation!(Approve: ApproveIn => Approved, "programs.approve", "Approve program", "Lets a program act for you, with the access you choose. It never can do more than you, and what it does is shown as done by it. You can end it at any time.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ApproveIn {
    #[serde(flatten)]
    pub asking: Asking,
    /// SHA-256, in lower-case hexadecimal, of a random code of at least 32 bytes that is sent back to the program with your answer. Plumbline never sees the code itself.
    pub code_hash: String,
    /// What it is limited to. The access it asks for, everywhere, if left out.
    #[serde(default)]
    pub caps: Option<Caps>,
    /// When it ends by itself, in milliseconds since 1970.
    #[serde(default)]
    pub expires: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProgramApproved")]
pub struct Approved {
    /// The program has to collect its answer before this, in milliseconds since 1970.
    pub until: u64,
}
impl Command for Approve {
    fn run(tx: &mut Tx, i: ApproveIn) -> Result<Approved, Fault> {
        let me = tx.actor().clone();
        if me.asked_by.is_some() || me.run.is_some() {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "A run cannot connect programs that outlive it. Ask a person to connect it.",
            ));
        }
        tx.require(&Scope::member(&me.member), Level::Write)?;
        if i.code_hash.len() != 64 || !i.code_hash.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)) {
            return Err(Fault::invalid("Give the hash as a SHA-256 in lower-case hexadecimal."));
        }
        if i.expires.is_some_and(|e| e <= tx.now()) {
            return Err(Fault::invalid("This connection would already have ended. Give a later date."));
        }
        let (program, host) = fits(tx, &i.asking)?.map_err(|r| {
            Fault::conflict(r.problem.unwrap_or("Look this program up first, with programs.look_up.".into()))
        })?;
        let granted = i.caps.unwrap_or_else(|| Caps::only(wants(i.asking.scope.as_deref()).into()));
        let mut caps = me.caps;
        caps.push(granted.clone());
        let connection = Connection {
            id: tx.new_id(),
            program: program.id,
            name: program.name,
            host,
            member: me.member,
            caps,
            granted,
            made_by: me.client,
            created: tx.now(),
            ends: i.expires,
            newest: 0,
            before: None,
        };
        let until = tx.now() + tokens::COLLECT;
        let grant = Allowance {
            hash: i.code_hash,
            connection,
            back: i.asking.redirect_uri,
            challenge: i.asking.code_challenge,
            until,
            collected: false,
        };
        tx.as_system("decided above", |tx| {
            if tx.is_taken::<Allowance>(&grant.hash)? {
                return Err(Fault::conflict("This code was used before. Make a new one."));
            }
            tx.put(&grant)?;
            forget_later(tx, "grant", &grant.hash, until + HOUR)
        })?;
        Ok(Approved { until })
    }
}

/// A connected program as it is shown.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ConnectedProgram {
    pub id: String,
    pub name: String,
    /// The host it belongs to. Absent for a program on the person's own machine.
    pub host: Option<String>,
    pub member: String,
    /// What it is limited to.
    pub caps: Caps,
    /// Milliseconds since 1970, as are the others.
    pub created: u64,
    /// To within five minutes. Absent if it has not been used in the last hour or so.
    pub last_used: Option<u64>,
    pub ends: Option<u64>,
}
operation!(List: ListIn => Page<ConnectedProgram>, "programs.list", "Connected programs", "The programs that act for you, what each may do, and when it was last used. Administrators can see those of everyone.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    /// Those of everyone, for administrators.
    #[serde(default)]
    pub everyone: bool,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<ConnectedProgram>, Fault> {
        let me = v.actor().member.clone();
        v.require(&Scope::member(&me), Level::Read)?;
        if i.everyone {
            v.require(&Scope::org(), Level::Manage)?;
        }
        v.as_system("decided above", |v| {
            let page = if i.everyone {
                v.list::<Connection>(&(), i.after.as_deref(), 50)?
            } else {
                v.by::<Connection>("member", &(&me,), i.after.as_deref(), 50)?
            };
            let show = |c: Connection| {
                let tokens = v.by::<Token>("client", &(&c.id,), None, 10)?.items;
                let last_used = tokens.iter().filter_map(|t| t.last_used).max();
                let Connection { id, name, host, member, granted, created, ends, .. } = c;
                Ok(ConnectedProgram { id, name, host, member, caps: granted, created, last_used, ends })
            };
            Ok(Page { items: page.items.into_iter().map(show).collect::<Result<_, Fault>>()?, next: page.next })
        })
    }
}

operation!(Remove: RemoveIn => Removed, "programs.remove", "Disconnect program", "Stops a program from acting for its member, at once. Administrators can disconnect anyone's.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RemoveIn {
    pub connection: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProgramRemoved")]
pub struct Removed {}
impl Command for Remove {
    fn run(tx: &mut Tx, i: RemoveIn) -> Result<Removed, Fault> {
        let me = tx.actor().member.clone();
        tx.require(&Scope::member(&me), Level::Write)?;
        let found = tx.as_system("whether they may is decided next", |v| v.get::<Connection>(&i.connection))?;
        let admin = tx.level(&Scope::org())? >= Level::Manage;
        let c = found.filter(|c| c.member == me || admin).ok_or_else(|| Fault::not_found("such connection"))?;
        end(tx, &c, Why::Removed)?;
        Ok(Removed {})
    }
}

pub(crate) fn rules(v: &View) -> Result<Allowed, Fault> {
    let kept = v.as_system("everyone may know what they can connect", |v| v.get::<Kept>(&"all".to_owned()))?;
    Ok(kept.map(|k| k.rules).unwrap_or_default())
}
operation!(Rules: RulesIn => Allowed, "programs.rules", "Allowed programs", "Which programs people in this organization may connect.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProgramRulesIn")]
pub struct RulesIn {}
impl Query for Rules {
    fn run(v: &View, _: RulesIn) -> Result<Allowed, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        rules(v)
    }
}
operation!(SetRules: Allowed => RulesSet, "programs.set_rules", "Set allowed programs", "Decides which programs people in this organization may connect. Programs that are connected and no longer allowed are disconnected at once.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProgramRulesSet")]
pub struct RulesSet {
    /// How many programs this disconnected.
    pub disconnected: usize,
}
impl Command for SetRules {
    fn run(tx: &mut Tx, i: Allowed) -> Result<RulesSet, Fault> {
        tx.require(&Scope::org(), Level::Manage)?;
        if let Some(bad) = i.hosts.iter().flatten().find(|h| host_of(&format!("https://{h}")) != Some(h)) {
            return Err(Fault::invalid(format!("{bad} is not a host. Write it like example.com, in lower case.")));
        }
        if i.hosts.as_ref().is_some_and(|h| h.len() > 200) {
            return Err(Fault::invalid("Give at most 200 hosts."));
        }
        tx.put(&Kept { rules: i.clone() })?;
        tx.emit(&Scope::org(), "program_rules:all", &RulesChanged {})?;
        let all =
            tx.as_system("the rule is for everyone", |v| Ok(v.list::<Connection>(&(), None, usize::MAX)?.items))?;
        let out: Vec<Connection> = all.into_iter().filter(|c| !i.lets(c.host.as_deref())).collect();
        out.iter().try_for_each(|c| end(tx, c, Why::NotAllowed))?;
        Ok(RulesSet { disconnected: out.len() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_go_only_where_a_program_is() {
        for good in [
            "https://example.com/back",
            "http://127.0.0.1:3000/callback",
            "http://localhost/callback",
            "http://[::1]:9/x",
            "cursor://anysphere.cursor/callback",
        ] {
            assert!(back_is_sound(good), "{good}");
        }
        for bad in [
            "http://example.com/back",
            "https://example.com@evil.example/",
            "http://localhost.evil.example/",
            "http://127.0.0.1@evil.example/",
            "http://localhost:80@evil.example/",
            "javascript://x/%0aalert(1)",
            "data://x",
            "https://example.com/#part",
            "https:///x",
            "mailto:a@example.com",
            "",
        ] {
            assert!(!back_is_sound(bad), "{bad}");
        }
        assert!(same_place("http://127.0.0.1:1/cb", "http://127.0.0.1:65000/cb"));
        assert!(!same_place("http://127.0.0.1:1/cb", "http://127.0.0.1:1/other"));
        assert!(!same_place("http://127.0.0.1:1/cb", "http://localhost:1/cb"));
        assert!(!same_place("https://example.com:1/cb", "https://example.com:2/cb"));
    }

    #[test]
    fn a_host_stands_for_what_is_under_it_only() {
        let a = Allowed { hosts: Some(vec!["example.com".into()]), local: false };
        assert!(a.lets(Some("example.com")) && a.lets(Some("a.example.com")));
        assert!(!a.lets(Some("badexample.com")) && !a.lets(Some("example.com.evil")) && !a.lets(None));
    }
}
