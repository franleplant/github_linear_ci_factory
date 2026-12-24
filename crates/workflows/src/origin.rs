//! Where a file came from (CI-11): a signed statement for each file that a step kept, in the form
//! that others already read: an in-toto statement with SLSA provenance, in a DSSE envelope.
//!
//! It is made once, when the step succeeds, and outlives the file and the run's text. What the image
//! was is the word of the machine that did the step. Everything else Plumbline knows itself.

use crate::engine::{Attempt, Doing};
use crate::kept::Artifact;
use crate::ops::{Nothing, operation};
use crate::runners::Work;
use crate::vault::{PublicKey, Vault};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use kernel::log::sha256_hex;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Find>().query::<Keys>()
}

const MEDIA: &str = "application/vnd.in-toto+json";

/// An image that a step ran in, or that of a service it used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UsedImage")]
pub struct UsedImage {
    pub name: String,
    /// `sha256:` and the digest that the name stood for.
    pub digest: String,
}

/// What a step made, and the signed statement about it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "BuildOrigin")]
pub struct Origin {
    /// The SHA-256 of the file, in hexadecimal.
    pub hash: String,
    pub run: String,
    pub at: u64,
    pub item: u64,
    pub name: String,
    pub place: Scope,
    pub made_at: u64,
    pub envelope: Envelope,
}
impl Record for Origin {
    const TABLE: &'static str = "build_origin";
    type Key = (String, u64, u64, String);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.at, self.item, self.name.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("hash", (&self.hash, u64::MAX - self.made_at))]
    }
}
/// A DSSE envelope, as `cosign` and others read it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(rename = "OriginEnvelope")]
pub struct Envelope {
    pub payload_type: String,
    /// The statement, in base64.
    pub payload: String,
    pub signatures: Vec<Signature>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OriginSignature")]
pub struct Signature {
    pub keyid: String,
    /// Ed25519, in base64.
    pub sig: String,
}

/// What is signed: the kind and the statement, each with its length, so that neither can pass for
/// part of the other.
fn signed_bytes(media: &str, payload: &[u8]) -> Vec<u8> {
    let mut all = format!("DSSEv1 {} {media} {} ", media.len(), payload.len()).into_bytes();
    all.extend(payload);
    all
}
fn seal(vault: &Vault, statement: &Value) -> Envelope {
    let payload = statement.to_string().into_bytes();
    let (keyid, sig) = vault.sign(&signed_bytes(MEDIA, &payload));
    Envelope {
        payload_type: MEDIA.into(),
        payload: STANDARD.encode(payload),
        signatures: vec![Signature { keyid, sig: STANDARD.encode(sig) }],
    }
}
/// The statement, if one of these keys signed exactly this.
pub fn opened(keys: &[PublicKey], e: &Envelope) -> Option<Value> {
    let payload = STANDARD.decode(&e.payload).ok()?;
    let bytes = signed_bytes(&e.payload_type, &payload);
    let good = |s: &Signature| {
        let sig = STANDARD.decode(&s.sig).ok()?;
        keys.iter().find(|k| k.id == s.keyid)?.verifies(&bytes, &sig).then_some(())
    };
    e.signatures.iter().find_map(good)?;
    serde_json::from_slice(&payload).ok().filter(|_| e.payload_type == MEDIA)
}

fn digest(hash: &str) -> Value {
    json!({ "sha256": hash.strip_prefix("sha256:").unwrap_or(hash) })
}

/// A step succeeded. Says where each file that it kept came from.
pub(crate) fn state(
    tx: &mut Tx,
    doing: &Doing,
    i: usize,
    a: &Attempt,
    work: &Work,
    machine: &str,
    images: &[UsedImage],
) -> Result<(), Fault> {
    let kept = tx.list::<Artifact>(&(&a.run, a.at, a.item), None, usize::MAX)?.items;
    let Ok(vault) = tx.service::<Vault>() else { return Ok(()) };
    let kept: Vec<_> = kept.into_iter().filter(|k| k.attempt == a.attempt).collect();
    if kept.is_empty() {
        return Ok(());
    }
    let (run, s) = (&doing.run, &doing.steps[i]);
    let text = match run.trial.as_ref().filter(|t| t.changed) {
        Some(_) => serde_json::to_string(&doing.d)?,
        None => crate::engine::version(tx, &run.workflow, run.version)?.text,
    };
    let before = crate::reuse::for_steps(tx, run)?;
    // Servers can hold several organizations, and sign for all of them with one key.
    let realm = tx.realm().to_owned();
    let urn = |what: String| format!("urn:forge:{realm}:{what}");
    let mut from: Vec<Value> = Vec::new();
    if let Some(c) = &work.contents {
        from.push(json!({ "uri": urn(format!("repo:{}", c.repo)), "digest": { "gitCommit": c.commit } }));
    }
    from.extend(images.iter().map(|u| json!({ "uri": format!("docker://{}", u.name), "digest": digest(&u.digest) })));
    for (name, file) in &work.take {
        if let Some(b) = before.iter().find(|b| b.file == *file) {
            let uri = urn(format!("run:{}#step-{}-{}", b.run, b.at, b.item));
            from.push(json!({ "name": name, "uri": uri, "digest": digest(&b.hash) }));
        }
    }
    let definition = json!({
        "buildType": "urn:forge:workflow-step:v1",
        "externalParameters": {
            "workflow": {
                "id": run.workflow, "version": run.version, "path": doing.workflow.path,
                "digest": digest(&sha256_hex(text.as_bytes())),
            },
            "event": { "kind": run.cause.event["kind"], "subject": run.cause.event["subject"] },
            "inputs": run.inputs,
            "step": s.id,
            "each": s.each,
            "command": work.command,
            "env": work.env,
        },
        "internalParameters": {
            "size": work.size, "reach": work.reach, "secrets": work.secrets, "prove": work.prove, "untrusted": run.untrusted,
            "test": run.trial.is_some(),
        },
        "resolvedDependencies": from,
    });
    let details = json!({
        "builder": { "id": urn(format!("machine:{machine}")) },
        "metadata": {
            "invocationId": urn(format!("run:{}#step-{}-{}-{}", a.run, a.at, a.item, a.attempt)),
            "startedOn": s.started_at.map(moment), "finishedOn": moment(tx.now()),
        },
    });
    // The step's files have one statement each, so that whoever has one learns of no other.
    for k in kept {
        let statement = json!({
            "_type": "https://in-toto.io/Statement/v1",
            "subject": [{ "name": k.name, "digest": digest(&k.hash) }],
            "predicateType": "https://slsa.dev/provenance/v1",
            "predicate": { "buildDefinition": definition, "runDetails": details },
        });
        let o = Origin {
            hash: k.hash,
            run: k.run,
            at: k.at,
            item: k.item,
            name: k.name,
            place: k.place,
            made_at: tx.now(),
            envelope: seal(vault, &statement),
        };
        tx.put(&o)?;
    }
    Ok(())
}

/// Milliseconds since 1970 as RFC 3339, which these statements use.
fn moment(at: u64) -> String {
    let (days, ms) = (at / 86_400_000, at % 86_400_000);
    // From days to a date, by Howard Hinnant's method, for years after 1970.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + u64::from(month <= 2);
    let (h, m, s) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
    format!("{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}Z")
}

operation!(Find: FindIn => Found, "origin.find", "Where a file came from", "The signed statements about a file, by its SHA-256: the code, the step, the image and the machine that made it. They stay when the file is gone.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OriginFindIn")]
pub struct FindIn {
    /// The SHA-256 of the file, in hexadecimal.
    pub hash: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OriginFound")]
pub struct Found {
    /// Newest first. None if no step here made this file, or if you cannot see where it was made.
    pub items: Vec<Stated>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OriginStated")]
pub struct Stated {
    pub run: String,
    pub at: u64,
    pub item: u64,
    pub name: String,
    pub made_at: u64,
    /// The statement in the envelope. Left out if the signature does not fit it any more.
    pub statement: Option<BTreeMap<String, Value>>,
    pub envelope: Envelope,
}
impl Query for Find {
    fn run(v: &View, i: FindIn) -> Result<Found, Fault> {
        let hash = i.hash.trim().to_ascii_lowercase();
        let hash = hash.strip_prefix("sha256:").unwrap_or(&hash);
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Fault::invalid("Give the SHA-256 of the file: 64 hexadecimal characters."));
        }
        let keys = v.service::<Vault>().map(Vault::public).unwrap_or_default();
        let state = |o: Origin| Stated {
            statement: opened(&keys, &o.envelope).and_then(|s| serde_json::from_value(s).ok()),
            run: o.run,
            at: o.at,
            item: o.item,
            name: o.name,
            made_at: o.made_at,
            envelope: o.envelope,
        };
        Ok(Found { items: v.by::<Origin>("hash", &(hash,), None, 50)?.items.into_iter().map(state).collect() })
    }
}

