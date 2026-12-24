//! Reading and writing in a folder that a step could change. The step may have put links there that
//! lead out of it, and the runner can read more than the step, so links are never followed.

use std::fs;
use std::io;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt, chown};
use std::path::{Component, Path, PathBuf};
use workflows::expr::fits;

fn refused(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why.to_owned())
}

/// Where `path` is in the folder, if no part of it is a link. It does not have to exist.
pub fn inside(root: &Path, path: &str) -> io::Result<PathBuf> {
    let mut at = root.to_owned();
    for part in Path::new(path).components() {
        match part {
            Component::Normal(p) => at.push(p),
            Component::CurDir => continue,
            Component::RootDir if at == root => continue,
            _ => return Err(refused("the path leads out of the folder")),
        }
        match fs::symlink_metadata(&at) {
            Ok(m) if m.is_symlink() => return Err(refused("part of the path is a link")),
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(at)
}

/// Opens a file to read it, and nothing else: no link, no device, and no pipe that would wait.
pub fn open(at: &Path) -> io::Result<fs::File> {
    let f = careful(fs::OpenOptions::new().read(true), 0o644).open(at)?;
    if f.metadata()?.is_file() { Ok(f) } else { Err(refused("this is not a file")) }
}
/// Opens a file to replace what is in it, or makes it.
pub fn write(at: &Path) -> io::Result<fs::File> {
    let f = careful(fs::OpenOptions::new().write(true).create(true), 0o644).open(at)?;
    if !f.metadata()?.is_file() {
        return Err(refused("this is not a file"));
    }
    f.set_len(0)?;
    Ok(f)
}
/// Follows no link and waits for nothing. A new file can be used by those that `mode` says.
#[cfg_attr(not(unix), allow(unused_variables))]
pub fn careful(o: &mut fs::OpenOptions, mode: u32) -> &mut fs::OpenOptions {
    #[cfg(unix)]
    {
        use rustix::fs::OFlags;
        o.mode(mode).custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits().cast_signed());
    }
    o
}
/// Says who may use a file or folder, where that is a number.
#[cfg_attr(not(unix), allow(unused_variables))]
pub fn allow(at: &Path, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    fs::set_permissions(at, fs::Permissions::from_mode(mode))?;
    Ok(())
}

/// Makes a folder and those above it, owned by `owner`.
pub fn make(root: &Path, path: &str, owner: Option<u32>) -> io::Result<PathBuf> {
    let to = inside(root, path)?;
    let mut at = root.to_owned();
    for part in to.strip_prefix(root).map_err(|_| refused("the path leads out of the folder"))? {
        at.push(part);
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut new = fs::DirBuilder::new();
        #[cfg(unix)]
        new.mode(0o755);
        match new.create(&at) {
            Ok(()) => own(&at, owner)?,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Ok(to)
}
/// The same for something that is open.
#[cfg(unix)]
pub fn own_open(at: impl std::os::fd::AsFd, owner: Option<u32>) -> io::Result<()> {
    owner.map_or(Ok(()), |o| std::os::unix::fs::fchown(at, Some(o), Some(o)))
}
#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)]
pub fn own(_: &Path, _: Option<u32>) -> io::Result<()> {
    Ok(())
}
#[cfg(unix)]
pub fn own(at: &Path, owner: Option<u32>) -> io::Result<()> {
    owner.map_or(Ok(()), |o| chown(at, Some(o), Some(o)))
}

/// Removes a folder and all that is in it, also where it was closed to its owner.
pub fn remove(at: &Path) -> io::Result<()> {
    match fs::remove_dir_all(at) {
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {}
        done => return done,
    }
    let mut closed = vec![at.to_owned()];
    while let Some(d) = closed.pop() {
        if fs::symlink_metadata(&d)?.is_dir() {
            allow(&d, 0o700)?;
            closed.extend(fs::read_dir(&d)?.flatten().map(|e| e.path()));
        }
    }
    fs::remove_dir_all(at)
}

/// The files that a pattern names, in order. `*` is any part of a name and `**` any folders. A
/// folder's name stands for everything in it.
pub fn find(root: &Path, pattern: &str) -> io::Result<Vec<String>> {
    let parts: Vec<&str> = pattern.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    let plain = parts.iter().take_while(|p| !p.contains(['*', '?'])).count();
    let Ok(start) = inside(root, &parts[..plain].join("/")) else { return Ok(Vec::new()) };
    let mut found = Vec::new();
    let mut open = vec![start];
    while let Some(at) = open.pop() {
        let Ok(meta) = fs::symlink_metadata(&at) else { continue };
        if meta.is_dir() {
            for e in fs::read_dir(&at)? {
                open.push(e?.path());
            }
        } else if meta.is_file()
            // A name that is no text cannot be asked for.
            && let Some(name) = at.strip_prefix(root).ok().and_then(Path::to_str)
            && let name = name.replace(std::path::MAIN_SEPARATOR, "/")
            && fits(pattern, &name)
        {
            found.push(name);
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn temporary(name: &str) -> PathBuf {
        let at = std::env::temp_dir().join(format!("runner-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(&at).unwrap();
        at
    }

    #[test]
    fn a_link_never_leads_out_of_the_folder() {
        let root = temporary("links");
        fs::write(root.join("real"), "x").unwrap();
        symlink("/etc", root.join("out")).unwrap();
        symlink("/etc/passwd", root.join("file")).unwrap();
        symlink("real", root.join("near")).unwrap();
        for bad in ["out/passwd", "out", "file", "near", "../x", "a/../../x"] {
            assert!(inside(&root, bad).is_err(), "{bad}");
            assert!(make(&root, bad, None).is_err(), "{bad}");
        }
        assert!(inside(&root, "real").is_ok() && inside(&root, "not/there").is_ok());
        for all in ["**", "*", "out/*", "out", "file", "out/passwd"] {
            let found = find(&root, all).unwrap();
            assert!(found.iter().all(|f| f == "real"), "{all}: {found:?}");
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_pattern_finds_what_it_names() {
        let root = temporary("find");
        for f in ["a.xml", "out/b.xml", "out/deep/c.xml", "out/d.txt"] {
            make(&root, Path::new(f).parent().unwrap().to_str().unwrap(), None).unwrap();
            fs::write(root.join(f), "").unwrap();
        }
        for (pattern, found) in [
            ("a.xml", vec!["a.xml"]),
            ("*.xml", vec!["a.xml"]),
            ("**/*.xml", vec!["a.xml", "out/b.xml", "out/deep/c.xml"]),
            ("out/*.xml", vec!["out/b.xml"]),
            ("out/**", vec!["out/b.xml", "out/d.txt", "out/deep/c.xml"]),
            ("out", vec!["out/b.xml", "out/d.txt", "out/deep/c.xml"]),
            ("./out/deep/", vec!["out/deep/c.xml"]),
            ("o*/deep", vec!["out/deep/c.xml"]),
            ("missing/*", vec![]),
        ] {
            assert_eq!(find(&root, pattern).unwrap(), found, "{pattern}");
        }
        fs::remove_dir_all(&root).unwrap();
    }
}
