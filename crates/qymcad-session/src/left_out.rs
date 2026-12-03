//! WHAT A DRAWING DID NOT BRING IN, SAID BY KIND: every entity that did not come in as its file has it is named once,
//! under what happened to it, as the released program said it (`import_door.rs`: "Not read: TEXT 3, HATCH 1"; the
//! types of an IGES drawing under `io-iges-skipped` and `import-invalid`, `file_doors.rs` `drawing_note`). A text or a
//! hatch lost without a word is found missing only later, by the person, on the drawing. A product of a model file
//! that gave no face is named the same way, the rest of the file brought in.

use qymcad_io::{EntityName, FormatId, LeftOutCount, LeftOutWhy};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};

/// The warnings of what a drawing of `format` did not bring in, one for each reason any entity has, in the released
/// order: drawn another way, left out for its numbers, not read.
pub(crate) fn left_out_notices(format: FormatId, left_out: &[LeftOutCount]) -> Vec<Notice> {
    let mut notices = Vec::new();
    for why in [LeftOutWhy::Redrawn, LeftOutWhy::Invalid, LeftOutWhy::NotRead] {
        let counts: Vec<&LeftOutCount> = left_out.iter().filter(|count| count.why == why).collect();
        if counts.is_empty() {
            continue;
        }
        let list = Arg::Text(counts.iter().map(|count| listed(count, format)).collect::<Vec<_>>().join(", "));
        let phrase = match why {
            LeftOutWhy::NotRead if format == FormatId::Iges => {
                let total = counts.iter().map(|count| count.count).fold(0u64, u64::saturating_add);
                Phrase::new(key!("io-iges-skipped")).with("n", Arg::count(total)).with("kinds", list)
            }
            LeftOutWhy::NotRead => Phrase::new(key!("import-not-read")).with("list", list),
            LeftOutWhy::Invalid => Phrase::new(key!("import-invalid")).with("list", list),
            LeftOutWhy::Redrawn => Phrase::new(key!("import-redrawn")).with("list", list),
        };
        notices.push(Notice { tone: Tone::Warning, phrase });
    }
    notices
}

/// THE PRODUCTS OF A MODEL FILE THAT CAME IN EMPTY, said once as not read: the nodes whose shape gave no face, by the
/// name the file gives each, its number in the file where it gives none. `None` when every product came in.
pub(crate) fn skipped_notice(tree: &qymcad_kernel_port::ExactTree) -> Option<Notice> {
    if tree.skipped.is_empty() {
        return None;
    }
    let named = |at: &qymcad_kernel_port::NodeIndex| {
        let node = usize::try_from(at.index).ok().and_then(|index| tree.nodes.get(index));
        let name = node.and_then(|node| node.name.clone()).filter(|name| !name.trim().is_empty());
        name.unwrap_or_else(|| format!("#{}", at.index))
    };
    let list = Arg::Text(tree.skipped.iter().map(named).collect::<Vec<_>>().join(", "));
    Some(Notice { tone: Tone::Warning, phrase: Phrase::new(key!("import-not-read")).with("list", list) })
}

/// One kind and how many of it, as the released words listed them: "TEXT 3" for a kind a DXF or an SVG names,
/// "406 x3" for an IGES type.
fn listed(count: &LeftOutCount, format: FormatId) -> String {
    let kind = match &count.what {
        EntityName::Named { name } => name.clone(),
        EntityName::IgesType { number } => number.to_string(),
    };
    match format {
        FormatId::Iges => format!("{kind} x{}", count.count),
        FormatId::Qcad
        | FormatId::Qpart
        | FormatId::Step
        | FormatId::Stl
        | FormatId::Obj
        | FormatId::Ply
        | FormatId::Glb
        | FormatId::ThreeMf
        | FormatId::Amf
        | FormatId::Dxf
        | FormatId::Svg => format!("{kind} {}", count.count),
    }
}
