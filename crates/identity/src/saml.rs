//! Single sign-on with SAML 2.0: asking, and checking the answer.
//!
//! Signed XML has a history of signatures that cover one thing while another is read. So this
//! accepts only the plain form identity providers send, refuses comments, processing instructions
//! and repeated identifiers outright, and reads everything from inside the one element whose
//! signature was checked.

use crate::key::{Form, PublicKey};
use crate::{Rejected, base64, base64url, from_base64, same, sha256};
use roxmltree::{Document, Node};
use std::collections::BTreeMap;
use std::fmt::Write;
use x509_cert::der::{Decode, Encode, asn1::UintRef};

const SAML: &str = "urn:oasis:names:tc:SAML:2.0:assertion";
const PROTOCOL: &str = "urn:oasis:names:tc:SAML:2.0:protocol";
const DSIG: &str = "http://www.w3.org/2000/09/xmldsig#";
const C14N: &str = "http://www.w3.org/2001/10/xml-exc-c14n#";
const ENVELOPED: &str = "http://www.w3.org/2000/09/xmldsig#enveloped-signature";
const SHA256: &str = "http://www.w3.org/2001/04/xmlenc#sha256";
const RSA_SHA256: &str = "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256";
const ECDSA_SHA256: &str = "http://www.w3.org/2001/04/xmldsig-more#ecdsa-sha256";
const SUCCESS: &str = "urn:oasis:names:tc:SAML:2.0:status:Success";
const BEARER: &str = "urn:oasis:names:tc:SAML:2.0:cm:bearer";

/// Clocks may differ by this much.
const SKEW: u64 = 120_000;

pub struct Expected<'a> {
    /// The provider's name for itself.
    pub issuer: &'a str,
    /// Our name, as the provider knows us.
    pub audience: &'a str,
    /// Where the answer is sent.
    pub address: &'a str,
    /// The identifier of our request.
    pub request: &'a str,
    /// Milliseconds since 1970.
    pub now: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub subject: String,
    pub email: Option<String>,
    pub name: Option<String>,
    /// Accept each of these once.
    pub assertion: String,
    /// When the provider last checked who they are, in milliseconds since 1970, if it says.
    pub at: Option<u64>,
}

/// The key in a certificate, in PEM or only its base64. The certificate is trusted because an
/// administrator gave it, so its dates and issuer do not matter.
pub fn certificate(text: &str) -> Result<PublicKey, Rejected> {
    let not_one = || Rejected("this is not a certificate");
    let body: String = text.lines().filter(|l| !l.starts_with("-----")).collect();
    let c = x509_cert::Certificate::from_der(&from_base64(&body)?).map_err(|_| not_one())?;
    let info = c.tbs_certificate().subject_public_key_info();
    let bits = info.subject_public_key.as_bytes().ok_or_else(not_one)?;
    match info.algorithm.oid.to_string().as_str() {
        "1.2.840.113549.1.1.1" => {
            let (n, e) = rsa_numbers(bits).ok_or_else(not_one)?;
            Ok(PublicKey::Rsa { n: base64url(&n), e: base64url(&e) })
        }
        "1.2.840.10045.2.1" if bits.len() == 65 && bits[0] == 4 => Ok(PublicKey::p256(&bits[1..33], &bits[33..])),
        _ => Err(Rejected("the certificate has a kind of key that is not supported")),
    }
}
fn rsa_numbers(der: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let numbers = Vec::<x509_cert::der::Any>::from_der(der).ok()?;
    let [n, e] = numbers.as_slice() else { return None };
    let number = |a: &x509_cert::der::Any| Some(UintRef::from_der(&a.to_der().ok()?).ok()?.as_bytes().to_vec());
    Some((number(n)?, number(e)?))
}

