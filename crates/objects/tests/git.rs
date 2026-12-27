//! Everything this crate says about a repository is compared with what the `git` program says.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use objects::pack::{self, Pack};
use objects::{Kind, Mode, Object, Oid, Person, Source, blame, diff, merge, walk};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Repo(PathBuf);
impl Repo {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let r = Repo(std::env::temp_dir().join(format!("objects-{}-{n}", std::process::id())));
        std::fs::create_dir_all(&r.0).unwrap();
        r.git(&["init", "-q", "--bare", "-b", "main"], b"");
        r
    }
    fn try_git(&self, args: &[&str], input: &[u8]) -> Option<Vec<u8>> {
        let mut c = Command::new("git");
        c.args(args).current_dir(&self.0).env("GIT_CONFIG_NOSYSTEM", "1").env("HOME", &self.0);
        let mut c = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let mut to = c.stdin.take().unwrap();
        let input = input.to_vec();
        let feed = std::thread::spawn(move || {
            let _ = to.write_all(&input);
        });
        let out = c.wait_with_output().unwrap();
        feed.join().unwrap();
        out.status.success().then_some(out.stdout)
    }
    fn git(&self, args: &[&str], input: &[u8]) -> Vec<u8> {
        self.try_git(args, input).unwrap_or_else(|| panic!("git {args:?} failed"))
    }
    fn lines(&self, args: &[&str]) -> Vec<String> {
        String::from_utf8(self.git(args, b"")).unwrap().lines().map(Into::into).collect()
    }
    fn packed(&self) -> Pack<Vec<u8>> {
        self.git(&["repack", "-adfq", "--depth=50", "--window=50"], b"");
        let dir = self.0.join("objects/pack");
        let find = |end: &str| {
            let mut all = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().path());
            std::fs::read(all.find(|p| p.to_str().unwrap().ends_with(end)).unwrap()).unwrap()
        };
        Pack::open(find(".pack"), find(".idx")).unwrap()
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
struct Packed(Pack<Vec<u8>>);
impl Source for Packed {
    fn object(&self, id: Oid) -> objects::Result<Option<Object>> {
        self.0.find(id)?.map(|at| self.0.read(at)).transpose()
    }
}

/// One commit: which earlier ones it follows, how its date is off, and what it does to files.
type Step = (Vec<prop::sample::Index>, i64, Vec<(usize, Edit)>);
#[derive(Clone, Debug)]
enum Edit {
    /// Puts lines in at a place.
    Insert(prop::sample::Index, u8),
    Cut(prop::sample::Index),
    Remove,
    /// To another name, which may be taken.
    Move(usize),
    Mode,
}
const NAMES: [&str; 6] = ["a.txt", "lib/b.txt", "lib/deep/c.txt", "lib.txt", "z", "lib/deep"];

fn step() -> impl Strategy<Value = Step> {
    let edit = prop_oneof![
        4 => (any::<prop::sample::Index>(), 1u8..6).prop_map(|(i, n)| Edit::Insert(i, n)),
        2 => any::<prop::sample::Index>().prop_map(Edit::Cut),
        1 => Just(Edit::Remove),
        1 => (0usize..5).prop_map(Edit::Move),
        1 => Just(Edit::Mode),
    ];
    let parents = prop_oneof![4 => prop::collection::vec(any::<prop::sample::Index>(), 1), 1 => prop::collection::vec(any::<prop::sample::Index>(), 0..3)];
    // Now and then a clock is wrong.
    let skew = prop_oneof![8 => Just(0i64), 1 => -500i64..500];
    (parents, skew, prop::collection::vec((0usize..5, edit), 1..4))
}

