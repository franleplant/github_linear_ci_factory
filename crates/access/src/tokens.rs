use crate::instead::{self, What};
use crate::model::*;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What is shown of a token. Its secret is never kept.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TokenInfo {
    /// Names the token, here and beside everything done with it.
    pub client: String,
    pub name: String,
    /// Whom it signs in as.
    pub member: String,
    pub caps: Vec<Caps>,
    /// Milliseconds since 1970, as are the others.
    pub expires: Option<u64>,
    pub created: u64,
    /// To within five minutes.
    pub last_used: Option<u64>,
    /// It runs out soon, or did so in the last week, and can still work longer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub runs_out: bool,
}
impl From<Token> for TokenInfo {
    fn from(t: Token) -> Self {
        TokenInfo {
            client: t.client(),
            name: t.name,
            member: t.member,
            caps: t.caps,
            expires: t.expires,
            created: t.created,
            last_used: t.last_used,
            runs_out: false,
        }
    }
}

/// Whether the actor answers for a member's tokens and keys: their own, or those of an agent they,
/// or a team they are in, sponsor.
pub fn answers_for(view: &View, member: &str) -> Result<bool, Fault> {
    let me = view.actor().member.clone();
    if member == me {
        return Ok(true);
    }
    view.as_system("only whether they sponsor it", |v| {
        Ok(match v.get::<Member>(&member.to_owned())?.filter(Member::is_agent).and_then(|a| a.sponsor) {
            Some(Subject::Member(s)) => s == me,
            Some(Subject::Team(t)) => {
                v.is_in_team(&me, &t)? && v.get::<Member>(&me)?.is_some_and(|m| m.is_active_person())
            }
            None => false,
        })
    })
}

