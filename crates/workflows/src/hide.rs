//! Hides secrets in what a step writes (G14): each value as it is, and in the encodings that programs
//! commonly put it through. Works on a stream, however it is cut into pieces.
//!
//! It cannot recognise a value that a step takes apart or disguises on purpose.

use aho_corasick::AhoCorasick;
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};

/// What is shown instead.
pub const INSTEAD: &str = "***";
/// Shorter values are refused when a secret is saved: hiding them would hide ordinary text.
pub const SHORTEST: usize = 8;

/// Hides `values` in a stream of bytes.
pub struct Hider {
    find: Option<AhoCorasick>,
    /// Every form of every value.
    all: Vec<Vec<u8>>,
    longest: usize,
    /// Not shown yet, because a value may have started in it. With each byte, whether to hide it.
    held: Vec<(u8, bool)>,
    hiding: bool,
}

fn is_break(b: u8) -> bool {
    b == b'\n' || b == b'\r'
}

/// Every way a value may appear.
fn forms(value: &str) -> Vec<Vec<u8>> {
    let bytes = value.as_bytes();
    let mut all = vec![bytes.to_vec()];
    // Programs often print one line of a longer value, such as a private key.
    all.extend(value.lines().map(|l| l.trim().as_bytes().to_vec()));
    all.push(value.trim().as_bytes().to_vec());
    // Inside other base64, a value can start at any of three positions. The characters at the ends
    // depend on what is around it, so they are left out.
    for before in 0..3usize {
        let mut padded = vec![0u8; before];
        padded.extend(bytes);
        let from = (before * 8).div_ceil(6);
        let to = padded.len() * 8 / 6;
        for code in [&STANDARD_NO_PAD, &URL_SAFE_NO_PAD] {
            all.push(code.encode(&padded).as_bytes()[from..to].to_vec());
        }
    }
    let each = |f: &dyn Fn(u8) -> String| bytes.iter().map(|b| f(*b)).collect::<String>().into_bytes();
    let plain = |b: u8, also: &[u8]| b.is_ascii_alphanumeric() || also.contains(&b);
    all.push(each(&|b| format!("{b:02x}")));
    all.push(each(&|b| format!("{b:02X}")));
    // Which signs are left as they are differs between programs.
    for also in [&b""[..], b"-_.~", b"-_.~!*'()", b"-_.*", b"-_.~/"] {
        all.push(each(&|b| if plain(b, also) { char::from(b).into() } else { format!("%{b:02X}") }));
        all.push(each(&|b| if plain(b, also) { char::from(b).into() } else { format!("%{b:02x}") }));
        let plus = |b: u8| if b == b' ' { "+".into() } else { format!("%{b:02X}") };
        all.push(each(&|b| if plain(b, also) { char::from(b).into() } else { plus(b) }));
    }
    // In JSON, in a shell's quotes, and in XML.
    let json = serde_json::Value::from(value).to_string();
    all.push(json.as_bytes()[1..json.len() - 1].to_vec());
    all.push(json[1..json.len() - 1].replace('/', "\\/").into_bytes());
    all.push(value.replace('\'', "'\\''").into_bytes());
    let xml = value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    all.push(xml.replace('"', "&quot;").into_bytes());
    all.push(xml.into_bytes());
    // Lines are ignored when looking, because many programs break long encoded text into them.
    all.iter_mut().for_each(|f| f.retain(|b| !is_break(*b)));
    all.retain(|f| f.len() >= SHORTEST);
    all.sort();
    all.dedup();
    all
}