type Files = BTreeMap<String, (bool, Vec<String>)>;
/// Builds the history with `git fast-import`. Returns the commits, oldest first.
fn build(repo: &Repo, steps: &[Step]) -> Vec<Oid> {
    let parents = |(n, (parents, ..)): (usize, &Step)| {
        let mut parents: Vec<usize> = if n == 0 { vec![] } else { parents.iter().map(|p| p.index(n)).collect() };
        // Mostly on top of something recent.
        if let Some(p) = parents.first_mut() {
            *p = (*p).max(n.saturating_sub(4));
        }
        parents
    };
    build_on(repo, steps, steps.iter().enumerate().map(parents).collect())
}
fn build_on(repo: &Repo, steps: &[Step], parents: Vec<Vec<usize>>) -> Vec<Oid> {
    let mut versions: Vec<Files> = Vec::new();
    let mut input = String::new();
    let mut line = 0;
    for (n, ((_, skew, edits), parents)) in steps.iter().zip(&parents).enumerate() {
        let mut files = parents.first().map(|p| versions[*p].clone()).unwrap_or_default();
        for (f, e) in edits {
            let name = NAMES[*f].to_owned();
            match e {
                Edit::Insert(at, count) => {
                    let lines = &mut files.entry(name).or_default().1;
                    let at = at.index(lines.len() + 1);
                    for _ in 0..*count {
                        // Every line is different, so who wrote it has one right answer.
                        lines.insert(at, format!("line {line} {}", "x".repeat(line % 7)));
                        line += 1;
                    }
                }
                Edit::Cut(at) => {
                    if let Some((_, lines)) = files.get_mut(&name)
                        && lines.len() > 1
                    {
                        lines.remove(at.index(lines.len()));
                    }
                }
                Edit::Remove => drop(files.remove(&name)),
                Edit::Move(to) => {
                    if let Some(f) = files.remove(&name) {
                        files.insert(NAMES[*to].to_owned(), f);
                    }
                }
                Edit::Mode => {
                    files.entry(name).and_modify(|f| f.0 = !f.0);
                }
            }
        }
        let at = 1_700_000_000 + 60 * n as i64 + skew;
        input += &format!("commit refs/heads/c{n}\nmark :{}\n", n + 1);
        input += &format!("author Ada <ada@x> {at} -0330\ncommitter Ben <ben@x> {at} +0530\ndata 7\nchange\n\n");
        for (i, p) in parents.iter().enumerate() {
            input += &format!("{} :{}\n", if i == 0 { "from" } else { "merge" }, p + 1);
        }
        input += "deleteall\n";
        for (name, (exec, lines)) in &files {
            let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
            let mode = if *exec { "100755" } else { "100644" };
            input += &format!("M {mode} inline {name}\ndata {}\n{text}\n", text.len());
        }
        versions.push(files);
    }
    repo.git(&["fast-import", "--quiet", "--export-marks=marks"], input.as_bytes());
    let marks = std::fs::read_to_string(repo.0.join("marks")).unwrap();
    let mut ids: Vec<(usize, Oid)> = marks
        .lines()
        .map(|l| l[1..].split_once(' ').unwrap())
        .map(|(n, id)| (n.parse().unwrap(), id.parse().unwrap()))
        .collect();
    ids.sort();
    ids.into_iter().map(|(_, id)| id).collect()
}
fn ids(lines: &[String]) -> Vec<Oid> {
    lines.iter().map(|l| l.parse().unwrap()).collect()
}

