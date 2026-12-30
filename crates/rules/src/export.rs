//! What goes into an export (ADM-8, ACC-13).

/// What was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked {
    /// Of the whole organization, by an administrator, and not only of what is one's own.
    pub whole: bool,
    /// The members were told that it has private conversations.
    pub announced: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    /// Whoever asked can see it now.
    pub sees: bool,
    /// It is theirs: they wrote it, made it, or it is about them.
    pub own: bool,
    /// It is only someone else's, such as a draft or an inbox.
    pub kept_by_another: bool,
}

/// Whether something that a record in the export refers to is named there. `sees` says whether whoever
/// asked can see it now.
pub fn is_named(asked: Asked, sees: bool) -> bool {
    sees || (asked.whole && asked.announced)
}
pub fn goes_in(asked: Asked, record: Record) -> bool {
    !record.kept_by_another && is_named(asked, record.sees) && (record.own || asked.whole)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn any() -> (Asked, Record) {
        let asked = Asked { whole: kani::any(), announced: kani::any() };
        (asked, Record { sees: kani::any(), own: kani::any(), kept_by_another: kani::any() })
    }

    /// ACC-13. All cases: what whoever asked cannot see goes in only when the whole organization
    /// was told, and what is only someone else's never does.
    #[kani::proof]
    fn nothing_unseen_goes_in_without_an_announcement() {
        let (asked, record) = any();
        assert_eq!(is_named(asked, record.sees), record.sees || (asked.whole && asked.announced));
        if goes_in(asked, record) {
            assert!(record.sees || (asked.whole && asked.announced));
            assert!(!record.kept_by_another);
            assert!(asked.whole || record.own);
        }
    }
    /// ADM-8. All cases: whatever they can see and may have does go in, and announcing an export
    /// never takes anything out of it.
    #[kani::proof]
    fn nothing_is_left_out() {
        let (asked, record) = any();
        if record.sees && !record.kept_by_another && (asked.whole || record.own) {
            assert!(goes_in(asked, record));
        }
        if goes_in(Asked { announced: false, ..asked }, record) {
            assert!(goes_in(Asked { announced: true, ..asked }, record));
        }
    }
}