impl Hider {
    pub fn new<'a>(values: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut h = Hider::none();
        h.add(values)?;
        Ok(h)
    }
    /// Hides these too, in what comes from now on and in what is not shown yet.
    pub fn add<'a>(&mut self, values: impl IntoIterator<Item = &'a str>) -> Result<(), String> {
        self.all.extend(values.into_iter().flat_map(forms));
        self.longest = self.all.iter().map(Vec::len).max().unwrap_or(0);
        if !self.all.is_empty() {
            self.find = Some(AhoCorasick::new(&self.all).map_err(|e| e.to_string())?);
        }
        Ok(())
    }

    /// Hides nothing.
    pub fn none() -> Self {
        Hider { find: None, all: Vec::new(), longest: 0, held: Vec::new(), hiding: false }
    }

    /// Takes more of the stream, and gives back what can be shown by now.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        let Some(find) = &self.find else { return bytes.to_vec() };
        self.held.extend(bytes.iter().map(|b| (*b, false)));
        let places: Vec<usize> = (0..self.held.len()).filter(|i| !is_break(self.held[*i].0)).collect();
        let text: Vec<u8> = places.iter().map(|i| self.held[*i].0).collect();
        // Overlapping ones too, or a value that repeats itself would leave its end behind.
        for m in find.find_overlapping_iter(&text) {
            self.held[places[m.start()]..=places[m.end() - 1]].iter_mut().for_each(|(_, hide)| *hide = true);
        }
        // From here on, a value may have started and not ended.
        let open = text.len().saturating_sub(self.longest - 1);
        let ready = places.get(open).copied().unwrap_or(self.held.len());
        self.show(ready)
    }
    /// The rest, once the stream has ended.
    pub fn finish(mut self) -> Vec<u8> {
        self.show(self.held.len())
    }
    fn show(&mut self, count: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(count);
        for (b, hide) in self.held.drain(..count) {
            if !hide {
                out.push(b);
            } else if !self.hiding {
                out.extend(INSTEAD.bytes());
            }
            self.hiding = hide;
        }
        out
    }

    /// Hides them in one whole text.
    pub fn text(values: &[String], text: &str) -> Result<String, String> {
        let mut h = Hider::new(values.iter().map(String::as_str))?;
        let mut out = h.feed(text.as_bytes());
        out.extend(h.finish());
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn contains(all: &[u8], part: &[u8]) -> bool {
        all.windows(part.len()).any(|w| w == part)
    }

    proptest! {
        /// Whatever is around a value, however it is written, and wherever the stream is cut.
        #[test]
        fn no_common_form_of_a_secret_gets_through(
            value in "[a-zA-Z0-9 /+&'\"é%-]{8,40}",
            before in "[ -~]{0,30}", after in "[ -~]{0,30}",
            way in 0usize..8,
            cuts in proptest::collection::vec(1usize..20, 1..60),
        ) {
            let percent = |b: u8| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") };
            let whole = format!("{before}{value}{after}");
            // In base64 the ends of a value share characters with what is around it, so what must
            // not get through is the middle.
            let (text, kept_out) = match way {
                0 => (whole, value.clone()),
                1..=3 => {
                    let pad = "x".repeat(way - 1);
                    let inside = STANDARD_NO_PAD.encode(format!("{pad}{value}"));
                    let inner = inside[(way + 1)..inside.len() - 2].to_owned();
                    (STANDARD_NO_PAD.encode(format!("{pad}{value}{after}")), inner)
                }
                4 => {
                    let hex: String = value.bytes().map(|b| format!("{b:02x}")).collect();
                    (format!("{before}{hex}{after}"), hex)
                }
                5 => {
                    let url: String = value.bytes().map(percent).collect();
                    (format!("{before}{url}{after}"), url)
                }
                6 => {
                    let json = serde_json::to_string(&value).unwrap();
                    (format!("{{\"{before}\":{json}}}"), json[1..json.len() - 1].to_owned())
                }
                // Twice in a row, sharing nothing.
                _ => (format!("{value}{value}"), value.clone()),
            };
            let mut h = Hider::new([value.as_str()]).unwrap();
            let (mut out, mut rest) = (Vec::new(), text.as_bytes());
            for cut in cuts.iter().cycle() {
                if rest.is_empty() {
                    break;
                }
                let (now, later) = rest.split_at((*cut).min(rest.len()));
                out.extend(h.feed(now));
                rest = later;
            }
            out.extend(h.finish());
            prop_assert!(!contains(&out, kept_out.as_bytes()), "{}", String::from_utf8_lossy(&out));
            prop_assert!(contains(&out, INSTEAD.as_bytes()));
            // Cutting it differently changes nothing.
            prop_assert_eq!(String::from_utf8_lossy(&out), Hider::text(std::slice::from_ref(&value), &text).unwrap());
        }

        /// One that is added while the stream runs is hidden as if it had been known from the start.
        #[test]
        fn a_value_can_be_added_later(value in "[a-z]{8,20}", other in "[A-Z]{8,20}", before in "[ -~]{0,30}") {
            let mut h = Hider::new([other.as_str()]).unwrap();
            let mut out = h.feed(before.as_bytes());
            h.add([value.as_str()]).unwrap();
            out.extend(h.feed(format!(" {value} {other}").as_bytes()));
            out.extend(h.finish());
            let expected = Hider::text(&[value, other], &before).unwrap() + " *** ***";
            prop_assert_eq!(String::from_utf8_lossy(&out), expected);
        }

        #[test]
        fn everything_else_is_left_as_it_was(text in "[a-m\n ]{0,200}", value in "[n-z]{8,20}") {
            prop_assert_eq!(Hider::text(&[value], &text).unwrap(), text);
        }
    }

    #[test]
    fn a_value_that_overlaps_itself_leaves_nothing_behind() {
        assert_eq!(Hider::text(&["abcabcab".into()], "x abcabcabcab y").unwrap(), "x *** y");
        let key = "-----BEGIN KEY-----\nMIIEvQIBADANBg\n-----END KEY-----";
        assert_eq!(Hider::text(&[key.into()], "read MIIEvQIBADANBg").unwrap(), "read ***");
        // As the base64 program prints it, in lines.
        let (value, code) = ("long secret ".repeat(12), STANDARD_NO_PAD.encode("long secret ".repeat(12)));
        let lines: Vec<&str> = code.as_bytes().chunks(76).map(|l| std::str::from_utf8(l).unwrap()).collect();
        assert_eq!(Hider::text(&[value], &format!("a\n{}\nb", lines.join("\n"))).unwrap(), "a\n***\nb");
    }
}