/// The address to send a browser to, for the provider to ask who it is: `again`, if it has to even
/// where it knows.
pub fn request(provider: &str, id: &str, now: u64, issuer: &str, address: &str, state: &str, again: bool) -> String {
    let xml = format!(
        "<samlp:AuthnRequest xmlns:samlp=\"{PROTOCOL}\" ID=\"{}\" Version=\"2.0\" IssueInstant=\"{}\"{} \
         AssertionConsumerServiceURL=\"{}\" ProtocolBinding=\"urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST\">\
         <saml:Issuer xmlns:saml=\"{SAML}\">{}</saml:Issuer></samlp:AuthnRequest>",
        attribute(id),
        date(now),
        if again { " ForceAuthn=\"true\"" } else { "" },
        attribute(address),
        text(issuer)
    );
    let separator = if provider.contains('?') { '&' } else { '?' };
    let deflated = encode_uri(&base64(&stored(xml.as_bytes())));
    format!("{provider}{separator}SAMLRequest={deflated}&RelayState={}", encode_uri(state))
}
/// DEFLATE without compression, which every reader of it understands.
fn stored(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut chunks = bytes.chunks(0xffff).peekable();
    while let Some(c) = chunks.next() {
        let n = u16::try_from(c.len()).unwrap_or(u16::MAX);
        out.push(u8::from(chunks.peek().is_none()));
        out.extend(n.to_le_bytes());
        out.extend((!n).to_le_bytes());
        out.extend(c);
    }
    out
}
pub fn encode_uri(s: &str) -> String {
    s.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

/// Checks the `SAMLResponse` the browser brings back, in base64.
pub fn check(response: &str, keys: &[PublicKey], e: &Expected) -> Result<Person, Rejected> {
    let xml = String::from_utf8(from_base64(response)?).map_err(|_| Rejected("the answer is not text"))?;
    let doc = Document::parse(&xml).map_err(|_| Rejected("the answer is not XML"))?;
    let mut ids = std::collections::BTreeSet::new();
    for n in doc.descendants() {
        if n.is_comment() || n.is_pi() {
            return Err(Rejected("comments have no place in a signed answer"));
        }
        for a in n.attributes() {
            if a.name().eq_ignore_ascii_case("id") && !ids.insert(a.value()) {
                return Err(Rejected("two parts have the same identifier"));
            }
        }
    }
    let root = doc.root_element();
    if !root.has_tag_name((PROTOCOL, "Response")) {
        return Err(Rejected("this is not an answer"));
    }
    let status = child(root, PROTOCOL, "Status").and_then(|s| child(s, PROTOCOL, "StatusCode"));
    if status.and_then(|s| s.attribute("Value")) != Some(SUCCESS) {
        return Err(Rejected("the provider did not sign them in"));
    }
    if child(root, SAML, "EncryptedAssertion").is_some() {
        return Err(Rejected("encrypted assertions are not supported"));
    }
    let assertion = only(root, SAML, "Assertion")?;
    // Either the assertion itself is signed, or the whole answer it is in.
    let signed = [assertion, root].into_iter().any(|n| is_signed(&xml, n, keys).is_ok());
    if !signed {
        return Err(Rejected("no signature of the provider covers this"));
    }

    // From here on everything is read from `assertion`, which a signature covers.
    let at = |n: Node, name: &str| match n.attribute(name) {
        Some(t) => time(t).map(Some),
        None => Ok(None),
    };
    let within = |n: Node| {
        let (from, to) = (at(n, "NotBefore")?, at(n, "NotOnOrAfter")?);
        Ok(from.is_none_or(|f| f <= e.now + SKEW) && to.is_none_or(|t| e.now < t + SKEW))
    };
    if content(only(assertion, SAML, "Issuer")?) != e.issuer {
        return Err(Rejected("another provider issued this"));
    }
    let conditions = only(assertion, SAML, "Conditions")?;
    if !within(conditions)? {
        return Err(Rejected("this has expired, or is not valid yet"));
    }
    let audiences = conditions.children().filter(|n| n.has_tag_name((SAML, "AudienceRestriction")));
    let mut restricted = false;
    for r in audiences {
        restricted = true;
        if !r.children().any(|a| a.has_tag_name((SAML, "Audience")) && content(a) == e.audience) {
            return Err(Rejected("this is for another application"));
        }
    }
    if !restricted {
        return Err(Rejected("it does not say which application it is for"));
    }
    let subject = only(assertion, SAML, "Subject")?;
    let mut confirmed = false;
    for c in subject.children().filter(|n| n.has_tag_name((SAML, "SubjectConfirmation"))) {
        let Some(d) = child(c, SAML, "SubjectConfirmationData") else { continue };
        confirmed |= c.attribute("Method") == Some(BEARER)
            && d.attribute("Recipient") == Some(e.address)
            && d.attribute("InResponseTo") == Some(e.request)
            && d.attribute("NotOnOrAfter").is_some()
            && within(d)?;
    }
    if !confirmed {
        return Err(Rejected("this does not answer our request"));
    }
    let at = match child(assertion, SAML, "AuthnStatement").and_then(|s| s.attribute("AuthnInstant")) {
        Some(t) => Some(time(t)?),
        None => None,
    };
    let name_id = only(subject, SAML, "NameID")?;
    let subject = content(name_id);
    let assertion_id = assertion.attribute("ID").unwrap_or_default().to_owned();
    if subject.is_empty() || assertion_id.is_empty() {
        return Err(Rejected("it does not say who this is"));
    }
    let mut attributes = BTreeMap::new();
    for a in assertion.descendants().filter(|n| n.has_tag_name((SAML, "Attribute"))) {
        if let (Some(name), Some(v)) = (a.attribute("Name"), child(a, SAML, "AttributeValue")) {
            // Names are often addresses, of which the last part says what it is.
            let short = name.rsplit(['/', ':']).next().unwrap_or(name).to_lowercase();
            attributes.entry(short).or_insert_with(|| content(v));
        }
    }
    let mut first = |names: &[&str]| names.iter().find_map(|n| attributes.remove(*n)).filter(|v| !v.is_empty());
    let email = first(&["email", "emailaddress", "mail"]).or_else(|| {
        let is = name_id.attribute("Format").is_some_and(|f| f.ends_with(":emailAddress"));
        is.then(|| subject.clone())
    });
    let name = first(&["displayname", "name", "cn"]).or_else(|| {
        let (given, family) = (first(&["givenname", "firstname"]), first(&["surname", "lastname", "sn"]));
        given.zip(family).map(|(g, f)| format!("{g} {f}"))
    });
    Ok(Person { subject, email: email.map(|e| e.to_lowercase()), name, assertion: assertion_id, at })
}

fn child<'a, 'i>(n: Node<'a, 'i>, space: &str, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.has_tag_name((space, name)))
}
fn only<'a, 'i>(n: Node<'a, 'i>, space: &'static str, name: &'static str) -> Result<Node<'a, 'i>, Rejected> {
    let mut all = n.children().filter(|c| c.has_tag_name((space, name)));
    match (all.next(), all.next()) {
        (Some(one), None) => Ok(one),
        _ => Err(Rejected("a part that has to be there once is not")),
    }
}
fn content(n: Node) -> String {
    n.children().filter_map(|c| c.text()).collect::<String>().trim().to_owned()
}