type Picks = Vec<prop::sample::Index>;
fn histories() -> impl Strategy<Value = (Vec<Step>, Picks)> {
    (prop::collection::vec(step(), 2..25), prop::collection::vec(any::<prop::sample::Index>(), 6))
}
fn compare_with_git(steps: &[Step], picks: &Picks) -> Result<(), TestCaseError> {
    let repo = Repo::new();
    let commits = build(&repo, steps);
    let s = Packed(repo.packed());

    // Every object, read out of a pack full of differences, and written again.
    let all = s.0.all().unwrap();
    let listed =
        repo.lines(&["cat-file", "--batch-all-objects", "--batch-check=%(objectname) %(objecttype) %(objectsize)"]);
    prop_assert_eq!(all.len(), listed.len());
    let mut whole = Vec::new();
    for (id, l) in all.iter().zip(&listed) {
        let o = s.need(*id).unwrap();
        prop_assert_eq!(o.id(), *id);
        prop_assert_eq!(&format!("{id} {} {}", o.kind.name(), o.data.len()), l);
        prop_assert_eq!(s.0.header(s.0.find(*id).unwrap().unwrap()).unwrap(), (o.kind, o.data.len() as u64));
        match o.kind {
            Kind::Commit => prop_assert_eq!(&Object::from_commit(&o.commit().unwrap()), &o),
            Kind::Tree => prop_assert_eq!(&Object::from_tree(o.tree().unwrap().into_iter().rev().collect()), &o),
            _ => {}
        }
        whole.push(o);
    }
    // The same one after another, from two places on, as when several look through a pack.
    let places = s.0.places().unwrap();
    let (mut one, mut two) = places.split_at(places.len() / 3);
    if steps.len().is_multiple_of(2) {
        std::mem::swap(&mut one, &mut two);
    }
    let mut turn = s.0.in_turn();
    let mut read = Vec::new();
    for part in [one, two] {
        turn.each(part, 40, |o| read.push((o.id(), o.clone()))).unwrap();
    }
    read.sort_by_key(|r| r.0);
    let wanted = whole.iter().filter(|o| o.kind != Kind::Tree && o.data.len() <= 40).cloned();
    prop_assert_eq!(read, wanted.map(|o| (o.id(), o)).collect::<Vec<_>>());
    for (at, o) in places.iter().map(|at| (*at, turn.read(*at).unwrap())) {
        prop_assert_eq!(s.0.find(o.id()).unwrap(), Some(at));
    }

    let again = pack::write(&whole).unwrap();
    std::fs::write(repo.0.join("new.pack"), &again.pack).unwrap();
    repo.git(&["index-pack", "--strict", "new.pack"], b"");
    prop_assert_eq!(std::fs::read(repo.0.join("new.idx")).unwrap(), again.index);

    for w in picks.windows(2) {
        let (a, b) = (commits[w[0].index(commits.len())], commits[w[1].index(commits.len())]);
        let (x, y) = (a.to_string(), b.to_string());
        let ancestor = repo.try_git(&["merge-base", "--is-ancestor", &x, &y], b"").is_some();
        prop_assert_eq!(walk::is_ancestor(&s, a, b).unwrap(), ancestor);
        let bases = repo.try_git(&["merge-base", "--all", &x, &y], b"").unwrap_or_default();
        let mut bases = ids(&String::from_utf8(bases).unwrap().lines().map(Into::into).collect::<Vec<_>>());
        bases.sort();
        prop_assert_eq!(walk::merge_bases(&s, a, b).unwrap(), bases);

        let new: BTreeSet<Oid> = walk::log(&s, &[b], &[a], 0, 1000).unwrap().into_iter().map(|c| c.0).collect();
        prop_assert_eq!(new, ids(&repo.lines(&["rev-list", &format!("{x}..{y}")])).into_iter().collect());

        // The files that differ, and that the lines said to differ turn one into the other.
        let (ta, tb) = (s.commit(a).unwrap().tree, s.commit(b).unwrap().tree);
        let changes = diff::trees(&s, Some(ta), Some(tb)).unwrap();
        let ours: Vec<String> = changes
            .iter()
            .map(|c| {
                let letter = match (c.before, c.after) {
                    (None, _) => 'A',
                    (_, None) => 'D',
                    _ => 'M',
                };
                format!("{letter}\t{}", c.path)
            })
            .collect();
        prop_assert_eq!(ours, repo.lines(&["diff-tree", "-r", "--name-status", "--no-renames", &x, &y]));
        for c in &changes {
            let read = |w: Option<(Mode, Oid)>| w.map(|w| s.blob(w.1).unwrap()).unwrap_or_default();
            let (old, new) = (read(c.before), read(c.after));
            let (old, new): (Vec<_>, Vec<_>) =
                (old.split_inclusive(|b| *b == b'\n').collect(), new.split_inclusive(|b| *b == b'\n').collect());
            let mut built: Vec<&[u8]> = Vec::new();
            let mut at = 0;
            for h in diff::lines(&old.concat(), &new.concat()) {
                built.extend(&old[at..h.before.start as usize]);
                prop_assert_eq!(built.len(), h.after.start as usize);
                built.extend(&new[h.after.start as usize..h.after.end as usize]);
                at = h.before.end as usize;
            }
            built.extend(&old[at..]);
            prop_assert_eq!(built, new);
        }
    }

    let tip = commits[picks[5].index(commits.len())];
    for path in NAMES {
        let args = ["log", "--format=%H", &tip.to_string(), "--", path];
        let ours = walk::touching(&s, tip, path, 0, 1000, 1000).unwrap();
        prop_assert!(!ours.gave_up);
        let ours: BTreeSet<Oid> = ours.commits.into_iter().map(|c| c.0).collect();
        prop_assert_eq!(ours, ids(&repo.lines(&args)).into_iter().collect(), "log of {}", path);

        // Every line has the one commit that brought it in.
        let theirs = repo.try_git(&["blame", "-s", "-l", "--root", &tip.to_string(), "--", path], b"");
        let ours = blame::blame(&s, tip, path, 1000).unwrap();
        prop_assert_eq!(ours.is_some(), theirs.is_some());
        let (Some(ours), Some(theirs)) = (ours, theirs) else { continue };
        let ours: Vec<String> = ours.iter().flat_map(|p| (0..p.count).map(|_| p.commit.unwrap().to_string())).collect();
        let theirs: Vec<String> = String::from_utf8(theirs).unwrap().lines().map(|l| l[..40].to_owned()).collect();
        prop_assert_eq!(ours, theirs, "blame of {}", path);
    }
    for folder in ["", "lib"] {
        for (name, id) in walk::last_changes(&s, tip, folder, 1000).unwrap() {
            let path = [folder, std::str::from_utf8(&name).unwrap()].join("/");
            let touched = walk::touching(&s, tip, &path, 0, 1000, 1000).unwrap();
            prop_assert!(touched.commits.iter().any(|c| c.0 == id), "{path} was not changed by {id}");
        }
    }
    Ok(())
}