operation!(Keys: Nothing => KeysOut, "origin.keys", "Keys for build statements", "The public keys that statements about files are signed with, to check them without Plumbline.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OriginKeys")]
pub struct KeysOut {
    /// The one in use first. The others signed earlier statements.
    pub items: Vec<KeyOut>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OriginKey")]
pub struct KeyOut {
    pub id: String,
    /// Ed25519, as a PEM file.
    pub pem: String,
}
impl Query for Keys {
    fn run(v: &View, _: Nothing) -> Result<KeysOut, Fault> {
        let keys = v.service::<Vault>().map(Vault::public).unwrap_or_default();
        Ok(KeysOut { items: keys.into_iter().map(|k| KeyOut { pem: k.pem(), id: k.id }).collect() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_moment_is_written_as_others_read_it() {
        for (at, text) in [
            (0, "1970-01-01T00:00:00Z"),
            (951_782_400_000, "2000-02-29T00:00:00Z"),
            (1_798_004_566_434, "2026-12-23T05:42:46Z"),
            (4_107_542_399_999, "2100-02-28T23:59:59Z"),
        ] {
            assert_eq!(moment(at), text);
        }
    }

    proptest! {
        /// Any changed character of the envelope is noticed, and so is another server's key.
        #[test]
        fn a_statement_opens_only_as_it_was_signed(name in "\\PC{0,40}", at in 0usize..4000, which in 0..4) {
            let vault = Vault::new(vec![[7; 32]]).unwrap();
            let statement = json!({ "subject": [{ "name": name }] });
            let e = seal(&vault, &statement);
            prop_assert_eq!(opened(&vault.public(), &e), Some(statement.clone()));
            // After a change of keys, the old one still opens.
            let later = Vault::new(vec![[8; 32], [7; 32]]).unwrap();
            prop_assert_eq!(opened(&later.public(), &e), Some(statement));
            prop_assert_eq!(opened(&Vault::new(vec![[8; 32]]).unwrap().public(), &e), None);
            let mut changed = e.clone();
            let text = match which {
                0 => &mut changed.payload_type,
                1 => &mut changed.payload,
                2 => &mut changed.signatures[0].keyid,
                _ => &mut changed.signatures[0].sig,
            };
            let at = at % text.len();
            let other = if text.as_bytes()[at] == b'A' { "B" } else { "A" };
            text.replace_range(at..=at, other);
            prop_assert_eq!(opened(&vault.public(), &changed), None);
        }
    }
}
