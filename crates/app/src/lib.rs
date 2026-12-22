//! The whole product as one registry. Adding an area is one line here and one in `Cargo.toml`.

pub use keel_kernel::Registry;

pub fn registry() -> Registry {
    let r = Registry::default();
    let r = keel_access::register(r);
    keel_tickets::register(r)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_name_is_used_once_and_says_what_it_does() {
        let r = super::registry();
        assert!(r.duplicates.is_empty(), "registered twice: {:?}", r.duplicates);
        for op in r.ops.values() {
            assert!(op.name.split_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()), "{}", op.name);
            assert!(op.about.ends_with('.'), "{} needs a sentence about it", op.name);
        }
    }
}
