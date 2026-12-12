//! What the checks of the section share: the text of a section written now, written again as an older version wrote
//! it.

use qymcad_cam::SECTION_VERSION;

/// The text `text` of a section written now with every field of `fields` taken out wherever it stands (a field that
/// opens a bracket taken out to its closing line) and the version `version` written in place of this one's.
#[must_use]
pub(crate) fn as_version(text: &str, fields: &[&str], version: u32) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut skipping: Option<usize> = None;
    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        if let Some(depth) = skipping {
            let trimmed = line.trim_start();
            if indent == depth && [')', ']', '}'].iter().any(|close| trimmed.starts_with(*close)) {
                skipping = None;
            }
            continue;
        }
        let trimmed = line.trim_start();
        let Some(field) = fields.iter().find(|field| trimmed.starts_with(&format!("{field}:"))) else {
            out.push(line);
            continue;
        };
        let rest = trimmed.trim_start_matches(&format!("{field}:")).trim();
        if rest.ends_with('(') || rest.ends_with('[') || rest.ends_with('{') {
            skipping = Some(indent);
        }
    }
    out.join("\n").replacen(&format!("version: {SECTION_VERSION}"), &format!("version: {version}"), 1)
}
