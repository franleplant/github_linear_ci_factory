use crate::{Damaged, Oid, Result};
use sha1::{Digest, Sha1};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Commit,
    Tree,
    Blob,
    Tag,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Commit => "commit",
            Kind::Tree => "tree",
            Kind::Blob => "blob",
            Kind::Tag => "tag",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Object {
    pub kind: Kind,
    pub data: Vec<u8>,
}

/// Who and when, as a commit says it. Nobody checks this; see signatures for what is checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub email: String,
    /// Seconds since 1970.
    pub at: i64,
    /// Minutes east of UTC.
    pub zone: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub tree: Oid,
    pub parents: Vec<Oid>,
    pub author: Person,
    pub committer: Person,
    /// The signature, exactly as stored. See [`Object::signed_part`] for what it covers.
    pub signature: Option<String>,
    pub message: String,
}
impl Commit {
    pub fn title(&self) -> &str {
        self.message.trim_start().lines().next().unwrap_or_default().trim_end()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub target: Oid,
    pub kind: Kind,
    pub name: String,
    pub tagger: Option<Person>,
    pub message: String,
    pub signature: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    File,
    Executable,
    Link,
    Folder,
    /// A commit of another repository.
    Submodule,
}
impl Mode {
    fn octal(self) -> &'static str {
        match self {
            Mode::File => "100644",
            Mode::Executable => "100755",
            Mode::Link => "120000",
            Mode::Folder => "40000",
            Mode::Submodule => "160000",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub mode: Mode,
    /// Bytes, because Git allows names that are not text.
    pub name: Vec<u8>,
    pub id: Oid,
}
impl Entry {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.name).into_owned()
    }
}

/// Git sorts folders as if their name ended with a slash.
fn order(e: &Entry) -> Vec<u8> {
    let mut n = e.name.clone();
    if e.mode == Mode::Folder {
        n.push(b'/');
    }
    n
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}
fn person(line: &str) -> Person {
    // Old and foreign tools have written all kinds of things here, so nothing is an error.
    let (who, when) = line.rsplit_once('>').unwrap_or((line, ""));
    let (name, email) = who.split_once('<').unwrap_or((who, ""));
    let mut when = when.split_whitespace();
    let at = when.next().and_then(|t| t.parse().ok()).unwrap_or(0);
    let zone = when.next().and_then(|z| z.parse::<i32>().ok()).map_or(0, |z| z / 100 * 60 + z % 100);
    Person { name: name.trim().into(), email: email.trim().into(), at, zone }
}
fn written(p: &Person) -> String {
    // Characters that would end the line or the address early.
    let clean = |s: &str| s.chars().filter(|c| !c.is_control() && !"<>".contains(*c)).collect::<String>();
    let sign = if p.zone < 0 { '-' } else { '+' };
    let zone = p.zone.abs();
    format!("{} <{}> {} {sign}{:02}{:02}", clean(&p.name).trim(), clean(&p.email).trim(), p.at, zone / 60, zone % 60)
}

const SIGNATURE: &[u8] = b"gpgsig ";
/// Where the signature header is, including its continued lines and last line break.
fn signature_at(data: &[u8]) -> Option<std::ops::Range<usize>> {
    let mut at = 0;
    while at < data.len() && data[at] != b'\n' {
        let mut end = at;
        loop {
            end += data[end..].iter().position(|b| *b == b'\n').map_or(data.len() - end, |n| n + 1);
            if data.get(end) != Some(&b' ') {
                break;
            }
        }
        if data[at..].starts_with(SIGNATURE) {
            return Some(at..end);
        }
        at = end;
    }
    None
}
const STARTS: [&str; 3] =
    ["-----BEGIN PGP SIGNATURE-----", "-----BEGIN SSH SIGNATURE-----", "-----BEGIN SIGNED MESSAGE-----"];

impl Object {
    pub fn new(kind: Kind, data: Vec<u8>) -> Self {
        Object { kind, data }
    }
    pub fn id(&self) -> Oid {
        let mut h = Sha1::new();
        h.update(format!("{} {}\0", self.kind.name(), self.data.len()));
        h.update(&self.data);
        Oid(h.finalize().into())
    }
    fn is(&self, kind: Kind) -> Result<()> {
        if self.kind == kind {
            Ok(())
        } else {
            Err(Damaged::new(format!("expected a {} and found a {}", kind.name(), self.kind.name())))
        }
    }

    pub fn commit(&self) -> Result<Commit> {
        self.is(Kind::Commit)?;
        let (mut tree, mut parents, mut author, mut committer) = (None, Vec::new(), None, None);
        let split = self.data.windows(2).position(|w| w == b"\n\n");
        let (head, message) = match split {
            Some(n) => (&self.data[..n], &self.data[n + 2..]),
            None => (self.data.as_slice(), &[][..]),
        };
        for line in head.split(|b| *b == b'\n') {
            let line = text(line);
            let Some((key, value)) = line.split_once(' ') else { continue };
            match key {
                "tree" => tree = value.parse().ok(),
                "parent" => parents.push(value.parse().map_err(|()| Damaged::new("a commit's parent is unreadable"))?),
                "author" => author = author.or_else(|| Some(person(value))),
                "committer" => committer = committer.or_else(|| Some(person(value))),
                _ => {}
            }
        }
        let missing = || Damaged::new("a commit without a tree or an author");
        let author = author.ok_or_else(missing)?;
        Ok(Commit {
            tree: tree.ok_or_else(missing)?,
            parents,
            committer: committer.unwrap_or_else(|| author.clone()),
            author,
            signature: self.signed_part().map(|(s, _)| s),
            message: text(message),
        })
    }

