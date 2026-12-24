//! What takes up room in the file store, for `admin::usage` (ADM-3).

use admin::usage::{Read, Sized, Sizes};
use kernel::*;

fn of<R: Record>(v: &View, after: Option<&str>, limit: usize, size: fn(&R) -> u64) -> Result<Sized, Fault> {
    let page = v.list::<R>(&(), after, limit)?;
    Ok(Sized { items: page.items.iter().map(|r| (r.scope(), size(r))).collect(), next: page.next })
}
/// What is kept twice counts twice, because it stays until both are gone.
pub fn sizes() -> Sizes {
    let tables: Vec<Read> = vec![
        |v, a, n| of::<files::File>(v, a, n, |f| f.size),
        |v, a, n| of::<::code::model::Pack>(v, a, n, |p| p.size),
        |v, a, n| of::<::code::large::LargeFile>(v, a, n, |f| f.size),
    ];
    Sizes { tables }
}