/// Several at a time, because most of the time goes to waiting for `git`.
#[test]
fn answers_about_history_are_those_of_git() {
    std::thread::scope(|s| {
        let all: Vec<_> = (0..4)
            .map(|_| {
                s.spawn(|| {
                    let config = ProptestConfig { cases: 10, failure_persistence: None, ..ProptestConfig::default() };
                    let one = |(steps, picks): (Vec<Step>, Picks)| compare_with_git(&steps, &picks);
                    prop::test_runner::TestRunner::new(config).run(&histories(), one).map_err(|e| e.to_string())
                })
            })
            .collect();
        for t in all {
            t.join().unwrap().unwrap_or_else(|e| panic!("{e}"));
        }
    });
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 40, failure_persistence: None, ..ProptestConfig::default() })]
    /// Bytes that nobody wrote on purpose give an error, and never a crash or a wrong object.
    #[test]
    fn a_damaged_pack_never_passes_for_a_good_one(at in any::<prop::sample::Index>(), bit in 0u8..8, cut in any::<bool>()) {
        let text = |n: usize| Object::new(Kind::Blob, (0..n * 40).map(|i| (i * i / 7) as u8).collect());
        let w = pack::write(&(0..6).map(text).collect::<Vec<_>>()).unwrap();
        for in_index in [false, true] {
            let (mut p, mut i) = (w.pack.clone(), w.index.clone());
            let b = if in_index { &mut i } else { &mut p };
            let at = at.index(b.len());
            if cut { b.truncate(at) } else { b[at] ^= 1 << bit }
            let Ok(p) = Pack::open(p, i) else { continue };
            for n in 0..6 {
                let id = text(n).id();
                if let Ok(Some(o)) = p.find(id).and_then(|f| f.map(|f| p.read(f)).transpose()) {
                    // The identifier shows it. Whoever reads from a pack compares it.
                    prop_assert!(o == text(n) || o.id() != id);
                }
            }
        }
    }
}

