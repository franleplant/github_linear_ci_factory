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
        Ok(all.items.into_iter().filter(|t| t.connection.is_none()).map(Into::into).collect())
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
