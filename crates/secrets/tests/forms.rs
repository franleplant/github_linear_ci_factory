//! Credentials are put together here from parts, so that this file holds none.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use secrets::find;

/// Random-looking letters and digits, the same each time.
fn some(n: usize, from: &str) -> String {
    let from: Vec<char> = from.chars().collect();
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        from[(x >> 20) as usize % from.len()]
    };
    (0..n).map(|_| next()).collect()
}
const ALL: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const HEX: &str = "0123456789abcdef";

fn known() -> Vec<(&'static str, String)> {
    let a = |n| some(n, ALL);
    let h = |n| some(n, HEX);
    vec![
        ("an AWS access key", format!("{}{}", "AKIA", some(16, "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"))),
        ("an AWS secret key", format!("aws_secret_access_key = \"{}\"", a(40))),
        ("a GitHub token", format!("{}{}", "ghp_", a(36))),
        ("a GitHub token", format!("{}{}", "github_pat_", a(82))),
        ("a GitLab token", format!("{}{}", "glpat-", a(20))),
        ("a Slack token", format!("{}{}", "xoxb-", a(50))),
        ("a Slack webhook address", format!("https://hooks.slack.com/{}/{}", "services", a(44))),
        ("a Stripe key", format!("{}{}", "sk_live_", a(24))),
        ("a Google API key", format!("{}{}", "AIza", a(35))),
        ("an npm token", format!("{}{}", "npm_", a(36))),
        ("a PyPI token", format!("{}{}", "pypi-AgE", a(150))),
        ("an Anthropic key", format!("{}{}", "sk-ant-api03-", a(95))),
        ("an OpenAI key", format!("{}{}", "sk-proj-", a(100))),
        ("a SendGrid key", format!("{}{}.{}", "SG.", a(22), a(43))),
        ("a Twilio key", format!("{}{}", "SK", h(32))),
        ("a DigitalOcean token", format!("{}{}", "dop_v1_", h(64))),
        ("an Azure storage key", format!("AccountName=x;{}={}==", "AccountKey", a(86))),
        ("a Discord webhook address", format!("https://discord.com/api/webhooks/{}/{}", some(18, "123456789"), a(68))),
        ("a Google sign-in secret", format!("{}{}", "GOCSPX-", a(28))),
        ("a crates.io token", format!("{}{}", "cio", a(32))),
        ("a RubyGems key", format!("{}{}", "rubygems_", h(48))),
        ("a Docker token", format!("{}{}", "dckr_pat_", a(27))),
        ("a Hugging Face token", format!("{}{}", "hf_", some(34, &ALL[..52]))),
        ("a Mailgun key", format!("{}{}", "key-", h(32))),
        ("a Telegram bot token", format!("{}:{}{}", some(10, "123456789"), "AA", a(33))),
        ("a Shopify token", format!("{}{}", "shpat_", h(32))),
        ("a Linear key", format!("{}{}", "lin_api_", a(40))),
        ("a Terraform token", format!("{}.{}.{}", a(14), "atlasv1", a(67))),
        ("a Vault token", format!("{}{}", "hvs.", a(90))),
        ("an age private key", format!("{}{}", "AGE-SECRET-KEY-1", some(58, "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"))),
        ("a private key", format!("-----BEGIN {} KEY-----\n{}\n{}\n-----END", "RSA PRIVATE", a(64), a(64))),
        ("a private key", format!("\"-----BEGIN {} KEY-----\\n{}\\n-----END", "PRIVATE", a(64))),
        ("a password in an address", format!("postgres://app:{}@db.internal:5432/app", a(16))),
    ]
}

#[test]
fn each_kind_is_found_on_its_line_wherever_it_is() {
    for (kind, text) in known() {
        for (before, after) in [("", ""), ("a\nb = '", "'\n"), ("{\"k\":\"", "\"}"), ("x\n\n", " # note\nmore\n")] {
            let found = find(format!("{before}{text}{after}").as_bytes());
            let [f] = found.as_slice() else { panic!("{kind}: {found:?}") };
            let line = 1 + before.matches('\n').count() as u32;
            assert_eq!((f.kind, f.line), (kind, line));
            assert_eq!(f.id, find(text.as_bytes())[0].id);
        }
    }
}

#[test]
fn what_only_looks_like_one_is_left_alone() {
    let a = |n| some(n, ALL);
    for text in [
        "AKIAIOSFODNN7EXAMPLE".to_owned(),
        format!("{}{}", "ghp_", "x".repeat(36)),
        "postgres://postgres:postgres@localhost/app".into(),
        "postgres://app:$PASSWORD@db/app and https://user:{{ password }}@host.com".into(),
        "http://localhost:8080/a@b.com".into(),
        format!("commit {}", some(40, HEX)),
        format!("sha512-{}==", a(86)),
        "-----BEGIN PUBLIC KEY-----\nabc\n-----END PUBLIC KEY-----".into(),
        "-----BEGIN PRIVATE KEY-----\n...\n-----END PRIVATE KEY-----".into(),
        format!("task-{}", a(40)),
        String::new(),
    ] {
        assert_eq!(find(text.as_bytes()), [], "{text}");
    }
}

/// A large file takes a moment and not minutes, also when it is written to be slow to search.
#[test]
fn nothing_makes_it_slow() {
    for part in
        ["-----BEGIN PRIVATE KEY-----", "a://a:a@", "postgres://aaaaaaaa:aaaaaaaa", "sk-ant-api03-aaaaaaaa", "\0\u{1}"]
    {
        find(part.repeat(1_000_000 / part.len()).as_bytes());
    }
}
