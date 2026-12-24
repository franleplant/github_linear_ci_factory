//! Files over SSH, for editors and `scp`: the part of a workbench's SSH that runs inside its container,
//! so it sees and may change just what programs there do. It speaks version 3, as OpenSSH does.
//!
//! <https://datatracker.ietf.org/doc/html/draft-ietf-secsh-filexfer-02>

use rustix::fs::OFlags;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, File, FileTimes, Metadata, OpenOptions, Permissions, ReadDir};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, FileExt, MetadataExt, OpenOptionsExt, PermissionsExt, fchown, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The longest request, and the most that is read at once.
const LONGEST: usize = 1 << 20;
const PIECE: usize = 256 << 10;
/// How many can be open at once.
const OPEN: usize = 256;
/// How many names of a folder go in one answer.
const NAMES: usize = 100;

const STATUS: u8 = 101;
const HANDLE: u8 = 102;
const DATA: u8 = 103;
const NAME: u8 = 104;
const ATTRS: u8 = 105;

enum Opened {
    File(File),
    Folder(ReadDir),
}
enum No {
    /// There is nothing more to read.
    End,
    /// It is not what the protocol says.
    Unclear,
    Unknown,
    Went(io::Error),
}
impl From<io::Error> for No {
    fn from(e: io::Error) -> No {
        No::Went(e)
    }
}
type Answer = Result<(u8, Vec<u8>), No>;

/// Reads what a request holds, in order.
struct Fields<'a>(&'a [u8]);
impl<'a> Fields<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], No> {
        let (this, rest) = self.0.split_at_checked(n).ok_or(No::Unclear)?;
        self.0 = rest;
        Ok(this)
    }
    fn u32(&mut self) -> Result<u32, No> {
        self.take(4)?.try_into().map(u32::from_be_bytes).map_err(|_| No::Unclear)
    }
    fn u64(&mut self) -> Result<u64, No> {
        self.take(8)?.try_into().map(u64::from_be_bytes).map_err(|_| No::Unclear)
    }
    fn bytes(&mut self) -> Result<&'a [u8], No> {
        let n = self.u32()?;
        self.take(n as usize)
    }
    fn path(&mut self) -> Result<&'a Path, No> {
        let p = self.bytes()?;
        Ok(Path::new(OsStr::from_bytes(if p.is_empty() { b"." } else { p })))
    }
    fn change(&mut self) -> Result<Change, No> {
        let has = self.u32()?;
        let mut c = Change::default();
        if has & 1 != 0 {
            c.size = Some(self.u64()?);
        }
        if has & 2 != 0 {
            c.owner = Some((self.u32()?, self.u32()?));
        }
        if has & 4 != 0 {
            c.mode = Some(self.u32()? & 0o7777);
        }
        if has & 8 != 0 {
            c.times = Some((self.u32()?, self.u32()?));
        }
        Ok(c)
    }
}
/// What is to be different about a file.
#[derive(Default)]
struct Change {
    size: Option<u64>,
    owner: Option<(u32, u32)>,
    mode: Option<u32>,
    /// When it was last read and changed, in seconds since 1970.
    times: Option<(u32, u32)>,
}
impl Change {
    fn make(&self, f: &File) -> io::Result<()> {
        if let Some(n) = self.size {
            f.set_len(n)?;
        }
        if let Some((user, group)) = self.owner {
            fchown(f, Some(user), Some(group))?;
        }
        if let Some(m) = self.mode {
            f.set_permissions(Permissions::from_mode(m))?;
        }
        if let Some((read, changed)) = self.times {
            let at = |s: u32| UNIX_EPOCH + Duration::from_secs(s.into());
            f.set_times(FileTimes::new().set_accessed(at(read)).set_modified(at(changed)))?;
        }
        Ok(())
    }
}

