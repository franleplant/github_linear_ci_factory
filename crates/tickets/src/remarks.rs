//! Comments on a document. One is on some words of it and stays with them while others write
//! (PLAN-11).

use crate::documents::{self, Doc, DocCommented, DocResolved, Marked, Passage};
use crate::operation;
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DocReply {
    pub by: String,
    pub at: u64,
    pub text: String,
    pub origin: Origin,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Settled {
    pub by: String,
    pub at: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DocComment {
    pub id: String,
    pub document: String,
    pub place: Scope,
    /// The words it was made on, as they were then. Nothing if it is on the whole document.
    pub quote: Option<String>,
    pub by: String,
    pub at: u64,
    pub text: String,
    pub replies: Vec<DocReply>,
    pub resolved: Option<Settled>,
    pub origin: Origin,
}
impl Record for DocComment {
    const TABLE: &'static str = "document_comment";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("document", (&self.document, self.at))]
    }
    fn origins(&self) -> Vec<&Origin> {
        std::iter::once(&self.origin).chain(self.replies.iter().map(|r| &r.origin)).collect()
    }
}
const READER: &str = "whoever can read a document can comment on it, reply, and settle their own";
fn check(tx: &Tx, text: &str) -> Result<(), Fault> {
    if tx.actor().member.is_empty() {
        return Err(Fault::refuse(RefusalCode::SignIn, "Sign in to comment."));
    }
    if text.trim().is_empty() || text.len() > 20_000 {
        return Err(Fault::invalid("Write a comment of at most 20,000 bytes."));
    }
    Ok(())
}
fn load(tx: &Tx, id: &str) -> Result<(DocComment, Doc), Fault> {
    let c = tx.get::<DocComment>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such comment"))?;
    let d = documents::load(tx, &c.document)?;
    Ok((c, d))
}

operation!(Comment: CommentIn => DocComment, "documents.comment", "Comment on document", "Comments on a passage of a document, or on all of it if you give no passage. Everyone who can read the document can comment.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CommentIn {
    pub document: String,
    #[serde(flatten)]
    pub passage: Passage,
    pub text: String,
}
impl Command for Comment {
    fn run(tx: &mut Tx, i: CommentIn) -> Result<DocComment, Fault> {
        let mut d = documents::load(tx, &i.document)?;
        check(tx, &i.text)?;
        let place = i.passage.now(tx, &d)?;
        if d.marks.len() >= 1000 {
            return Err(Fault::conflict("This document has 1,000 comments on passages. Comment on all of it instead."));
        }
        let c = DocComment {
            id: tx.new_id()[..8].to_owned(),
            document: d.id.clone(),
            place: d.place.clone(),
            quote: place.map(|p| documents::part(&d.text, p).chars().take(500).collect()),
            by: tx.actor().member.clone(),
            at: tx.now(),
            origin: tx.origin(&d.place, &[&i.text], None)?,
            text: i.text,
            replies: vec![],
            resolved: None,
        };
        if let Some((from, to)) = place {
            d.marks.push(Marked { comment: c.id.clone(), from, to });
        }
        tx.as_system(READER, |tx| {
            tx.put(&d)?;
            tx.put(&c)
        })?;
        tx.emit(&d.place, &d.subject(), &DocCommented { document: d.id.clone(), comment: c.id.clone() })?;
        Ok(c)
    }
}

operation!(Reply: ReplyIn => DocComment, "documents.reply", "Reply to comment", "Answers a comment on a document. If it was settled, it is open again.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReplyIn {
    pub comment: String,
    pub text: String,
}
impl Command for Reply {
    fn run(tx: &mut Tx, i: ReplyIn) -> Result<DocComment, Fault> {
        let (mut c, d) = load(tx, &i.comment)?;
        check(tx, &i.text)?;
        if c.replies.len() >= 500 {
            return Err(Fault::conflict("This comment has 500 replies. Start a new one."));
        }
        let origin = tx.origin(&d.place, &[&i.text], None)?;
        c.replies.push(DocReply { by: tx.actor().member.clone(), at: tx.now(), text: i.text, origin });
        c.resolved = None;
        tx.as_system(READER, |tx| tx.put(&c))?;
        tx.emit(&d.place, &d.subject(), &DocCommented { document: d.id.clone(), comment: c.id.clone() })?;
        Ok(c)
    }
}

operation!(Resolve: ResolveIn => DocComment, "documents.resolve", "Settle comment", "Puts a comment aside once it is dealt with, or opens it again. Whoever wrote it and everyone who can write in the document can do this.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ResolveIn {
    pub comment: String,
    /// `false` opens it again.
    pub resolved: bool,
}
impl Command for Resolve {
    fn run(tx: &mut Tx, i: ResolveIn) -> Result<DocComment, Fault> {
        let (mut c, d) = load(tx, &i.comment)?;
        if c.by != tx.actor().member {
            tx.require(&d.place, Level::Write)?;
        }
        if c.resolved.is_some() != i.resolved {
            c.resolved = i.resolved.then(|| Settled { by: tx.actor().member.clone(), at: tx.now() });
            tx.as_system(READER, |tx| tx.put(&c))?;
            let e = DocResolved { document: d.id.clone(), comment: c.id.clone(), resolved: i.resolved };
            tx.emit(&d.place, &d.subject(), &e)?;
        }
        Ok(c)
    }
}
