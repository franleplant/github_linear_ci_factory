//! Our own format, for tools we do not know and for recordings. Whoever writes it says what kind of
//! check ran, and is not taken at their word for having proved something.

use super::*;

#[derive(Deserialize)]
struct Written {
    /// The version of this format.
    evidence: u32,
    tool: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    results: Vec<Item>,
    #[serde(default)]
    coverage: Vec<Covered>,
}

pub fn read(s: &str) -> Result<Report, String> {
    let w: Written = serde_json::from_str(s).map_err(|e| format!("This is not in the evidence format: {e}."))?;
    if w.evidence != 1 {
        return Err(format!("This is version {} of the evidence format. Version 1 is known here.", w.evidence));
    }
    let mut items = w.results;
    for i in &mut items {
        i.name = short(&i.name, 500);
        if i.kind.method() == Method::Capture
            && i.recording.as_ref().is_none_or(|r| r.file.is_none() && r.text.is_none())
        {
            i.doubt("The recording itself is missing.");
        }
    }
    Ok(Report { tool: short(&w.tool, 100), version: w.version, recognised: false, items, covered: w.coverage })
}
