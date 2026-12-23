//! Which license a text is, for packages that only bring its text along.

/// The words that tell a license from the others, in the order in which they are tried.
const TOLD_BY: [(&str, &[&str]); 16] = [
    ("AGPL-3.0", &["gnu affero general public license", "version 3"]),
    ("LGPL-3.0", &["gnu lesser general public license", "version 3"]),
    ("LGPL-2.1", &["gnu lesser general public license", "version 2.1"]),
    ("GPL-3.0", &["gnu general public license", "version 3"]),
    ("GPL-2.0", &["gnu general public license", "version 2"]),
    ("MPL-2.0", &["mozilla public license", "2.0"]),
    ("EPL-2.0", &["eclipse public license", "2.0"]),
    ("Apache-2.0", &["apache license", "version 2.0"]),
    ("BSL-1.0", &["boost software license"]),
    ("CC0-1.0", &["cc0 1.0 universal"]),
    ("Unlicense", &["free and unencumbered software released into the public domain"]),
    ("BSD-3-Clause", &["redistribution and use in source and binary forms", "neither the name"]),
    ("BSD-3-Clause", &["redistribution and use in source and binary forms", "names of its contributors"]),
    ("BSD-2-Clause", &["redistribution and use in source and binary forms", "this list of conditions"]),
    ("ISC", &["permission to use, copy, modify, and", "distribute this software for any purpose"]),
    ("MIT", &["permission is hereby granted, free of charge", "without restriction"]),
];
/// Its short name in the SPDX list. Nothing if it is none of the frequent ones.
pub fn of_text(text: &str) -> Option<&'static str> {
    // A longer license can name others near its end.
    let start: String = text.chars().take(6000).collect();
    let words = start.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let mut found = TOLD_BY.iter().filter(|(_, all)| all.iter().all(|w| words.contains(w)));
    let first = found.next()?.0;
    // Two in one file are for different parts of it, which only a person can tell apart.
    let families =
        ["permission is hereby granted, free of charge", "apache license", "redistribution and use in source"];
    (families.iter().filter(|f| words.contains(**f)).count() < 2).then_some(first)
}
/// The last part of a Python classifier, such as `License :: OSI Approved :: MIT License`.
pub fn of_classifier(classifier: &str) -> Option<&str> {
    let name = classifier.strip_prefix("License :: ")?.rsplit(" :: ").next()?;
    (name != "OSI Approved").then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequent_licenses_are_told_apart() {
        let mit = "MIT License\n\nPermission is hereby granted, free of\ncharge, to any person ... without restriction";
        assert_eq!(of_text(mit), Some("MIT"));
        let bsd = "Redistribution and use in source and binary forms ... this list of conditions";
        assert_eq!(of_text(bsd), Some("BSD-2-Clause"));
        assert_eq!(of_text(&format!("{bsd} Neither the name of Google")), Some("BSD-3-Clause"));
        assert_eq!(of_text(&format!("{bsd} {mit}")), None);
        assert_eq!(of_text("All rights reserved."), None);
        assert_eq!(of_classifier("License :: OSI Approved :: BSD License"), Some("BSD License"));
        assert_eq!(of_classifier("License :: OSI Approved"), None);
    }
}
