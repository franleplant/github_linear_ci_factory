//! Git's packet lines: four hexadecimal digits of length, then that many bytes less four.

use std::io::{self, Read, Write};

#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Data(Vec<u8>),
    /// `0000`, the end of a list.
    Flush,
    /// `0001` or `0002`, which divide a list.
    Other,
}

pub fn read(from: &mut dyn Read) -> io::Result<Line> {
    let mut size = [0; 4];
    from.read_exact(&mut size)?;
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "this is not Git's protocol");
    let size = std::str::from_utf8(&size).ok().and_then(|s| usize::from_str_radix(s, 16).ok()).ok_or_else(bad)?;
    match size {
        0 => Ok(Line::Flush),
        1 | 2 => Ok(Line::Other),
        3 | 65521.. => Err(bad()),
        n => {
            let mut data = vec![0; n - 4];
            from.read_exact(&mut data)?;
            Ok(Line::Data(data))
        }
    }
}
/// As [`read`], where a connection may also have ended.
pub fn read_or_end(from: &mut dyn Read) -> io::Result<Option<Line>> {
    let mut first = [0; 1];
    if from.read(&mut first)? == 0 {
        return Ok(None);
    }
    read(&mut first.as_slice().chain(from)).map(Some)
}

/// The most one line carries.
pub const FULL: usize = 65516;
pub fn write(to: &mut dyn Write, data: &[u8]) -> io::Result<()> {
    write!(to, "{:04x}", data.len() + 4)?;
    to.write_all(data)
}
pub fn flush(to: &mut dyn Write) -> io::Result<()> {
    to.write_all(b"0000")
}