/// How often each answer came up while merging, so that a test cannot pass by never asking.
#[derive(Default, Debug)]
struct Merges {
    clean: usize,
    open: usize,
    crossed: usize,
    replayed: usize,
    asked: usize,
}
fn merge_with_git(work: &[(bool, bool, Step)], picks: &Picks, tally: &mut Merges) -> Result<(), TestCaseError> {
    let repo = Repo::new();
    let steps: Vec<Step> = work.iter().map(|w| w.2.clone()).collect();
    // Half of them any history, and half two lines of work.
    let commits = if work[0].0 { build(&repo, &steps) } else { build_on(&repo, &steps, crossing(work)) };
    let s = Packed(repo.packed());
    // Two lines have crossed by their ends, so those are the ones to ask about.
    let recent = if work[0].0 { &commits[..] } else { &commits[commits.len().saturating_sub(5)..] };
    for w in picks.windows(2) {
        let (a, b) = (recent[w[0].index(recent.len())], recent[w[1].index(recent.len())]);
        let ours = merge::commits(&s, a, b).unwrap();
        let args = ["-c", "merge.directoryRenames=false", "merge-tree", "--write-tree", "--name-only"];
        let (x, y) = (a.to_string(), b.to_string());
        let theirs = repo.try_git(&[&args[..], &["--allow-unrelated-histories", &x, &y]].concat(), b"");
        let theirs = theirs.map(|t| String::from_utf8(t).unwrap().trim().to_owned());
        let mine = ours.conflicts.is_empty().then(|| ours.tree.to_string());
        if let (None, Some(theirs)) = (&mine, &theirs) {
            // The one case where this asks and Git does not: Git would lose a file that one side made.
            let theirs: Oid = theirs.parse().unwrap();
            prop_assert!(ours.conflicts.iter().all(|c| c.why == merge::Why::InTheWay), "{:?}", ours.conflicts);
            let all =
                |id: &str| repo.lines(&["ls-tree", "-r", "--object-only", id]).into_iter().collect::<BTreeSet<_>>();
            let kept = all(&theirs.to_string());
            let lost = |c: &merge::Conflict| {
                [c.ours, c.theirs].into_iter().flatten().any(|w| !kept.contains(&w.1.to_string()))
            };
            prop_assert!(ours.conflicts.iter().all(lost), "{:?}", ours.conflicts);
            tally.asked += 1;
            continue;
        }
        prop_assert_eq!(&mine, &theirs, "merging {} and {}: {:?}", a, b, ours.conflicts);
        // Everything the result refers to is in the repository or was made for it.
        let pack = pack::write(&ours.made).unwrap();
        std::fs::write(repo.0.join("made.pack"), pack.pack).unwrap();
        repo.git(&["index-pack", "made.pack"], b"");
        tally.crossed += usize::from(walk::merge_bases(&s, a, b).unwrap().len() > 1);
        if ours.conflicts.is_empty() {
            tally.clean += 1
        } else {
            tally.open += 1
        }

        // One side's own commits on top of the other. Where that works it gives a line of commits
        // whose files are those of the merge, unless a commit was itself a merge.
        let mut own: Vec<_> = walk::log(&s, &[b], &[a], 0, 1000).unwrap();
        own.reverse();
        let ben = Person { name: "Ben".into(), email: "ben@x".into(), at: 1, zone: 0 };
        let ids: Vec<Oid> = own.iter().map(|c| c.0).collect();
        let straight = own.iter().all(|(_, c)| c.parents.len() == 1);
        if let (true, Ok(r)) = (straight, merge::replay(&s, &ids, a, &ben).unwrap()) {
            let made: BTreeMap<Oid, Object> = r.made.iter().map(|o| (o.id(), o.clone())).collect();
            let mut at = a;
            for c in &r.commits {
                let new = made[c].commit().unwrap();
                prop_assert_eq!((&new.parents, &new.author.name), (&vec![at], &"Ada".to_owned()));
                at = *c;
            }
            prop_assert_eq!(at, r.tip);
            tally.replayed += r.commits.len();
        }
    }
    Ok(())
}
/// Two lines of work that take from each other now and then, a little late, so that they part in
/// several places.
fn crossing(work: &[(bool, bool, Step)]) -> Vec<Vec<usize>> {
    let mut lines = [vec![0], vec![0]];
    let mut parents = vec![vec![]];
    for (n, (side, take, _)) in work.iter().enumerate().skip(1) {
        let (mine, other) = (&lines[usize::from(*side)], &lines[usize::from(!*side)]);
        let mut from = vec![mine[mine.len() - 1]];
        from.extend(take.then(|| other[other.len().saturating_sub(2)]).filter(|o| *o > 0));
        from.dedup();
        parents.push(from);
        lines[usize::from(*side)].push(n);
    }
    parents
}
#[test]
fn a_merge_is_the_one_git_would_make() {
    let tallies: Vec<Merges> = std::thread::scope(|s| {
        let one = || {
            let tally = std::cell::RefCell::new(Merges::default());
            let config = ProptestConfig { cases: 60, failure_persistence: None, ..ProptestConfig::default() };
            let test = |(work, picks): (Vec<_>, Picks)| merge_with_git(&work, &picks, &mut tally.borrow_mut());
            let work = prop::collection::vec((any::<bool>(), prop::bool::weighted(0.4), step()), 4..20);
            let picks = prop::collection::vec(any::<prop::sample::Index>(), 6);
            let r = prop::test_runner::TestRunner::new(config).run(&(work, picks), test);
            r.map_err(|e| e.to_string()).map(|()| tally.into_inner())
        };
        let all: Vec<_> = (0..4).map(|_| s.spawn(one)).collect();
        all.into_iter().map(|t| t.join().unwrap().unwrap_or_else(|e| panic!("{e}"))).collect()
    });
    let sum = |f: fn(&Merges) -> usize| tallies.iter().map(f).sum::<usize>();
    let reached = (sum(|t| t.clean), sum(|t| t.open), sum(|t| t.crossed), sum(|t| t.replayed));
    // Rare enough that one run may not meet it. It has a test of its own.
    println!("asked where git loses a file: {}", sum(|t| t.asked));
    assert!(reached.0 > 100 && reached.1 > 100 && reached.2 > 5 && reached.3 > 50, "{reached:?}");
}

