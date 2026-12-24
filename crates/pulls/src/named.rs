//! Tickets that a description says it closes, as in "Closes #k3f9". People and models write that out
//! of habit, and expect it to count.

const CLOSING: [&str; 9] = ["close", "closes", "closed", "fix", "fixes", "fixed", "resolve", "resolves", "resolved"];
/// Before a closing word, these turn it around.
const NOT: [&str; 6] = ["not", "never", "partly", "partially", "cannot", "without"];

/// Without what is between these, to the end if the second one is missing.
fn without(text: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(from) {
        out.push_str(before);
        out.push(' ');
        rest = after.split_once(to).map_or("", |(_, rest)| rest);
    }
    out + rest
}

/// The identifier in `#k3f9`, `ticket:k3f9`, or the address of a ticket.
fn ticket(word: &str) -> Option<&str> {
    let word = word.trim_matches(|c: char| ".,;:!?()[]<>*_\"'".contains(c));
    let path = word.split_once("/tickets/t/").or_else(|| word.split_once("/at/ticket:")).map(|(_, id)| id);
    let id = path.or_else(|| word.strip_prefix('#')).or_else(|| word.strip_prefix("ticket:"))?;
    let id = id.split(['/', '?', '#', ')']).next()?;
    // A number is a pull request.
    let named = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric()) && id.parse::<u64>().is_err();
    named.then_some(id)
}

/// Each once, in the order they are named. Whether they exist is for the caller to see.
pub fn closed_by(description: &str) -> Vec<String> {
    let text = without(description, "<!--", "-->");
    let text = without(&without(&text, "```", "```"), "`", "`");
    let mut found: Vec<String> = Vec::new();
    // What someone else said is quoted.
    for line in text.lines().filter(|l| !l.trim_start().starts_with('>')) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let mut closing = false;
        for (n, word) in words.iter().enumerate() {
            let plain = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
            if CLOSING.contains(&plain.as_str()) {
                let before = n.checked_sub(1).map(|b| words[b].to_lowercase()).unwrap_or_default();
                closing = !NOT.contains(&before.as_str()) && !before.ends_with("n't");
            } else if let Some(id) = ticket(word).filter(|_| closing) {
                if !found.iter().any(|f| f == id) {
                    found.push(id.to_owned());
                }
                // "Closes #a, #b and #c" goes on. "Closes #a. See #b" does not.
                closing = !word.ends_with(['.', ';']);
            } else if !["and", "&", "+", ","].contains(word) {
                closing = false;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::closed_by;

    #[test]
    fn tickets_that_a_description_closes_are_found() {
        for (text, ids) in [
            ("Closes #k3f9", vec!["k3f9"]),
            ("This fixes #k3f9, #a1b2 and ticket:c3d4. See #e5f6.", vec!["k3f9", "a1b2", "c3d4"]),
            ("**Resolves:** [the bug](https://x.example/acme/tickets/t/k3f9)", vec![]),
            ("Resolves https://x.example/acme/tickets/t/k3f9", vec!["k3f9"]),
            ("Fixed: #k3f9\n\nCloses #k3f9", vec!["k3f9"]),
            ("Does not close #k3f9. Doesn't fix #a1b2. Partly resolves #c3d4", vec![]),
            ("Closes the gap in #k3f9", vec![]),
            ("Related to #k3f9", vec![]),
            ("Closes #12", vec![]),
            ("`Closes #k3f9` <!-- Closes #a1b2 -->\n```\nCloses #c3d4\n```\n> Closes #e5f6", vec![]),
            ("Closes #k3f9 <!-- never ended", vec!["k3f9"]),
        ] {
            assert_eq!(closed_by(text), ids, "{text}");
        }
    }
}