/// When the token that the actor signed in with expires. What is made with it to sign in with
/// lasts no longer than it.
pub fn ends(view: &View) -> Result<Option<u64>, Fault> {
    let Some(c) = view.actor().client.clone() else { return Ok(None) };
    Ok(view.by::<Token>("client", &(c,), None, 1)?.items.pop().and_then(|t| t.expires))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TokensIn {
    /// You, if left out, or an agent you answer for.
    #[serde(default)]
    pub member: Option<String>,
}
operation!(Tokens: TokensIn => Vec<TokenInfo>, "access.tokens", "Access tokens", "Access tokens of you or an agent you answer for: what each is limited to and when it was last used.");
impl Query for Tokens {
    fn run(view: &View, i: TokensIn) -> Result<Vec<TokenInfo>, Fault> {
        let member = i.member.unwrap_or_else(|| view.actor().member.clone());
        view.require(&Scope::member(&view.actor().member), Level::Read)?;
        if !answers_for(view, &member)? {
            return Err(Fault::not_found("such member"));
        }
        let all = view.as_system("decided above", |v| v.by::<Token>("member", &(&member,), None, 1000))?;
        let now = view.now();
        let runs_out = |t: &Token| t.expires.is_some_and(|e| rules::access::is_ending(t.created, e, now));
        let shown =
            |t: Token| Ok(TokenInfo { runs_out: runs_out(&t) && !of_a_program(&makers(view, &t)?), ..t.into() });
        all.items.into_iter().filter(|t| t.connection.is_none()).map(shown).collect()
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AddTokenIn {
    pub name: String,
    /// SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes. Whoever makes
    /// the token keeps the secret. Plumbline never sees it.
    pub hash: String,
    /// The member it signs in as: you, or an agent you answer for. You, if left out.
    #[serde(default)]
    pub member: Option<String>,
    /// What it is limited to. Everything the member can do, if left out.
    #[serde(default)]
    pub caps: Option<Caps>,
    /// Milliseconds since 1970.
    #[serde(default)]
    pub expires: Option<u64>,
}
operation!(AddToken: AddTokenIn => TokenInfo, "access.add_token", "Create access token", "Creates a token for signing in from a program, limited to what you choose. It never does more than the member can, and what it does is shown as done by it.");
impl Command for AddToken {
    fn run(tx: &mut Tx, i: AddTokenIn) -> Result<TokenInfo, Fault> {
        let name = named(&i.name)?;
        if !is_hash(&i.hash) {
            return Err(Fault::invalid("Give the hash as a SHA-256 in lower-case hexadecimal."));
        }
        if tx.is_taken::<Token>(&i.hash)? {
            return Err(Fault::conflict("This token already exists. Create one with another secret."));
        }
        let me = tx.actor().clone();
        if me.asked_by.is_some() || me.audience.is_some() || me.run.is_some() {
            return Err(forbidden("A run cannot create access tokens that outlive it. Ask a person to create one."));
        }
        tx.require(&Scope::member(&me.member), Level::Write)?;
        let member = i.member.unwrap_or_else(|| me.member.clone());
        if !answers_for(tx, &member)? {
            return Err(forbidden("You can create tokens for yourself and for agents you answer for."));
        }
        if i.expires.is_some_and(|e| e <= tx.now()) {
            return Err(Fault::invalid("This token would already have expired. Give a later date."));
        }
        let mut caps = me.caps;
        caps.extend(i.caps);
        let expires = [i.expires, ends(tx)?].into_iter().flatten().min();
        let t = Token {
            hash: i.hash,
            member: member.clone(),
            name: name.clone(),
            caps,
            expires,
            created: tx.now(),
            last_used: None,
            made_by: me.client,
            for_run: None,
            connection: None,
            may_end: false,
        };
        let client = t.client();
        tx.as_system("decided above", |tx| {
            tx.put(&t)?;
            tx.put(&Client { id: client.clone(), name, member: member.clone() })
        })?;
        tx.emit(&Scope::member(&member), &subject(&member), &TokenAdded { client })?;
        Ok(t.into())
    }
}

/// The longest that a token is given at once.
const LONGEST: u32 = 365;
const DAY: u64 = 86_400_000;
/// One that was not used for so long is not missed.
const USED: u64 = 14 * DAY;

/// The tokens that one was made through, the nearest first. The last was made by a person.
fn makers(v: &View, t: &Token) -> Result<Vec<Token>, Fault> {
    let mut all: Vec<Token> = Vec::new();
    while let Some(m) = all.last().unwrap_or(t).made_by.clone() {
        // A connected program has several, one after the other, which are all as short.
        match v.as_system("only when it ends", |v| Ok(v.by::<Token>("client", &(&m,), None, 1)?.items.pop()))? {
            Some(m) => all.push(m),
            None => break,
        }
    }
    Ok(all)
}
/// Whether it ends with a connected program, which nobody can let work longer.
fn of_a_program(makers: &[Token]) -> bool {
    makers.iter().any(|m| m.connection.is_some())
}

/// An access token that runs out.
pub struct Ending {
    pub token: Token,
    /// Whether it can work longer, if all here that can are kept at once. Not if the one it was made with ends no
    /// later and is not among them.
    pub can_stay: bool,
}

/// The access tokens that run out soon, or did so in the last days, and were in use until then: yours and those
/// of agents you answer for, also for someone who let you, what ends first in front. Without those of which someone said that they may end, and those
/// that a connected program made for itself, which last an hour.
pub fn ending(view: &View) -> Result<Vec<Ending>, Fault> {
    let (me, now) = (view.actor().member.clone(), view.now());
    // As in the list of them.
    if view.level(&Scope::member(&me))? < Level::Read {
        return Ok(vec![]);
    }
    view.as_system("only those of members they answer for", |v| {
        let Some(who) = v.get::<Member>(&me)?.filter(Member::is_active_person) else { return Ok(vec![]) };
        let mut members = Vec::new();
        for m in instead::sponsored(v, &me)? {
            if !instead::is_handed_over(v, &m.id)? {
                members.push(m);
            }
        }
        for a in instead::others(v)? {
            if instead::stands_in(v, &a)?.is_some() {
                members.extend(v.get::<Member>(&a)?);
            }
        }
        members.push(who);
        let mut all = Vec::new();
        for m in members {
            all.extend(v.by::<Token>("member", &(&m.id,), None, 1000)?.items.into_iter().filter(|t| {
                let in_use = |end: u64| t.last_used.is_some_and(|u| u + USED > now.min(end));
                let soon = |end: u64| rules::access::is_ending(t.created, end, now) && in_use(end);
                t.connection.is_none() && !t.may_end && t.expires.is_some_and(soon)
            }));
        }
        let mut each = Vec::new();
        for t in all {
            let makers = makers(v, &t)?;
            if !of_a_program(&makers) {
                each.push((makers, t));
            }
        }
        // None ends after the one it was made with, so that one comes first.
        each.sort_by_key(|(m, t)| (t.expires, m.len(), t.hash.clone()));
        each.dedup_by(|a, b| a.1.hash == b.1.hash);
        let mut stay = std::collections::BTreeSet::new();
        Ok(each
            .into_iter()
            .map(|(makers, token)| {
                let later = |m: &Token| m.expires.is_none_or(|e| Some(e) > token.expires);
                let can_stay = makers.first().is_none_or(|m| later(m) || stay.contains(&m.hash));
                if can_stay {
                    stay.insert(token.hash.clone());
                }
                Ending { token, can_stay }
            })
            .collect())
    })
}

/// Tokens that the actor answers for, or decides about for someone who let them, each once.
fn answered_for(tx: &mut Tx, clients: &[String]) -> Result<Vec<Token>, Fault> {
    tx.require(&Scope::member(&tx.actor().member.clone()), Level::Write)?;
    if clients.is_empty() || clients.len() > 100 {
        return Err(Fault::invalid("Name between 1 and 100 access tokens."));
    }
    let mut all = Vec::new();
    for c in clients.iter().collect::<std::collections::BTreeSet<_>>() {
        let t = tx.as_system("whether they may is decided before anything is said", |v| {
            Ok(v.by::<Token>("client", &(c,), None, 1)?.items.pop())
        })?;
        match t {
            Some(t)
                if t.connection.is_none()
                    && t.for_run.is_none()
                    && (answers_for(tx, &t.member)? || instead::stands_in(tx, &t.member)?.is_some()) =>
            {
                all.push(t);
            }
            _ => return Err(Fault::not_found("such token")),
        }
    }
    Ok(all)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KeepTokensIn {
    /// Which ones, as `client` in the list of access tokens names them.
    pub clients: Vec<String>,
    /// For how many days from now, up to 365.
    pub days: u32,
}
operation!(KeepTokens: KeepTokensIn => Vec<TokenInfo>, "access.keep_tokens", "Let access tokens work longer", "Lets access tokens of yours, or of agents you answer for or decide about for someone who is away, work longer with the same secret, so nothing changes in the programs that use them. That also works for a week after they ran out. They can do no more than before.", NEEDS_PERSON);
impl Command for KeepTokens {
    fn run(tx: &mut Tx, i: KeepTokensIn) -> Result<Vec<TokenInfo>, Fault> {
        if i.days == 0 || i.days > LONGEST {
            return Err(Fault::invalid("Give between 1 and 365 days."));
        }
        let mut all = Vec::new();
        for t in answered_for(tx, &i.clients)? {
            all.push((makers(tx, &t)?, t));
        }
        // One that was made with another lasts no longer than that, so the other goes first.
        all.sort_by_key(|(makers, _)| makers.len());
        let mut kept = Vec::new();
        for (before, mut t) in all {
            let Some(until) = t.expires else {
                return Err(Fault::conflict(format!("“{}” works until it is revoked.", t.name)));
            };
            if of_a_program(&before) {
                return Err(Fault::conflict(format!(
                    "“{}” was made by a connected program, and ends with what that has. Create a new one.",
                    t.name
                )));
            }
            // Read again, because it may just have been kept.
            let maker = makers(tx, &t)?.first().and_then(|m| m.expires);
            let (now, more) = (tx.now(), u64::from(i.days) * DAY);
            let Some(then) = rules::access::works_until(until, maker, more, now) else {
                return Err(Fault::conflict(if now >= until.saturating_add(rules::access::ENDING) {
                    format!("“{}” ran out more than a week ago. Create a new one.", t.name)
                } else if until >= now.saturating_add(more) {
                    format!("“{}” works longer than that already.", t.name)
                } else {
                    format!(
                        "“{}” was made with another access token, which ends no later. Let that one work longer first, or create a new one.",
                        t.name
                    )
                }));
            };
            (t.expires, t.may_end) = (Some(then), false);
            tx.as_system("decided above", |tx| tx.put(&t))?;
            let what = TokenKept { client: t.client(), until: then };
            tx.emit(&Scope::member(&t.member), &subject(&t.member), &what)?;
            instead::decided(tx, &t.member, What::KeptToken)?;
            kept.push(t.into());
        }
        Ok(kept)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LetTokensEndIn {
    /// Which ones, as `client` in the list of access tokens names them.
    pub clients: Vec<String>,
}
operation!(LetTokensEnd: LetTokensEndIn => Nothing, "access.let_tokens_end", "Let access tokens run out", "Says that access tokens of yours, or of agents you answer for or decide about for someone who is away, may run out when their time is over. The inbox no longer asks about them. Until then they go on working.", NEEDS_PERSON);
impl Command for LetTokensEnd {
    fn run(tx: &mut Tx, i: LetTokensEndIn) -> Result<Nothing, Fault> {
        for mut t in answered_for(tx, &i.clients)?.into_iter().filter(|t| !t.may_end) {
            t.may_end = true;
            tx.as_system("decided above", |tx| tx.put(&t))?;
            tx.emit(&Scope::member(&t.member), &subject(&t.member), &TokenMayEnd { client: t.client() })?;
            instead::decided(tx, &t.member, What::LetTokenEnd)?;
        }
        Ok(Nothing {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RevokeTokenIn {
    pub client: String,
}
operation!(RevokeToken: RevokeTokenIn => Nothing, "access.revoke_token", "Revoke access token", "Stops an access token, and any made with it, from working at once. Administrators can revoke anyone's.", DESTRUCTIVE);
impl Command for RevokeToken {
    fn run(tx: &mut Tx, i: RevokeTokenIn) -> Result<Nothing, Fault> {
        tx.require(&Scope::member(&tx.actor().member.clone()), Level::Write)?;
        let find = |tx: &View, index: &'static str, c: &str| {
            tx.as_system("whether they may is decided before anything is said", |v| {
                Ok(v.by::<Token>(index, &(c,), None, usize::MAX)?.items)
            })
        };
        let allowed = |tx: &View, t: &Token| {
            Ok::<_, Fault>(answers_for(tx, &t.member)? || tx.level(&Scope::org())? >= Level::Manage)
        };
        let left = find(tx, "client", &i.client)?;
        if left.is_empty() || !allowed(tx, &left[0])? {
            return Err(Fault::not_found("such token"));
        }
        if left[0].connection.is_some() {
            return Err(Fault::conflict(
                "This is a connected program, and not a token of its own. Remove it with programs.remove.",
            ));
        }
        revoke(tx, &i.client)?;
        Ok(Nothing {})
    }
}
/// Revokes a token, and those made with it. Whether that is allowed is decided before.
pub(crate) fn revoke(tx: &mut Tx, client: &str) -> Result<(), Fault> {
    tx.as_system("decided before, and tokens made with it go too", |tx| {
        let mut left = tx.by::<Token>("client", &(client,), None, usize::MAX)?.items;
        while let Some(t) = left.pop() {
            left.extend(tx.by::<Token>("made_by", &(&t.client(),), None, usize::MAX)?.items);
            tx.remove(&t)?;
            tx.emit(&Scope::member(&t.member), &subject(&t.member), &TokenRevoked { client: t.client() })?;
        }
        Ok(())
    })
}