fn put(to: &mut Vec<u8>, bytes: &[u8]) {
    to.extend(u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_be_bytes());
    to.extend(bytes);
}
fn seconds(t: io::Result<SystemTime>) -> u32 {
    let since = t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |d| u32::try_from(d.as_secs()).unwrap_or(u32::MAX))
}
fn told(to: &mut Vec<u8>, m: &Metadata) {
    to.extend(15_u32.to_be_bytes());
    to.extend(m.size().to_be_bytes());
    for n in [m.uid(), m.gid(), m.mode(), seconds(m.accessed()), seconds(m.modified())] {
        to.extend(n.to_be_bytes());
    }
}
/// A line about a file, for people.
fn line(name: &[u8], m: &Metadata) -> Vec<u8> {
    let kind = match m.file_type() {
        t if t.is_dir() => 'd',
        t if t.is_symlink() => 'l',
        _ => '-',
    };
    let may = (0..9).map(|n| if m.mode() >> (8 - n) & 1 == 1 { ['r', 'w', 'x'][n % 3] } else { '-' });
    let may: String = std::iter::once(kind).chain(may).collect();
    let mut all = format!("{may} {:>3} {:<5} {:<5} {:>10} ", m.nlink(), m.uid(), m.gid(), m.size()).into_bytes();
    all.extend(name);
    all
}
fn named(all: &[(Vec<u8>, Option<Metadata>)]) -> (u8, Vec<u8>) {
    let mut to = u32::try_from(all.len()).unwrap_or(0).to_be_bytes().to_vec();
    for (name, m) in all {
        put(&mut to, name);
        match m {
            Some(m) => {
                put(&mut to, &line(name, m));
                told(&mut to, m);
            }
            None => {
                put(&mut to, name);
                to.extend(0_u32.to_be_bytes());
            }
        }
    }
    (NAME, to)
}
fn about(m: &Metadata) -> (u8, Vec<u8>) {
    let mut to = Vec::new();
    told(&mut to, m);
    (ATTRS, to)
}
fn status(code: u32, text: &str) -> (u8, Vec<u8>) {
    let mut to = code.to_be_bytes().to_vec();
    put(&mut to, text.as_bytes());
    put(&mut to, b"en");
    (STATUS, to)
}
/// The whole path, also of something that is not there yet.
fn whole(path: &Path) -> io::Result<PathBuf> {
    match (fs::canonicalize(path), path.parent(), path.file_name()) {
        (Err(e), Some(folder), Some(name)) if e.kind() == ErrorKind::NotFound => {
            let folder = if folder.as_os_str().is_empty() { Path::new(".") } else { folder };
            Ok(fs::canonicalize(folder)?.join(name))
        }
        (r, _, _) => r,
    }
}