/// Two lines of work that crossed where each had added the same file, but only one to be run. What
/// they have in common there is both versions, marked, and not nothing.
#[test]
fn a_file_added_in_two_ways_is_there_where_the_lines_crossed() {
    let repo = Repo::new();
    let commit = |mark: u8, from: &[u8], change: &str| {
        let from: String =
            from.iter().enumerate().map(|(i, m)| format!("{} :{m}\n", if i == 0 { "from" } else { "merge" })).collect();
        format!("commit refs/heads/x{mark}\nmark :{mark}\ncommitter A <a@x> {mark} +0000\ndata 1\nx\n{from}{change}\n")
    };
    let add = |mode: &str, text: &str| format!("M {mode} inline c\ndata {}\n{text}\n", text.len());
    let all = [
        commit(1, &[], "M 100644 inline a\ndata 1\na\n"),
        commit(2, &[1], &add("100755", "one\n")),
        commit(3, &[1], &add("100644", "two\n")),
        // One is rid of the file, and the other keeps the first version.
        commit(4, &[2, 3], "D c\n"),
        commit(5, &[3, 2], &add("100755", "one\n")),
    ];
    repo.git(&["fast-import", "--quiet"], all.concat().as_bytes());
    let at = |b: &str| repo.lines(&["rev-parse", b])[0].parse::<Oid>().unwrap();
    let (a, b) = (at("x4"), at("x5"));
    let s = Packed(repo.packed());
    assert_eq!(walk::merge_bases(&s, a, b).unwrap().len(), 2);
    assert!(repo.try_git(&["merge-tree", "--write-tree", "x4", "x5"], b"").is_none());
    let ours = merge::commits(&s, a, b).unwrap();
    assert_eq!(ours.conflicts.iter().map(|c| c.why).collect::<Vec<_>>(), [merge::Why::DeletedByUs]);
}

