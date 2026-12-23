//! Names of branches and tags, and patterns over names and paths.

/// Whether Git accepts this as the name of a branch or tag, by the rules of `git
/// check-ref-format`. It is stricter in one way: names have to be text without spaces that only
/// look like one.
pub fn is_ref_name(name: &str) -> bool {
    let part = |p: &str| !p.is_empty() && !p.starts_with('.') && !p.ends_with(".lock");
    let forbidden = |c: char| c.is_control() || c.is_whitespace() || "~^:?*[\\\u{7f}".contains(c);
    !name.is_empty()
        && name.len() <= 200
        && name != "@"
        && !name.starts_with('-')
        && !name.ends_with('.')
        && !name.contains("..")
        && !name.contains("@{")
        && !name.chars().any(forbidden)
        && name.split('/').all(part)
}

/// Whether a pattern covers a name. `*` stands for anything within one part between slashes, `**`
/// for any number of parts, and `?` for one character. Everything else stands for itself.
pub fn matches(pattern: &str, name: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let name: Vec<&str> = name.split('/').collect();
    // `here[n]`: the pattern so far covers the first `n` parts.
    let mut here = vec![false; name.len() + 1];
    here[0] = true;
    for p in pattern {
        let mut next = vec![false; name.len() + 1];
        for n in 0..=name.len() {
            if p == "**" {
                next[n] = here[n] || (n > 0 && next[n - 1]);
            } else if n > 0 {
                next[n] = here[n - 1] && part(p, name[n - 1]);
            }
        }
        here = next;
    }
    here[name.len()]
}
fn part(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
    let (mut i, mut j) = (0, 0);
    // Where to go back to when what follows the last `*` does not fit.
    let mut star = None;
    while j < n.len() {
        if i < p.len() && p[i] == '*' {
            star = Some((i, j));
            i += 1;
        } else if i < p.len() && (p[i] == '?' || p[i] == n[j]) {
            (i, j) = (i + 1, j + 1);
        } else if let Some((at, from)) = star {
            star = Some((at, from + 1));
            (i, j) = (at + 1, from + 1);
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The definition, written out without any cleverness.
    fn slow(p: &[char], n: &[char]) -> bool {
        match p.split_first() {
            None => n.is_empty(),
            Some(('*', rest)) => (0..=n.len()).any(|k| slow(rest, &n[k..])),
            Some((c, rest)) => n.first().is_some_and(|d| *c == '?' || c == d) && slow(rest, &n[1..]),
        }
    }
    proptest! {
        #[test]
        fn a_part_is_covered_as_defined(p in "[ab*?]{0,8}", n in "[ab]{0,8}") {
            prop_assert_eq!(part(&p, &n), slow(&p.chars().collect::<Vec<_>>(), &n.chars().collect::<Vec<_>>()));
        }
        #[test]
        fn a_name_accepted_here_is_accepted_by_git(name in "[a.@{/~*-]{1,7}|[a-c/.]{1,9}(\\.lock)?") {
            #[allow(clippy::disallowed_methods)]
            let git = std::process::Command::new("git").args(["check-ref-format", "--branch", &name]).output().unwrap();
            prop_assert!(!is_ref_name(&name) || git.status.success(), "{}", name);
        }
    }
    #[test]
    fn patterns_cover_what_people_expect() {
        for (p, yes, no) in [
            ("main", "main", "main2"),
            ("release/*", "release/1.2", "release/1/2"),
            ("release/**", "release/1/2", "releases"),
            ("**", "a/b/c", "\u{0}"),
            ("**/migrations/*.sql", "db/x/migrations/1.sql", "migrations/x/1.sql"),
            ("**/migrations/*.sql", "migrations/1.sql", "1.sql"),
            ("v?.*", "v1.0", "v10"),
        ] {
            assert!(matches(p, yes), "{p} {yes}");
            assert!(p == "**" || !matches(p, no), "{p} {no}");
        }
    }
}
