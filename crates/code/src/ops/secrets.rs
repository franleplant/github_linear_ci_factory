//! Seeing which credentials are in a repository, and allowing those that do no harm.

use super::{find, to_change};
use crate::secrets::{self, Credential, Whereabouts};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SecretsIn {
    pub repo: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SecretView {
    #[serde(flatten)]
    pub secret: Credential,
    /// The commit and file it came in with, as far as could be found.
    pub from: Whereabouts,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SecretsOut {
    /// Those that need something done come first.
    pub items: Vec<SecretView>,
}
operation!(FoundSecrets: SecretsIn => SecretsOut, "code.secrets", "Credentials in code", "Keys, tokens and passwords that are in the repository's history, with where they came in. The credentials themselves are not shown. Replace each at the service it is for, because everyone who can read the code has it.");
impl Query for FoundSecrets {
    fn run(v: &View, i: SecretsIn) -> Result<SecretsOut, Fault> {
        let repo = find(v, &i.repo)?;
        v.require(&repo.scope(), Level::Write)?;
        let mut all = v.list::<Credential>(&(&repo.id,), None, 500)?.items;
        all.sort_by_key(|s| (s.allowed.is_some(), std::cmp::Reverse(s.at)));
        let s = repo.reader(v)?;
        let objects = all.iter().filter_map(|c| c.seen.as_ref()).map(|f| f.object).collect();
        let origins = secrets::origins(v, &repo, &s, objects)?;
        let from = |c: &Credential| c.seen.as_ref().and_then(|f| origins.get(&f.object)).cloned().unwrap_or_default();
        let items = all.into_iter().map(|secret| SecretView { from: from(&secret), secret }).collect();
        Ok(SecretsOut { items })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AllowSecretIn {
    pub repo: String,
    /// The code of the credential, from the refusal or from `code.secrets`. A refusal of several
    /// also has one code that stands for exactly those.
    pub secret: String,
    /// Why it does no harm, such as that it was replaced or is only for a test.
    pub reason: String,
}
operation!(AllowSecret: AllowSecretIn => Credential, "code.allow_secret", "Allow credential", "Lets a credential be in the repository, or all of those that one push brought, with a reason that stays on record. For what was replaced, or opens nothing. Needs manage access.");
impl Command for AllowSecret {
    fn run(tx: &mut Tx, i: AllowSecretIn) -> Result<Credential, Fault> {
        let repo = to_change(tx, &i.repo, Level::Manage)?;
        let (id, reason) = (i.secret.trim(), i.reason.trim());
        if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Fault::invalid(
                "Give the code of the credential: the 16 characters in brackets in the refusal.",
            ));
        }
        if reason.is_empty() || reason.len() > 2000 {
            return Err(Fault::invalid("Say why it does no harm, in up to 2,000 characters."));
        }
        secrets::allow(tx, &repo, id, reason)
    }
}