    /// The signature of a commit or tag, and exactly what it was made over.
    pub fn signed_part(&self) -> Option<(String, Vec<u8>)> {
        match self.kind {
            Kind::Commit => {
                let at = signature_at(&self.data)?;
                let signature = text(&self.data[at.start + SIGNATURE.len()..at.end]).replace("\n ", "\n");
                Some((signature.trim_end().to_owned() + "\n", [&self.data[..at.start], &self.data[at.end..]].concat()))
            }
            Kind::Tag => {
                let starts = STARTS.iter().filter_map(|s| {
                    let s = s.as_bytes();
                    (0..self.data.len())
                        .find(|i| self.data[*i..].starts_with(s) && (*i == 0 || self.data[*i - 1] == b'\n'))
                });
                let at = starts.min()?;
                Some((text(&self.data[at..]), self.data[..at].to_vec()))
            }
            _ => None,
        }
    }

    pub fn tree(&self) -> Result<Vec<Entry>> {
        self.is(Kind::Tree)?;
        let bad = || Damaged::new("an unreadable folder");
        let mut rest = self.data.as_slice();
        let mut out = Vec::new();
        while !rest.is_empty() {
            let space = rest.iter().position(|b| *b == b' ').ok_or_else(bad)?;
            let mode = match &rest[..space] {
                b"40000" | b"040000" => Mode::Folder,
                b"100755" => Mode::Executable,
                b"120000" => Mode::Link,
                b"160000" => Mode::Submodule,
                m if m.starts_with(b"100") => Mode::File,
                _ => return Err(bad()),
            };
            rest = &rest[space + 1..];
            let end = rest.iter().position(|b| *b == 0).ok_or_else(bad)?;
            let id = rest.get(end + 1..end + 21).and_then(Oid::from_slice).ok_or_else(bad)?;
            out.push(Entry { mode, name: rest[..end].to_vec(), id });
            rest = &rest[end + 21..];
        }
        Ok(out)
    }

    pub fn tag(&self) -> Result<Tag> {
        self.is(Kind::Tag)?;
        let signed = self.signed_part();
        let data = signed.as_ref().map_or(self.data.as_slice(), |(_, d)| d);
        let split = data.windows(2).position(|w| w == b"\n\n");
        let (head, message) = split.map_or((data, &[][..]), |n| (&data[..n], &data[n + 2..]));
        let head = text(head);
        let field = |k: &str| head.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(' '));
        let kind = match field("type") {
            Some("commit") => Kind::Commit,
            Some("tree") => Kind::Tree,
            Some("blob") => Kind::Blob,
            Some("tag") => Kind::Tag,
            _ => return Err(Damaged::new("a tag of an unknown kind of object")),
        };
        let target = field("object").and_then(|t| t.parse().ok());
        Ok(Tag {
            target: target.ok_or_else(|| Damaged::new("a tag without an object"))?,
            kind,
            name: field("tag").unwrap_or_default().into(),
            tagger: field("tagger").map(person),
            message: text(message),
            signature: signed.map(|(s, _)| s),
        })
    }

    pub fn from_tree(mut entries: Vec<Entry>) -> Self {
        entries.sort_by_key(order);
        let mut data = Vec::new();
        for e in entries {
            data.extend(e.mode.octal().as_bytes());
            data.push(b' ');
            data.extend(&e.name);
            data.push(0);
            data.extend(e.id.0);
        }
        Object::new(Kind::Tree, data)
    }

    /// A commit as Git writes it. `signature`, if there is one, was made over this same commit
    /// without it.
    pub fn from_commit(c: &Commit) -> Self {
        let mut s = format!("tree {}\n", c.tree);
        for p in &c.parents {
            let _ = writeln!(s, "parent {p}");
        }
        let _ = writeln!(s, "author {}\ncommitter {}", written(&c.author), written(&c.committer));
        if let Some(signature) = &c.signature {
            let _ = writeln!(s, "gpgsig {}", signature.trim_end().replace('\n', "\n "));
        }
        let _ = write!(s, "\n{}", c.message.replace('\0', ""));
        Object::new(Kind::Commit, s.into_bytes())
    }
    pub fn from_tag(t: &Tag) -> Self {
        let mut s = format!("object {}\ntype {}\ntag {}\n", t.target, t.kind.name(), t.name);
        if let Some(p) = &t.tagger {
            let _ = writeln!(s, "tagger {}", written(p));
        }
        let _ = write!(s, "\n{}", t.message.replace('\0', ""));
        if let Some(signature) = &t.signature {
            s.push_str(signature);
        }
        Object::new(Kind::Tag, s.into_bytes())
    }
}