/// Checks the signature that is a direct part of `n` and covers it.
fn is_signed(xml: &str, n: Node, keys: &[PublicKey]) -> Result<(), Rejected> {
    let no = || Rejected("a signature in a form that is not accepted");
    let signature = only(n, DSIG, "Signature")?;
    let info = only(signature, DSIG, "SignedInfo")?;
    let method = |n: Node, name| Ok::<_, Rejected>(only(n, DSIG, name)?.attribute("Algorithm").map(str::to_owned));
    let how = method(info, "SignatureMethod")?;
    if method(info, "CanonicalizationMethod")?.as_deref() != Some(C14N) {
        return Err(no());
    }
    let reference = only(info, DSIG, "Reference")?;
    let id = n.attribute("ID").filter(|i| !i.is_empty()).ok_or_else(no)?;
    if reference.attribute("URI") != Some(format!("#{id}").as_str()) {
        return Err(Rejected("the signature covers something else"));
    }
    let transforms: Vec<Node> = only(reference, DSIG, "Transforms")?.children().filter(Node::is_element).collect();
    let named: Vec<_> = transforms.iter().filter_map(|t| t.attribute("Algorithm")).collect();
    if named != [ENVELOPED, C14N]
        || transforms.len() != 2
        || method(reference, "DigestMethod")?.as_deref() != Some(SHA256)
    {
        return Err(no());
    }
    let written = canonical(xml, n, Some(signature), &inclusive(transforms[1]))?;
    let digest = from_base64(&content(only(reference, DSIG, "DigestValue")?))?;
    if !same(&sha256(written.as_bytes()), &digest) {
        return Err(Rejected("the signed part was changed"));
    }
    let info = canonical(xml, info, None, &inclusive(only(info, DSIG, "CanonicalizationMethod")?))?;
    let value = from_base64(&content(only(signature, DSIG, "SignatureValue")?))?;
    // The provider's keys are the administrator's. A key in the answer itself is not looked at.
    let fits = |k: &&PublicKey| {
        matches!(
            (k, how.as_deref()),
            (PublicKey::Rsa { .. }, Some(RSA_SHA256)) | (PublicKey::P256 { .. }, Some(ECDSA_SHA256))
        )
    };
    let good = keys.iter().filter(fits).any(|k| k.verify(info.as_bytes(), &value, Form::Fixed).is_ok());
    if good { Ok(()) } else { Err(Rejected("no key of the provider signed this")) }
}
fn inclusive(method: Node) -> Vec<String> {
    let list = method.children().find(|c| c.has_tag_name((C14N, "InclusiveNamespaces")));
    let list = list.and_then(|n| n.attribute("PrefixList")).unwrap_or_default();
    list.split_whitespace().map(|p| if p == "#default" { String::new() } else { p.to_owned() }).collect()
}

