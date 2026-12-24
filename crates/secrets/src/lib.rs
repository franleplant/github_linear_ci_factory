//! Recognises credentials in files (CODE-13).
//!
//! Only what can be told for certain by its form: keys that their makers gave a mark of their own,
//! private keys, and passwords in addresses and in settings whose name says what they are. What is
//! found is never shown or kept. It is known by the start of its SHA-256.

use aho_corasick::{AhoCorasick, AhoCorasickKind};
use regex::bytes::{Regex, RegexBuilder};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::sync::LazyLock;

/// Goes up when a form is added, so that what was looked through before is looked through again.
pub const VERSION: u64 = 1;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Found {
    /// The same wherever the same credential is.
    pub id: String,
    /// What it is, as in "an AWS access key".
    pub kind: &'static str,
    /// Counted from 1.
    pub line: u32,
}

/// What each is called, what is in every one of them, and how it looks. Only a file with such a mark
/// in it is looked at more closely, which most are without. The credential is the group called `s`, or all of it.
const FORMS: &[(&str, &[&str], &str)] = &[
    ("an AWS access key", &["AKIA", "ASIA"], r"\b(?:AKIA|ASIA)[A-Z2-7]{16}\b"),
    (
        "an AWS secret key",
        &["aws"],
        r#"(?i:aws_?secret_?(?:access_?)?key)["']?\s{0,3}(?:=>|[:=])\s{0,3}["']?(?P<s>[A-Za-z0-9/+]{40})(?:[^A-Za-z0-9/+=]|$)"#,
    ),
    (
        "a GitHub token",
        &["ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_"],
        r"\b(?:gh[pousr]_[A-Za-z0-9]{36,255}|github_pat_[A-Za-z0-9_]{60,255})\b",
    ),
    (
        "a GitLab token",
        &["glpat-", "glptt-", "glrt-", "gldt-", "glcbt-", "gloas-", "glsoat-", "glft-"],
        r"\bgl(?:pat|ptt|rt|dt|cbt|oas|soat|ft)-[A-Za-z0-9_-]{20,64}",
    ),
    (
        "a Slack token",
        &["xoxa-", "xoxb-", "xoxe-", "xoxo-", "xoxp-", "xoxr-", "xoxs-", "xapp-"],
        r"\bxox[abeoprs]-[A-Za-z0-9-]{20,250}|\bxapp-\d-[A-Za-z0-9-]{20,250}",
    ),
    (
        "a Slack webhook address",
        &["hooks.slack.com"],
        r"https://hooks\.slack\.com/(?:services|workflows)/[A-Za-z0-9/_-]{30,100}",
    ),
    (
        "a Discord webhook address",
        &["/api/webhooks/"],
        r"https://discord(?:app)?\.com/api/webhooks/\d{17,20}/[A-Za-z0-9_-]{60,80}",
    ),
    (
        "a Stripe key",
        &["sk_live_", "rk_live_", "whsec_"],
        r"\b(?:sk|rk)_live_[A-Za-z0-9]{20,250}\b|\bwhsec_[A-Za-z0-9]{32,100}\b",
    ),
    ("a Google API key", &["AIza"], r"\bAIza[A-Za-z0-9_-]{35}\b"),
    ("a Google sign-in secret", &["GOCSPX-"], r"\bGOCSPX-[A-Za-z0-9_-]{28}\b"),
    ("an npm token", &["npm_"], r"\bnpm_[A-Za-z0-9]{36}\b"),
    ("a PyPI token", &["pypi-AgE"], r"\bpypi-AgE[A-Za-z0-9_-]{50,400}"),
    ("a crates.io token", &["cio"], r"\bcio[A-Za-z0-9]{32}\b"),
    ("a RubyGems key", &["rubygems_"], r"\brubygems_[a-f0-9]{48}\b"),
    ("a Docker token", &["dckr_"], r"\bdckr_(?:pat|oat)_[A-Za-z0-9_-]{27,64}"),
    ("an Anthropic key", &["sk-ant-"], r"\bsk-ant-[a-z0-9]{4,10}-[A-Za-z0-9_-]{80,120}"),
    (
        "an OpenAI key",
        &["sk-"],
        r"\bsk-(?:proj|svcacct|admin)-[A-Za-z0-9_-]{40,250}|\bsk-[A-Za-z0-9]{20}T3BlbkFJ[A-Za-z0-9]{20}\b",
    ),
    ("a Hugging Face token", &["hf_"], r"\bhf_[A-Za-z]{34}\b"),
    ("a SendGrid key", &["SG."], r"\bSG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}\b"),
    ("a Mailgun key", &["key-"], r"\bkey-[a-f0-9]{32}\b"),
    ("a Twilio key", &["SK"], r"\bSK[a-f0-9]{32}\b"),
    ("a Telegram bot token", &[":AA"], r"\b\d{8,10}:AA[A-Za-z0-9_-]{33}\b"),
    ("a Shopify token", &["shpat_", "shpca_", "shppa_", "shpss_"], r"\bshp(?:at|ca|pa|ss)_[a-fA-F0-9]{32}\b"),
    ("a DigitalOcean token", &["_v1_"], r"\bdo[opr]_v1_[a-f0-9]{64}\b"),
    ("a Linear key", &["lin_"], r"\blin_(?:api|oauth)_[A-Za-z0-9]{40,64}\b"),
    ("a Terraform token", &[".atlasv1."], r"\b[A-Za-z0-9]{14}\.atlasv1\.[A-Za-z0-9_=-]{60,70}"),
    ("a Vault token", &["hvs.", "hvb.", "hvr."], r"\bhv[sbr]\.[A-Za-z0-9_-]{24,200}"),
    ("an Azure storage key", &["AccountKey="], r"\bAccountKey=(?P<s>[A-Za-z0-9+/]{86}==)"),
    ("an age private key", &["AGE-SECRET-KEY-1"], r"\bAGE-SECRET-KEY-1[0-9A-Z]{58}\b"),
    (
        "a private key",
        &["PRIVATE KEY"],
        r"-----BEGIN (?:[A-Z0-9]{1,12} ){0,2}PRIVATE KEY(?: BLOCK)?-----(?P<s>(?:\\[rn]|[\sA-Za-z0-9+/=:,.\-]){64,}?)-----END",
    ),
    (
        "a password in an address",
        &["://"],
        r#"\b(?:postgres(?:ql)?|mysql|mariadb|mongodb(?:\+srv)?|rediss?|amqps?|mssql|https?|ftp|ldaps?|smtps?)://[^\s:/@"'<>{}$]{0,64}:(?P<s>[^\s:/@"'<>{}$]{8,128})@[A-Za-z0-9.-]{3,}"#,
    ),
];

