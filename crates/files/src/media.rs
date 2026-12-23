//! What kind of file something is, from its first bytes. What a client says about its own upload
//! is not used, because a browser acts on the type it is told.

/// How many of the first bytes are looked at.
pub const LOOK: usize = 4096;

const MARKS: &[(usize, &[u8], &str)] = &[
    (0, b"\x89PNG\r\n\x1a\n", "image/png"),
    (0, b"\xff\xd8\xff", "image/jpeg"),
    (0, b"GIF87a", "image/gif"),
    (0, b"GIF89a", "image/gif"),
    (8, b"WEBP", "image/webp"),
    (4, b"ftypavif", "image/avif"),
    (4, b"ftypqt", "video/quicktime"),
    (4, b"ftypM4A", "audio/mp4"),
    (4, b"ftyp", "video/mp4"),
    (0, b"\x1a\x45\xdf\xa3", "video/webm"),
    (8, b"WAVE", "audio/wav"),
    (0, b"ID3", "audio/mpeg"),
    (0, b"\xff\xfb", "audio/mpeg"),
    (0, b"OggS", "audio/ogg"),
    (0, b"%PDF-", "application/pdf"),
    (0, b"PK\x03\x04", "application/zip"),
    (0, b"\x1f\x8b", "application/gzip"),
];

pub fn of(start: &[u8]) -> &'static str {
    for (at, mark, media) in MARKS {
        if start.get(*at..).is_some_and(|s| s.starts_with(mark)) {
            return media;
        }
    }
    if is_text(start) { "text/plain; charset=utf-8" } else { "application/octet-stream" }
}

/// UTF-8 without the bytes that only programs and pictures contain. The last character may be cut
/// off, since this is only the start.
pub fn is_text(start: &[u8]) -> bool {
    let whole = match std::str::from_utf8(start) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none() && start.len() - e.valid_up_to() < 4,
    };
    whole && !start.contains(&0)
}

/// Whether a browser can show it in a page. Everything else is only ever saved.
pub fn is_shown(media: &str) -> bool {
    ["image/", "video/", "audio/"].iter().any(|k| media.starts_with(k))
}