/// Exclusive XML Canonicalization 1.0 of `n` without `skip`. There are no comments by now.
fn canonical(xml: &str, n: Node, skip: Option<Node>, inclusive: &[String]) -> Result<String, Rejected> {
    let mut out = String::new();
    write_element(xml, n, skip, inclusive, &BTreeMap::new(), &mut out)?;
    Ok(out)
}
/// The name as it was written, with its prefix.
fn written(xml: &str, start: usize) -> &str {
    let rest = xml.get(start..).unwrap_or_default();
    let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '>' | '/' | '=')).unwrap_or(rest.len());
    &rest[..end]
}
fn prefix(name: &str) -> &str {
    name.split_once(':').map_or("", |(p, _)| p)
}
fn write_element(
    xml: &str,
    n: Node,
    skip: Option<Node>,
    inclusive: &[String],
    shown: &BTreeMap<String, String>,
    out: &mut String,
) -> Result<(), Rejected> {
    let name = written(xml, n.range().start + 1);
    let mut attributes = Vec::new();
    let mut used: Vec<&str> = vec![prefix(name)];
    for a in n.attributes() {
        let full = written(xml, a.range().start);
        if !prefix(full).is_empty() {
            used.push(prefix(full));
        }
        attributes.push((a.namespace().unwrap_or_default(), a.name(), full, a.value()));
    }
    used.extend(inclusive.iter().map(String::as_str).filter(|p| {
        let p = (!p.is_empty()).then_some(*p);
        n.namespaces().any(|s| s.name() == p)
    }));
    let mut shown = shown.clone();
    let mut declared = BTreeMap::new();
    for p in used {
        if p == "xml" {
            continue;
        }
        let uri = match n.lookup_namespace_uri((!p.is_empty()).then_some(p)) {
            Some(uri) => uri,
            None if p.is_empty() => "",
            None => return Err(Rejected("a prefix without a meaning")),
        };
        if shown.get(p).map_or("", String::as_str) != uri {
            declared.insert(p.to_owned(), uri.to_owned());
        }
    }
    let _ = write!(out, "<{name}");
    for (p, uri) in declared {
        let colon = if p.is_empty() { "" } else { ":" };
        let _ = write!(out, " xmlns{colon}{p}=\"{}\"", attribute(&uri));
        shown.insert(p, uri);
    }
    attributes.sort_unstable();
    for (_, _, full, value) in attributes {
        let _ = write!(out, " {full}=\"{}\"", attribute(value));
    }
    out.push('>');
    for c in n.children().filter(|c| Some(*c) != skip) {
        if c.is_element() {
            write_element(xml, c, skip, inclusive, &shown, out)?;
        } else if let Some(t) = c.text() {
            out.push_str(&text(t));
        }
    }
    let _ = write!(out, "</{name}>");
    Ok(())
}
fn text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\r', "&#xD;")
}
fn attribute(s: &str) -> String {
    let s = s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    s.replace('\t', "&#x9;").replace('\n', "&#xA;").replace('\r', "&#xD;")
}