struct Forms {
    /// Finds all marks at once, whether they are written in capitals or not.
    marks: AhoCorasick,
    /// The form that each mark belongs to.
    of: Vec<usize>,
    each: Vec<Regex>,
}
static KNOWN: LazyLock<Option<Forms>> = LazyLock::new(|| {
    let marks = FORMS.iter().enumerate().flat_map(|(i, f)| f.1.iter().map(move |m| (i, *m)));
    let (of, marks): (Vec<usize>, Vec<&str>) = marks.unzip();
    let marks =
        AhoCorasick::builder().ascii_case_insensitive(true).kind(Some(AhoCorasickKind::DFA)).build(marks).ok()?;
    // Credentials have no letters beyond the first alphabet, and searching for those alone is much faster.
    let each = FORMS.iter().map(|f| RegexBuilder::new(f.2).unicode(false).build().ok()).collect::<Option<_>>()?;
    Some(Forms { marks, of, each })
});

/// Whether it stands for a credential in an example and is none.
fn made_up(kind: &str, s: &[u8]) -> bool {
    let low = s.to_ascii_lowercase();
    let says = |w: &str| low.windows(w.len()).any(|x| x == w.as_bytes());
    if ["example", "xxxxx", "placeholder", "redacted", "your_", "your-", "changeme", "*****", "....."]
        .iter()
        .any(|w| says(w))
    {
        return true;
    }
    if kind == "a password in an address" {
        // People write addresses for a database on their own computer with a word as password.
        return low.iter().all(u8::is_ascii_lowercase);
    }
    let different: BTreeSet<&u8> = s.iter().collect();
    different.len() < 8
}

/// Where credentials are in a text, what each is, and the start of its hash.
fn spans(data: &[u8]) -> Vec<(std::ops::Range<usize>, &'static str, String)> {
    let Some(known) = KNOWN.as_ref() else { return Vec::new() };
    let mut at = Vec::new();
    let mut there: BTreeSet<usize> = BTreeSet::new();
    for m in known.marks.find_overlapping_iter(data) {
        there.extend(known.of.get(m.pattern().as_usize()));
        if there.len() == FORMS.len() {
            break;
        }
    }
    for i in there {
        let (Some(re), Some((kind, ..))) = (known.each.get(i), FORMS.get(i)) else { continue };
        for c in re.captures_iter(data) {
            let Some(s) = c.name("s").or_else(|| c.get(0)) else { continue };
            if !made_up(kind, s.as_bytes()) {
                at.push((
                    s.range(),
                    *kind,
                    Sha256::digest(s.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect(),
                ));
            }
        }
    }
    at.sort_by(|a, b| (a.0.start, a.1, &a.2).cmp(&(b.0.start, b.1, &b.2)));
    at
}

/// The credentials in a file, by line. The same one twice is found twice.
pub fn find(data: &[u8]) -> Vec<Found> {
    let (mut line, mut seen) = (1, 0);
    let mut out = Vec::new();
    for (at, kind, id) in spans(data) {
        line += data[seen..at.start].iter().filter(|b| **b == b'\n').count() as u32;
        seen = at.start;
        out.push(Found { id, kind, line });
    }
    out
}

/// The text with a word in place of every credential, and how many there were.
pub fn without(text: &str) -> (String, u64) {
    let (mut out, mut from, mut n) = (String::with_capacity(text.len()), 0, 0);
    for (at, ..) in spans(text.as_bytes()) {
        let (start, end) = (at.start.max(from), at.end);
        if at.start < from && at.end <= from {
            continue;
        }
        let (Some(before), true) = (text.get(from..start), text.is_char_boundary(end)) else { continue };
        out.push_str(before);
        out.push_str("[A credential was here]");
        (from, n) = (end, n + 1);
    }
    out.push_str(text.get(from..).unwrap_or_default());
    (out, n)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_form_can_be_used() {
        assert!(super::KNOWN.is_some());
    }
    #[test]
    fn what_is_taken_out_is_gone_and_the_rest_stays() {
        let token = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        let body = "MIIEowIBAAKCAQEAvu9dq83xKfR7mZpL2sWnT4bYcH6gJ1oE5iUaXrV0NdQtBzPw".repeat(2);
        let key = |body: &str| format!("-----BEGIN RSA PRIVATE KEY-----{body}-----END RSA PRIVATE KEY-----");
        let text = format!("Größe {token} and {token}\n{}\nand so on", key(&body));
        let (clean, n) = super::without(&text);
        let gone = "[A credential was here]";
        assert_eq!((clean, n), (format!("Größe {gone} and {gone}\n{}\nand so on", key(gone)), 3));
        assert_eq!(super::without("Nothing here."), ("Nothing here.".into(), 0));
    }
}
