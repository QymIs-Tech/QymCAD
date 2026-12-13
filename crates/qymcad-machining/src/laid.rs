//! What the Machining lays in the view: the copy of every part brought in, where its part stood in the CAD when it
//! came, and the table under them. The one job owned here: the copies read off the section, each by its side file, and
//! the plate asked under them, so the view shows what goes on the machine and not the bodies of the CAD.

use qymcad_cam::{PartCopyId, copy_name};
use qymcad_doc::LaidRef;
use qymcad_math::{Length, Relative};
use qymcad_scene::{LaidLook, LaidPlate};
use qymcad_tool::{BenchLaid, BenchView, LaidShape, SectionCode};

use crate::section::held_in;

/// The tag the table is laid under: it is no part of the section, so it takes a tag of its own beside the section's.
const TABLE: &str = "machining-table";
/// How far the table reaches past the parts on each side, as a share of their size: a fifth, the margin a part is
/// clamped and cut around on a table before a machine says its own.
const TABLE_MARGIN: f64 = 0.2;
/// How deep the table is: 20 mm, a plate of a router's table read at a glance under a part of tens of millimetres.
const TABLE_DEPTH: f64 = 20.0;

/// THE ITEM THE COPY OF `part` IS LAID AS in the view: what a click on it picks.
pub(crate) fn copy_item(code: &SectionCode, part: PartCopyId) -> LaidRef {
    LaidRef::new(code.code().as_str(), part.raw())
}

/// THE PART WHOSE COPY `laid` IS, when it is the item of a copy of the section `code` ([`copy_item`]); `None` for the
/// table, the item of another section or of none.
pub(crate) fn copy_of(laid: LaidRef, code: &SectionCode) -> Option<PartCopyId> {
    let part = PartCopyId::of_raw(laid.raw());
    (laid == copy_item(code, part)).then_some(part)
}

/// THE COPIES OF THE PARTS BROUGHT IN and the table under them, read off the section `code`; nothing while the section
/// holds no part or its bytes do not read.
pub(crate) fn laid(view: &BenchView<'_>, code: &SectionCode) -> BenchLaid {
    let Ok(section) = held_in(view.doc, code) else { return BenchLaid::default() };
    let Some(sides) = view.doc.section(code.code()) else { return BenchLaid::default() };
    let shapes: Vec<LaidShape> = section
        .parts()
        .filter_map(|entry| {
            let shape = sides.side(&copy_name(entry.id, entry.part.imports)?)?.clone();
            Some(LaidShape {
                item: copy_item(code, entry.id),
                shape,
                world: entry.part.placed,
                look: LaidLook::Part { of: entry.part.source.component },
            })
        })
        .collect();
    if shapes.is_empty() {
        return BenchLaid::default();
    }
    let plate = LaidPlate {
        item: LaidRef::new(TABLE, 0),
        margin: Relative::of(TABLE_MARGIN),
        thickness: Length::mm(TABLE_DEPTH),
    };
    BenchLaid { shapes, plate: Some(plate) }
}
