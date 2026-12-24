use super::life::meant;
use super::repos::{give_name, may_start};
use super::{find, to_change};
use crate::model::*;
use crate::transfer::{Arrival, LASTS, Offer, State};
use ::access::model::Nothing;
use kernel::log::sha256_hex;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OfferIn {
    pub repo: String,
    /// SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes. You keep the
    /// secret. The code to give to the new owner is the name of this organization in addresses, a
    /// dot, and the secret.
    pub hash: String,
    /// The name of the repository, to confirm that you mean this one.
    pub confirm: String,
}
/// That a repository can be taken over by whoever has the code.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Offered {
    pub by: Author,
    /// Milliseconds since 1970, as is the other.
    pub at: u64,
    /// When the code stops working.
    pub until: u64,
}
impl From<Offer> for Offered {
    fn from(o: Offer) -> Self {
        Offered { by: o.by, at: o.at, until: o.until }
    }
}
operation!(OfferTransfer: OfferIn => Offered, "code.offer_transfer", "Transfer repository", "Makes a code with which someone in another organization can take a repository over, within 7 days. Once they do, it is theirs: code, branches, releases and rules move, old addresses lead there, and nobody here can change it. Pull requests and tickets stay here, and open pull requests are closed.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for OfferTransfer {
    fn run(tx: &mut Tx, i: OfferIn) -> Result<Offered, Fault> {
        let r = find(tx, &i.repo)?;
        crate::fix::no_copy(tx, &r.id)?;
        tx.require(&r.scope(), Level::Manage)?;
        tx.allow(Action::ChangeAccess, &r.scope())?;
        if r.state == RepoState::Moved {
            return Err(super::closed(tx, &r)?);
        }
        meant(&r, &i.confirm)?;
        if i.hash.len() != 64 || !i.hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(Fault::invalid("Give the hash as a SHA-256 in lower-case hexadecimal."));
        }
        let (by, at) = (tx.actor().author(), tx.now());
        // An earlier code stops working.
        let o = Offer { repo: r.id.clone(), hash: i.hash, by, at, until: at + LASTS, taken: None, archived: false };
        tx.put(&o)?;
        tx.emit(&r.scope(), &r.subject(), &TransferOffered { repo: r.id.clone(), open: true })?;
        Ok(o.into())
    }
}

fn open_offer(v: &View, r: &Repo) -> Result<Option<Offer>, Fault> {
    Ok(v.get::<Offer>(&r.id)?.filter(|o| o.taken.is_none() && o.until > v.now()))
}
operation!(GetOffer: super::repos::Which => Option<Offered>, "code.offered_transfer", "Offered transfer", "Whether a repository can be taken over by another organization right now, and who offered that. For those who manage it.");
impl Query for GetOffer {
    fn run(v: &View, i: super::repos::Which) -> Result<Option<Offered>, Fault> {
        let r = find(v, &i.repo)?;
        v.require(&r.scope(), Level::Manage)?;
        Ok(open_offer(v, &r)?.map(Into::into))
    }
}
operation!(CancelTransfer: super::repos::Which => Nothing, "code.cancel_transfer", "Cancel transfer", "Makes the code for taking over a repository useless. Nothing changes if nobody used it yet.");
impl Command for CancelTransfer {
    fn run(tx: &mut Tx, i: super::repos::Which) -> Result<Nothing, Fault> {
        let r = to_change(tx, &i.repo, Level::Manage)?;
        if let Some(o) = open_offer(tx, &r)? {
            tx.remove(&o)?;
            tx.emit(&r.scope(), &r.subject(), &TransferOffered { repo: r.id.clone(), open: false })?;
        }
        Ok(Nothing {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TakeOverIn {
    /// As you got it from whoever gives the repository away.
    pub code: String,
    /// What it is called here.
    pub name: String,
}
operation!(TakeOver: TakeOverIn => Arrival, "code.take_over", "Take over repository", "Brings a repository here from another organization, with the code that someone who manages it there gave you. You manage it, and only those you invite see it. Its workflows start only once someone accepts them. Look at code.arrivals to see when it is here.", NEEDS_PERSON);
impl Command for TakeOver {
    fn run(tx: &mut Tx, i: TakeOverIn) -> Result<Arrival, Fault> {
        may_start(tx)?;
        let (from, secret) = i.code.trim().split_once('.').filter(|c| c.1.len() >= 32).ok_or_else(|| {
            Fault::invalid("This is not a whole code. It is a name, a dot, and many letters and digits.")
        })?;
        let repo = tx.new_id();
        let name = tx.as_system("it is kept for this one until it is here", |tx| give_name(tx, &repo, &i.name))?;
        let hash = sha256_hex(secret.as_bytes());
        let a = Arrival {
            repo,
            name,
            from: from.into(),
            hash,
            by: tx.actor().author(),
            at: tx.now(),
            state: State::OnItsWay,
        };
        tx.put(&a)?;
        Ok(Arrival { hash: String::new(), ..a })
    }
}
operation!(Arrivals: Nothing => Vec<Arrival>, "code.arrivals", "Repositories on their way", "The repositories you took over from other organizations lately, and whether they are here.");
impl Query for Arrivals {
    fn run(v: &View, _: Nothing) -> Result<Vec<Arrival>, Fault> {
        let mine = v.by::<Arrival>("by", &(&v.actor().member,), None, 20)?.items;
        Ok(mine.into_iter().map(|a| Arrival { hash: String::new(), ..a }).collect())
    }
}
