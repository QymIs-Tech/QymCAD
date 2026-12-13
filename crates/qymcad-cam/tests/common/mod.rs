//! What the checks of the section share: the text of a section written now, written again as an older version wrote
//! it.

use std::sync::Arc;

use qymcad_cam::{
    Bring, CamOp, CamSection, ChainEdge, ChainTaken, CopyHeld, ImportAsk, Made, PartCopyId, PartSource,
    SECTION_VERSION, apply,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{BodyRef, BodySlot, IdAlloc, Name, NameId};
use qymcad_math::{Bits128, Frame3, Placement, Point2, Point3, Span3, Vec3};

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

/// A section with parts brought in, and their ids in the order brought.
pub(crate) struct Brought {
    /// The section.
    pub(crate) section: CamSection,
    /// The parts brought in.
    pub(crate) parts: Vec<PartCopyId>,
}

/// A section of `extents.len()` parts brought in, each reaching as its box.
pub(crate) fn brought(extents: &[Span3]) -> Brought {
    let mut ids = IdAlloc::past(1, None);
    let component = ids.fresh();
    let bodies = extents
        .iter()
        .map(|extent| {
            bring_of(
                PartSource { component, body: BodyRef { node: ids.fresh(), slot: BodySlot { index: 0 } } },
                *extent,
            )
        })
        .collect();
    let applied = apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies })).expect("brought in");
    let Made::Parts(parts) = applied.made else { panic!("parts brought in") };
    Brought { section: applied.section, parts }
}

/// The body of `source` brought in, reaching as `extent`, its copy one byte.
pub(crate) fn bring_of(source: PartSource, extent: Span3) -> Bring {
    Bring {
        source,
        name: Name::Given(String::from("Part")),
        recipe: Bits128::of(1),
        copy: CopyHeld::Taken(Arc::from(vec![1u8])),
        placed: Placement::IDENTITY,
        extent,
    }
}

/// A box of a corner and a size.
pub(crate) fn span(corner: Point3, size: Vec3) -> Span3 {
    Span3 { min: corner, max: Point3 { x: corner.x + size.x, y: corner.y + size.y, z: corner.z + size.z } }
}

/// A closed square chain on `part`, or three sides of it.
pub(crate) fn chain(part: PartCopyId, sides: usize) -> ChainTaken {
    let c = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 20.0, y: 0.0 },
        Point2 { x: 20.0, y: 20.0 },
        Point2 { x: 0.0, y: 20.0 },
    ];
    let edges = (0..sides)
        .map(|k| ChainEdge {
            name: ron::from_str::<NameId>(&format!("(hash: {k})")).expect("a name"),
            curve: Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] }),
        })
        .collect();
    ChainTaken { part, imports: 1, plane: Frame3::WORLD, edges }
}