/// Days since 1970 of a date in the Gregorian calendar, and back.
fn days(year: u64, month: u64, day: u64) -> u64 {
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + day - 1 - 719_468
}
fn date(now: u64) -> String {
    let (day, seconds) = (now / 86_400_000, now / 1000 % 86_400);
    let mut year = 1970 + day / 366;
    while days(year + 1, 1, 1) <= day {
        year += 1;
    }
    let month = (1..=12).rev().find(|m| days(year, *m, 1) <= day).unwrap_or(1);
    let date = day - days(year, month, 1) + 1;
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{date:02}T{h:02}:{m:02}:{s:02}Z")
}
/// Milliseconds since 1970 of a time in UTC such as `2026-12-23T00:15:14.5Z`.
fn time(t: &str) -> Result<u64, Rejected> {
    let no = Rejected("a time that is not readable");
    let t = t.strip_suffix('Z').ok_or(no.clone())?;
    let (whole, _) = t.split_once('.').unwrap_or((t, ""));
    let shape: String = whole.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
    if shape != "0000-00-00T00:00:00" {
        return Err(no);
    }
    let n = |from: usize, to: usize| whole[from..to].parse::<u64>().unwrap_or(0);
    let (year, month, day) = (n(0, 4), n(5, 7), n(8, 10));
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(no);
    }
    Ok((days(year, month, day) * 86_400 + n(11, 13) * 3600 + n(14, 16) * 60 + n(17, 19)) * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Written by `tests/saml.py` with xmlsec's rules as signxml and lxml know them, so nothing
    /// here is only checked against itself.
    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("tests/saml/{name}")).unwrap()
    }
    fn keys() -> Vec<PublicKey> {
        vec![certificate(&fixture("provider.pem")).unwrap()]
    }
    const E: Expected = Expected {
        issuer: "https://id.example/saml",
        audience: "https://p.example/acme",
        address: "https://p.example/auth/sso/saml",
        request: "_request1",
        now: 1_800_000_000_000,
    };
    fn try_it(xml: &str, e: &Expected) -> Result<Person, Rejected> {
        check(&base64(xml.as_bytes()), &keys(), e)
    }

    #[test]
    fn answers_signed_by_another_implementation_are_accepted() {
        for name in ["assertion.xml", "response.xml", "inclusive.xml", "both.xml"] {
            let who = try_it(&fixture(name), &E).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!((who.subject.as_str(), who.name.as_deref()), ("u-7", Some("Ana & Söhne <x>")), "{name}");
            assert_eq!(who.email.as_deref(), Some("ana@example.com"));
            assert_eq!(who.at, Some(E.now - 1000));
        }
    }
    #[test]
    fn answers_for_another_time_place_or_request_are_refused() {
        let xml = fixture("assertion.xml");
        let hour = 3_600_000;
        for e in [
            Expected { issuer: "https://evil.example", ..E },
            Expected { audience: "https://p.example/other", ..E },
            Expected { address: "https://evil.example", ..E },
            Expected { request: "_request2", ..E },
            Expected { now: E.now + hour, ..E },
            Expected { now: E.now - hour, ..E },
        ] {
            assert!(try_it(&xml, &e).is_err());
        }
        assert!(check(&base64(xml.as_bytes()), &[], &E).is_err());
        assert!(check(&base64(xml.as_bytes()), &[certificate(&fixture("other.pem")).unwrap()], &E).is_err());
    }
    /// The known ways of moving signed content aside and showing something else in its place.
    #[test]
    fn a_signature_never_vouches_for_something_else() {
        let good = fixture("assertion.xml");
        let start = good.find("<saml:Assertion").unwrap();
        let end = good.find("</saml:Assertion>").unwrap() + "</saml:Assertion>".len();
        let assertion = &good[start..end];
        let signature = {
            let (a, b) = (assertion.find("<ds:Signature").unwrap(), assertion.find("</ds:Signature>").unwrap() + 15);
            &assertion[a..b]
        };
        let evil = assertion.replace(signature, "").replace("u-7", "admin").replace("ID=\"_a1\"", "ID=\"_evil\"");
        let put = |with: String| good.replace(assertion, &with);
        let moved = evil.replace("</saml:Issuer>", &format!("</saml:Issuer>{signature}"));
        let cases = [
            ("beside it, before", put(format!("{evil}{assertion}"))),
            ("beside it, after", put(format!("{assertion}{evil}"))),
            ("around it", put(evil.replace("</saml:Subject>", &format!("</saml:Subject>{assertion}")))),
            ("with its signature", put(moved.clone())),
            (
                "with its signature and itself inside",
                put(moved.replace("</ds:Signature>", &format!("<ds:Object>{assertion}</ds:Object></ds:Signature>"))),
            ),
            ("with the same identifier", put(format!("{}{assertion}", evil.replace("_evil", "_a1")))),
            ("aside", put(format!("<x:Extensions xmlns:x=\"{PROTOCOL}\">{assertion}</x:Extensions>{evil}"))),
            ("without a signature", put(evil.clone())),
            ("with a comment", good.replace("u-7", "u<!-- -->-7")),
            ("with a changed name", good.replace("u-7", "u-8")),
            ("with a document type", format!("<!DOCTYPE x [<!ENTITY e \"u-7\">]>{good}")),
        ];
        for (how, xml) in cases {
            assert_ne!(xml, good, "{how}");
            assert!(try_it(&xml, &E).is_err(), "{how}");
        }
    }
    #[test]
    fn failures_and_weak_algorithms_are_refused() {
        let good = fixture("response.xml");
        assert!(try_it(&good.replace("status:Success", "status:Requester"), &E).is_err());
        assert!(try_it(&fixture("sha1.xml"), &E).is_err());
    }
    #[test]
    fn the_request_says_what_is_asked() {
        let url = request("https://id.example/sso?x=1", "_r", E.now, "me", "https://p.example/a?b&c", "s t", true);
        let (_, rest) = url.split_once("https://id.example/sso?x=1&SAMLRequest=").unwrap();
        let (coded, state) = rest.split_once("&RelayState=").unwrap();
        assert_eq!(state, "s%20t");
        let bytes = from_base64(&coded.replace("%2B", "+").replace("%2F", "/").replace("%3D", "=")).unwrap();
        let xml = String::from_utf8(bytes[5..].to_vec()).unwrap();
        let doc = Document::parse(&xml).unwrap();
        assert_eq!(doc.root_element().attribute("AssertionConsumerServiceURL"), Some("https://p.example/a?b&c"));
        assert_eq!(doc.root_element().attribute("ForceAuthn"), Some("true"));
        assert_eq!(doc.root_element().attribute("IssueInstant"), Some("2027-01-15T08:00:00Z"));
    }
    proptest! {
        #[test]
        fn times_are_read_as_they_are_written(now in 0u64..253_402_300_799) {
            prop_assert_eq!(time(&date(now * 1000)), Ok(now * 1000));
        }
        /// Any one changed character makes it another answer, or no answer, but never lets a
        /// different person in.
        #[test]
        fn a_changed_character_never_changes_who_it_is(at in 0usize..20_000, to in "[ -~]") {
            let good = fixture("assertion.xml");
            let at = at % good.len();
            prop_assume!(good.is_char_boundary(at) && good.is_char_boundary(at + 1));
            let xml = format!("{}{to}{}", &good[..at], &good[at + 1..]);
            if let Ok(who) = try_it(&xml, &E) {
                prop_assert_eq!(who, try_it(&good, &E).unwrap());
            }
        }
        #[test]
        fn nonsense_is_refused(text in ".{0,200}") {
            prop_assert!(try_it(&text, &E).is_err());
        }
    }
}
