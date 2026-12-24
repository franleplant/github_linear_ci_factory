//! Files: images in a message, recordings, reports, what a release offers for download.
//!
//! The bytes are in the [`store`], under the hash of their contents. A [`File`] says which place
//! they belong to, and so who can read them. Someone uploads a file, which only they can see, and
//! then does something with it: the area that handles this calls [`place`] in the same commit.

pub mod media;
pub mod store;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use store::{Files, Kept};

pub fn register(r: Registry) -> Registry {
    r.command::<Put>().query::<Get>().command::<Discard>()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct File {
    pub id: String,
    /// Whoever can read this place can read the file. Its uploader's own until it is used.
    pub place: Scope,
    pub name: String,
    /// Such as `image/png`. Worked out from the contents, never taken from whoever uploaded it.
    pub media: String,
    pub size: u64,
    /// SHA-256 of the contents.
    pub hash: String,
    pub by: kernel::Author,
    pub at: u64,
}
impl Record for File {
    const TABLE: &'static str = "file";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // Whether anything still needs these bytes.
        vec![index("hash", (&self.hash,))]
    }
}

/// When a server last began to look for contents that nothing needs any more.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Clearing {
    pub began: u64,
}
impl Record for Clearing {
    const TABLE: &'static str = "clearing";
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
/// Whether it is this server's turn to look, which comes once in `every` milliseconds for one of
/// them. Then it has begun.
pub fn begin_clearing(tx: &mut Tx, every: u64) -> Result<bool, Fault> {
    let now = tx.now();
    if tx.get::<Clearing>(&())?.is_some_and(|c| c.began + every > now) {
        return Ok(false);
    }
    tx.put(&Clearing { began: now })?;
    Ok(true)
}

/// How much can go through [`Put`] and [`Get`], as text inside a message. More goes through the
/// address of the file.
pub const INLINE: u64 = 2 << 20;

/// Records bytes that are already in the store as the actor's own, not used anywhere yet. Only for
/// whoever has just received them: knowing a hash gives nobody the right to what it stands for.
pub fn add(tx: &mut Tx, name: &str, kept: &Kept) -> Result<File, Fault> {
    let name = named(name)?;
    let me = tx.actor().member.clone();
    let place = Scope::member(&me);
    tx.require(&place, Level::Write)?;
    let f = File {
        id: tx.new_id(),
        place,
        name,
        media: kept.media.clone(),
        size: kept.size,
        hash: kept.hash.clone(),
        by: tx.actor().author(),
        at: tx.now(),
    };
    tx.put(&f)?;
    Ok(f)
}

/// Records a file that came from another service, where it is used. For the system.
pub fn arrive(tx: &mut Tx, name: &str, kept: &Kept, place: &Scope, by: &str, at: u64) -> Result<File, Fault> {
    let name = named(name).unwrap_or_else(|_| "file".into());
    let Kept { media, size, hash, .. } = kept.clone();
    let f = File {
        id: tx.new_id(),
        place: place.clone(),
        name,
        media,
        size,
        hash,
        by: Actor::member(by, "import").author(),
        at,
    };
    tx.put(&f)?;
    Ok(f)
}

/// Moves a file the actor uploaded to where it is used. The caller decides whether the actor may
/// add things there, because that differs: anyone who can read a public repository can comment.
pub fn place(tx: &mut Tx, id: &str, to: &Scope) -> Result<File, Fault> {
    let mine = Scope::member(&tx.actor().member);
    let found = tx.get::<File>(&id.to_owned())?.filter(|f| f.place == mine);
    let mut f = found.ok_or_else(|| Fault::not_found("unused file of yours with this identifier"))?;
    f.place = to.clone();
    tx.as_system("the caller decided that the actor may add this here", |tx| tx.put(&f))?;
    Ok(f)
}

/// Forgets a file. The caller decides whether the actor may, for the same reason. The bytes go
/// once nothing needs them.
pub fn remove(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    tx.as_system("the caller decided that the actor may remove this", |tx| match tx.get::<File>(&id.to_owned())? {
        Some(f) => tx.remove(&f),
        None => Ok(()),
    })
}

/// A name for showing and for saving under, with nothing in it that a system could take for a path.
fn named(name: &str) -> Result<String, Fault> {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    if name.is_empty() || name.len() > 255 || name == "." || name == ".." {
        return Err(Fault::invalid("A file name has 1 to 255 bytes, without its folder."));
    }
    Ok(name.to_owned())
}

pub struct Put;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutIn {
    /// Such as `before.png`.
    pub name: String,
    /// The contents, in base64. At most 2 MB; send a larger file to `POST /files/{organization}?name=…`.
    #[schemars(extend("contentEncoding" = "base64"))]
    pub base64: String,
}
impl Operation for Put {
    const NAME: &'static str = "files.put";
    const TITLE: &'static str = "Upload file";
    const ABOUT: &'static str = "Uploads a small file that only you can see, to then use in a message, comment or release. Larger files go to the upload address.";
    type In = PutIn;
    type Out = File;
}
impl Command for Put {
    fn run(tx: &mut Tx, i: PutIn) -> Result<File, Fault> {
        let bytes = STANDARD.decode(i.base64.as_bytes()).map_err(|_| Fault::invalid("The contents are not base64."))?;
        if bytes.len() as u64 > INLINE {
            return Err(Fault::invalid("This file is over 2 MB. Send it to the upload address instead."));
        }
        // Before keeping anything, so that nobody who may not upload can fill the store.
        tx.require(&Scope::member(&tx.actor().member), Level::Write)?;
        let kept = tx.service::<Files>()?.put(&mut bytes.as_slice())?;
        add(tx, &i.name, &kept)
    }
}

pub struct Get;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetIn {
    pub file: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetOut {
    pub file: File,
    /// The contents, in base64, up to 2 MB. Get a larger file from `GET /files/{organization}/{file}`.
    pub base64: Option<String>,
}
impl Operation for Get {
    const NAME: &'static str = "files.get";
    const TITLE: &'static str = "File";
    const ABOUT: &'static str =
        "What a file is, and its contents if it is small. Larger files have an address to download from.";
    type In = GetIn;
    type Out = GetOut;
}
impl Query for Get {
    fn run(v: &View, i: GetIn) -> Result<GetOut, Fault> {
        let file = v.get::<File>(&i.file)?.ok_or_else(|| Fault::not_found("such file"))?;
        let base64 =
            if file.size <= INLINE { Some(STANDARD.encode(v.service::<Files>()?.read(&file.hash)?)) } else { None };
        Ok(GetOut { file, base64 })
    }
}

pub struct Discard;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Discarded {}
impl Operation for Discard {
    const NAME: &'static str = "files.discard";
    const TITLE: &'static str = "Discard upload";
    const ABOUT: &'static str = "Removes a file you uploaded and have not used anywhere.";
    type In = GetIn;
    type Out = Discarded;
}
impl Command for Discard {
    fn run(tx: &mut Tx, i: GetIn) -> Result<Discarded, Fault> {
        let mine = Scope::member(&tx.actor().member);
        let f = tx.get::<File>(&i.file)?.filter(|f| f.place == mine);
        tx.remove(&f.ok_or_else(|| Fault::not_found("unused file of yours with this identifier"))?)?;
        Ok(Discarded {})
    }
}
