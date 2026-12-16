//! What the Machining lays in the view: the copy of every part brought in, where its part stood in the CAD when it
//! came, and the table under them - the table of the machine of the active setup when its profile says its size. The
//! one job owned here: the copies read off the section, each by its side file, and the plate asked under them, so the
//! view shows what goes on the machine and not the bodies of the CAD.

use qymcad_cam::{PartCopyId, PartEntry, copy_name};
use qymcad_doc::{LaidRef, Section, SideFile};
use qymcad_math::{Length, Relative};
use qymcad_post::{Machine, Table};
use qymcad_scene::{LaidLook, LaidPlate, PlateReach, PlateUnder};
use qymcad_tool::{BenchLaid, BenchView, LaidShape};

use crate::kept::OwnSection;
use crate::kit::{KitAt, machine_of};

/// The tag the table is laid under: it is no part of the section, so it takes a tag of its own beside the section's.
const TABLE: &str = "machining-table";
/// How far the table reaches past the parts on each side, as a share of their size: a fifth, the margin a part is
/// clamped and cut around on a table before a machine says its own.
const TABLE_MARGIN: f64 = 0.2;
/// How deep the table drawn for a machine that does not say its own is: 3 mm, a sheet under the parts. A plate
/// of 20 mm stands taller than a block of 10 mm on it and reads as a part.
const TABLE_DEPTH: f64 = 3.0;

/// THE ITEM THE COPY OF `part` IS LAID AS in the view: what a click on it picks.
pub(crate) fn copy_item(own: &OwnSection, part: PartCopyId) -> LaidRef {
    LaidRef::new(own.code().as_str(), part.raw())
}

/// THE PART WHOSE COPY `laid` IS, when it is the item of a copy of the section `own` ([`copy_item`]); `None` for the
/// table, the item of another section or of none.
pub(crate) fn copy_of(laid: LaidRef, own: &OwnSection) -> Option<PartCopyId> {
    let part = PartCopyId::of_raw(laid.raw());
    (laid == copy_item(own, part)).then_some(part)
}

/// THE SIDE FILE OF THE COPY OF `entry` in `sides`, the section it is of: the shape a view draws it by; `None` when the
/// section lost it.
pub(crate) fn copy_side<'a>(sides: &'a Section, entry: PartEntry<'_>) -> Option<&'a SideFile> {
    sides.side(&copy_name(entry.id, entry.part.imports)?)
}

/// THE COPIES OF THE PARTS BROUGHT IN and the table under them, read off the section `own`; nothing while the section
/// holds no part or its bytes do not read.
pub(crate) fn laid(view: &BenchView<'_>, own: &OwnSection) -> BenchLaid {
    let Ok(section) = own.held_in(view.doc) else { return BenchLaid::default() };
    let Some(sides) = view.doc.section(own.code()) else { return BenchLaid::default() };
    let shapes: Vec<LaidShape> = section
        .parts()
        .filter_map(|entry| {
            let shape = copy_side(sides, entry)?.clone();
            Some(LaidShape {
                item: copy_item(own, entry.id),
                shape,
                world: entry.part.placed,
                look: LaidLook::Part { of: entry.part.source.component },
            })
        })
        .collect();
    if shapes.is_empty() {
        return BenchLaid::default();
    }
    // the table of the machine of the active setup, as the copy it keeps says it; else a plate around the parts
    let machine = section.active_setup().and_then(|entry| {
        machine_of(&entry.setup.kit, KitAt { setup: entry.id, sides: Some(sides), shelves: view.shelves })
    });
    BenchLaid { shapes, plate: Some(table_under(machine.as_ref())) }
}

/// THE TABLE UNDER WHAT IS LAID: that of `machine` when its profile says its size, else a plate around the bodies.
pub(crate) fn table_under(machine: Option<&Machine>) -> LaidPlate {
    match machine.map(Machine::table) {
        Some(Table::Plate(size)) => LaidPlate {
            item: LaidRef::new(TABLE, 0),
            reach: PlateReach::Fixed { width: size.width(), depth: size.depth() },
            thickness: size.thickness(),
            under: PlateUnder::Bodies,
        },
        Some(Table::AroundParts) | None => LaidPlate {
            item: LaidRef::new(TABLE, 0),
            reach: PlateReach::AroundBodies { margin: Relative::of(TABLE_MARGIN) },
            thickness: Length::mm(TABLE_DEPTH),
            under: PlateUnder::Bodies,
        },
    }
}