#[derive(Default)]
struct Open {
    all: BTreeMap<u32, Opened>,
    next: u32,
}
impl Open {
    fn keep(&mut self, o: Opened) -> Answer {
        if self.all.len() >= OPEN {
            return Err(io::Error::other("Too many files are open").into());
        }
        self.next = self.next.wrapping_add(1);
        self.all.insert(self.next, o);
        let mut to = Vec::new();
        put(&mut to, &self.next.to_be_bytes());
        Ok((HANDLE, to))
    }
    fn number(f: &mut Fields) -> Result<u32, No> {
        f.bytes()?.try_into().map(u32::from_be_bytes).map_err(|_| No::Unclear)
    }
    fn file(&self, f: &mut Fields) -> Result<&File, No> {
        match self.all.get(&Open::number(f)?) {
            Some(Opened::File(file)) => Ok(file),
            _ => Err(No::Unclear),
        }
    }
    fn answer(&mut self, kind: u8, f: &mut Fields) -> Answer {
        match kind {
            3 => {
                let (path, how, c) = (f.path()?, f.u32()?, f.change()?);
                let is = |bit: u32| how & bit != 0;
                let mut o = OpenOptions::new();
                o.read(is(1)).write(is(2)).append(is(4)).mode(c.mode.unwrap_or(0o666));
                if is(8) {
                    o.create(true).truncate(is(16)).create_new(is(32));
                } else {
                    o.truncate(is(16));
                }
                self.keep(Opened::File(o.open(path)?))
            }
            4 => match self.all.remove(&Open::number(f)?) {
                Some(_) => Ok(status(0, "")),
                None => Err(No::Unclear),
            },
            5 => {
                let (file, at, most) = (self.file(f)?, f.u64()?, f.u32()?);
                let mut data = vec![0; PIECE.min(most as usize)];
                let n = file.read_at(&mut data, at)?;
                if n == 0 {
                    return Err(No::End);
                }
                let mut to = Vec::with_capacity(n + 4);
                put(&mut to, &data[..n]);
                Ok((DATA, to))
            }
            6 => {
                let (file, at, data) = (self.file(f)?, f.u64()?, f.bytes()?);
                file.write_all_at(data, at)?;
                Ok(status(0, ""))
            }
            7 => Ok(about(&fs::symlink_metadata(f.path()?)?)),
            8 => Ok(about(&self.file(f)?.metadata()?)),
            9 => {
                let (path, c) = (f.path()?, f.change()?);
                let mut o = OpenOptions::new();
                // Without waiting for the other end of what is no file.
                o.read(c.size.is_none()).write(c.size.is_some());
                c.make(&o.custom_flags(OFlags::NONBLOCK.bits().cast_signed()).open(path)?)?;
                Ok(status(0, ""))
            }
            10 => {
                let file = self.file(f)?;
                f.change()?.make(file)?;
                Ok(status(0, ""))
            }
            11 => {
                let folder = fs::read_dir(f.path()?)?;
                self.keep(Opened::Folder(folder))
            }
            12 => {
                let Some(Opened::Folder(all)) = self.all.get_mut(&Open::number(f)?) else { return Err(No::Unclear) };
                let some: Vec<_> = all
                    .by_ref()
                    .take(NAMES)
                    .filter_map(|e| e.ok())
                    .map(|e| (e.file_name().as_bytes().to_vec(), e.metadata().ok()))
                    .collect();
                if some.is_empty() { Err(No::End) } else { Ok(named(&some)) }
            }
            13 => done(fs::remove_file(f.path()?)),
            14 => {
                let (path, c) = (f.path()?, f.change()?);
                done(fs::DirBuilder::new().mode(c.mode.unwrap_or(0o777)).create(path))
            }
            15 => done(fs::remove_dir(f.path()?)),
            16 => Ok(named(&[(whole(f.path()?)?.as_os_str().as_bytes().to_vec(), None)])),
            17 => Ok(about(&fs::metadata(f.path()?)?)),
            18 => {
                let (from, to) = (f.path()?, f.path()?);
                // This version of the protocol says that nothing is replaced.
                if fs::symlink_metadata(to).is_ok() {
                    return Err(io::Error::from(ErrorKind::AlreadyExists).into());
                }
                done(fs::rename(from, to))
            }
            19 => Ok(named(&[(fs::read_link(f.path()?)?.as_os_str().as_bytes().to_vec(), None)])),
            20 => {
                // OpenSSH has them the other way around than the protocol, and everyone follows it.
                let (to, at) = (f.path()?, f.path()?);
                done(symlink(to, at))
            }
            200 => match f.bytes()? {
                b"posix-rename@openssh.com" => done(fs::rename(f.path()?, f.path()?)),
                b"fsync@openssh.com" => done(self.file(f)?.sync_all()),
                _ => Err(No::Unknown),
            },
            _ => Err(No::Unknown),
        }
    }
}
fn done(r: io::Result<()>) -> Answer {
    Ok(r.map(|()| status(0, ""))?)
}

/// Answers until the other side has nothing more to ask.
pub fn serve(mut from: impl Read, mut to: impl Write) -> io::Result<()> {
    let mut open = Open::default();
    loop {
        let mut length = [0; 4];
        match from.read_exact(&mut length) {
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Ok(()),
            r => r?,
        }
        let length = u32::from_be_bytes(length) as usize;
        if length > LONGEST {
            return Err(io::Error::other("The request is too long"));
        }
        let mut asked = vec![0; length];
        from.read_exact(&mut asked)?;
        let mut f = Fields(&asked);
        let mut answer = vec![0; 4];
        match (f.take(1), f.u32()) {
            (Ok([1]), Ok(_)) => {
                answer.push(2);
                answer.extend(3_u32.to_be_bytes());
                for name in ["posix-rename@openssh.com", "fsync@openssh.com"] {
                    put(&mut answer, name.as_bytes());
                    put(&mut answer, b"1");
                }
            }
            (Ok([kind]), Ok(id)) => {
                let (kind, rest) = open.answer(*kind, &mut f).unwrap_or_else(|no| match no {
                    No::End => status(1, "There is nothing more"),
                    No::Unclear => status(5, "This request is not understood"),
                    No::Unknown => status(8, "This is not possible here"),
                    No::Went(e) => {
                        let code = match e.kind() {
                            ErrorKind::NotFound => 2,
                            ErrorKind::PermissionDenied => 3,
                            _ => 4,
                        };
                        status(code, &e.to_string())
                    }
                });
                answer.push(kind);
                answer.extend(id.to_be_bytes());
                answer.extend(rest);
            }
            _ => return Err(io::Error::other("The request is too short")),
        }
        let length = u32::try_from(answer.len() - 4).unwrap_or(0);
        answer[..4].copy_from_slice(&length.to_be_bytes());
        to.write_all(&answer)?;
        to.flush()?;
    }
}