/// Two lines of work that crossed where one had moved a file that both changed. What they have in
/// common is that file with both versions marked. One side is rid of it, and the other has a longer
/// one elsewhere, which is just under half the same because of what the marks say.
#[test]
fn what_is_marked_where_lines_crossed_is_what_git_marks() {
    let repo = Repo::new();
    let commit = |mark: u8, from: &[u8], change: &str| {
        let from: String =
            from.iter().enumerate().map(|(i, m)| format!("{} :{m}\n", if i == 0 { "from" } else { "merge" })).collect();
        format!(
            "commit refs/heads/x{mark}\nmark :{mark}\ncommitter A <a@x> {mark} +0000\ndata 1\nx\n{from}deleteall\n{change}\n"
        )
    };
    let file = |path: &str, lines: &[usize]| {
        let text: String = lines.iter().map(|n| format!("line {n} {}\n", "x".repeat(n % 7))).collect();
        format!("M 100644 inline {path}\ndata {}\n{text}\n", text.len())
    };
    let all = [
        commit(1, &[], &file("lib.txt", &[3, 2, 1, 0])),
        commit(2, &[1], &file("lib.txt", &[4, 6, 5, 3, 2, 1, 0])),
        commit(3, &[1], &file("a.txt", &[2, 1, 0])),
        commit(4, &[3, 2], &file("b.txt", &[11, 12])),
        commit(5, &[2, 3], &file("lib.txt", &[4, 6, 18, 17, 5, 16, 15, 14, 13, 3, 2, 1, 0])),
    ];
    repo.git(&["fast-import", "--quiet"], all.concat().as_bytes());
    let at = |b: &str| repo.lines(&["rev-parse", b])[0].parse::<Oid>().unwrap();
    let (a, b) = (at("x4"), at("x5"));
    let s = Packed(repo.packed());
    assert_eq!(walk::merge_bases(&s, a, b).unwrap().len(), 2);
    let theirs = String::from_utf8(repo.git(&["merge-tree", "--write-tree", "x5", "x4"], b"")).unwrap();
    for (a, b) in [(a, b), (b, a)] {
        let ours = merge::commits(&s, a, b).unwrap();
        assert!(ours.conflicts.is_empty(), "{:?}", ours.conflicts);
        assert_eq!(ours.tree.to_string(), theirs.trim());
    }
}

/// One side moves a file. The other does the same, and then makes a new file where it was. Git takes
/// the new one for a change to the moved file, and leaves it out without a word.
#[test]
fn a_new_file_where_a_moved_one_was_is_not_lost() {
    let repo = Repo::new();
    let file = "M 100644 inline z\ndata 12\n1\n2\n3\n4\n5\n6\n\n";
    let old = file.replace(" z\n", " old\n");
    let commit = |mark: u8, change: &str| {
        let from = if mark > 1 { "from :1\n" } else { "" };
        format!("commit refs/heads/x{mark}\nmark :{mark}\ncommitter A <a@x> {mark} +0000\ndata 1\nx\n{from}{change}\n")
    };
    let all = [
        commit(1, &old),
        commit(2, &format!("{file}M 100644 inline old\ndata 4\nnew\n\n")),
        commit(3, &format!("{file}D old\n")),
    ];
    repo.git(&["fast-import", "--quiet"], all.concat().as_bytes());
    let at = |b: &str| repo.lines(&["rev-parse", b])[0].parse::<Oid>().unwrap();
    let (a, b) = (at("x2"), at("x3"));
    let s = Packed(repo.packed());
    for (a, b) in [(a, b), (b, a)] {
        let ours = merge::commits(&s, a, b).unwrap();
        assert_eq!(ours.conflicts.iter().map(|c| c.why).collect::<Vec<_>>(), [merge::Why::InTheWay]);
    }
    // Should Git ever change its mind, this is no longer an exception.
    let theirs = String::from_utf8(repo.git(&["merge-tree", "--write-tree", "x2", "x3"], b"")).unwrap();
    assert_eq!(repo.lines(&["ls-tree", "--name-only", theirs.trim()]), ["z"]);
}

/// One side deletes the only file that the other moves out of a folder, so the folder ends up the
/// same on both sides.
#[test]
fn a_file_moved_on_one_side_and_deleted_on_the_other_is_asked_about() {
    let repo = Repo::new();
    let commit = |mark: u8, change: &str| {
        let from = if mark > 1 { "from :1\n" } else { "" };
        format!("commit refs/heads/x{mark}\nmark :{mark}\ncommitter A <a@x> {mark} +0000\ndata 1\nx\n{from}{change}\n")
    };
    let file = |path: &str| format!("M 100644 inline {path}\ndata 4\none\n\n");
    let all = [
        commit(1, &(file("lib/a") + &file("lib/b").replace("one", "two"))),
        commit(2, "D lib/b\n"),
        commit(3, "R lib/b b\n"),
    ];
    repo.git(&["fast-import", "--quiet"], all.concat().as_bytes());
    let at = |b: &str| repo.lines(&["rev-parse", b])[0].parse::<Oid>().unwrap();
    let (a, b) = (at("x2"), at("x3"));
    let s = Packed(repo.packed());
    assert!(repo.try_git(&["merge-tree", "--write-tree", "x2", "x3"], b"").is_none());
    let ours = merge::commits(&s, a, b).unwrap();
    assert_eq!(ours.conflicts.iter().map(|c| c.why).collect::<Vec<_>>(), [merge::Why::DeletedByUs]);
}

/// As above, where one side moved a file to where the other made one, and the lines crossed after.
#[test]
fn a_file_moved_to_where_another_was_made_is_both_where_the_lines_crossed() {
    let repo = Repo::new();
    let commit = |mark: u8, from: &[u8], change: &str| {
        let from: String =
            from.iter().enumerate().map(|(i, m)| format!("{} :{m}\n", if i == 0 { "from" } else { "merge" })).collect();
        format!("commit refs/heads/x{mark}\nmark :{mark}\ncommitter A <a@x> {mark} +0000\ndata 1\nx\n{from}{change}\n")
    };
    let file = |path: &str, text: &str| format!("M 100644 inline {path}\ndata 4\n{text}\n\n");
    let all = [
        commit(1, &[], &file("old", "one")),
        commit(2, &[1], "R old new\n"),
        commit(3, &[1], &("D old\n".to_owned() + &file("new", "two"))),
        commit(4, &[2, 3], &file("new", "one")),
        commit(5, &[3, 2], &file("new", "two")),
    ];
    repo.git(&["fast-import", "--quiet"], all.concat().as_bytes());
    let at = |b: &str| repo.lines(&["rev-parse", b])[0].parse::<Oid>().unwrap();
    let (a, b) = (at("x4"), at("x5"));
    let s = Packed(repo.packed());
    assert!(repo.try_git(&["merge-tree", "--write-tree", "x4", "x5"], b"").is_none());
    let ours = merge::commits(&s, a, b).unwrap();
    assert_eq!(ours.conflicts.iter().map(|c| c.why).collect::<Vec<_>>(), [merge::Why::Lines]);
}
