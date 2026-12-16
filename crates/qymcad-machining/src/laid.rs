//! What the Machining lays in the view: the copy of every part brought in, where its part stood in the CAD when it
//! came, and the table under them - the table of the machine of the active setup when its profile says its size. The
//! one job owned here: the copies read off the section, each by its side file, and the plate asked under them, so the
//! view shows what goes on the machine and not the bodies of the CAD.

use qymcad_cam::{CamSection, PartCopyId, PartEntry, SetupLaid, SetupSide, copy_name};
use qymcad_doc::{DocView, ItemRef, LaidRef, Section, SideFile};
use qymcad_math::{Length, Placement, Relative, Unit3, Vec3};
use qymcad_post::{Machine, Table};
use qymcad_scene::{LaidLook, LaidPlate, PlateReach, PlateSide, PlateUnder};
use qymcad_select::Picked;
use qymcad_tool::{
    BenchLaid, BenchView, HitAnswer, LaidShape, RowKind, SlotFill, SlotKey, SlotPut, SlotValue, Stand, ToolState,
};

use crate::kept::OwnSection;
use crate::kit::{KitAt, machine_of};
use crate::named::{Named, RowSort, SetupSort, item_of};
use crate::section::told;
use crate::setups::SetupSaid;
use crate::sketch_rows::{KINDS, part_meant};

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

/// THE WAY UP TO THE SPINDLE in the frame of a copy placed by `placed`, its setup cutting from `side`.
pub(crate) fn up_in_copy(placed: Placement, side: SetupSide) -> Unit3 {
    placed.rotation.inverse().apply_unit(side.turn().apply_unit(Unit3::Z))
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
    // the active setup on the table of its machine, as the copy it keeps says it; with none, a plate around the parts
    let stand = section
        .active_setup()
        .and_then(|entry| stand_in(&section, KitAt { setup: entry.id, sides: Some(sides), shelves: view.shelves }))
        .unwrap_or_else(|| stand_of(None, None));
    BenchLaid {
        shapes,
        stand: Some(stand),
        records: records(&section),
        carried: crate::sketch_rows::carried(view, &section),
    }
}

/// HOW THE PARTS OF A SETUP LAID AS `laid` STAND on the table of `machine`: cut from their top, as they stand in the
/// world, the table under every body laid; turned over, in a view turned as the setup's axes, the table against the top
/// of its stock - so the parts, the stock, the zero and the path lie as they lie on the machine, the cutter over them.
/// With nothing measured (`None`) as in the world.
pub(crate) fn stand_of(laid: Option<SetupLaid>, machine: Option<&Machine>) -> Stand {
    let flat = Stand { frame: Placement::IDENTITY, plate: table_of(machine) };
    let Some(SetupLaid { stock, frame, .. }) = laid.filter(|laid| laid.frame.rotation != SetupSide::Top.turn()) else {
        return flat;
    };
    // turned about the middle of the stock, so it stays where it stood in the view, at its height over the floor
    let shift = Vec3 { x: 0.0, y: stock.min.y + stock.max.y, z: stock.min.z + stock.max.z };
    Stand {
        frame: Placement { rotation: frame.rotation, shift },
        plate: LaidPlate { under: PlateUnder::Box(stock), side: PlateSide::Above, ..flat.plate },
    }
}

/// How the parts of the setup `at` of `section` stand ([`stand_of`]), on the table of the machine whose copy it keeps;
/// `None` for a setup gone.
pub(crate) fn stand_in(section: &CamSection, at: KitAt<'_>) -> Option<Stand> {
    let setup = section.setup(at.setup)?;
    Some(stand_of(section.measured(setup).ok(), machine_of(&setup.kit, at).as_ref()))
}

/// The setups and the rows of the plan of `section` as the items their rows select.
fn records(section: &CamSection) -> Vec<LaidRef> {
    let setups = section.setups().map(|entry| item_of(Named { id: entry.id, sort: SetupSort::Setup }));
    let rows = section.rows().map(|entry| item_of(Named { id: entry.id, sort: RowSort::of(entry.row) }));
    setups.chain(rows).collect()
}

/// THE SLOT `slot` OF `state` LEFT WITH COPIES OF PARTS ALONE, each thing once: what a tool that works on copies takes
/// of the selection ([`copy_meant`]). A setup or an operation selected is an item as a copy is, and is no part.
pub(crate) fn copies_alone(state: &mut ToolState, slot: &SlotKey, read: CopiesRead<'_>) {
    let Some(fill) = state.slots.remove(slot) else { return };
    let mut copies: Vec<SlotValue> = Vec::new();
    for value in fill.values().iter().filter_map(|value| copy_meant(value, read)) {
        if !copies.contains(&value) {
            copies.push(value);
        }
    }
    if !copies.is_empty() {
        state.slots.insert(slot.clone(), SlotFill::of(copies));
    }
}

/// What copies are read of.
#[derive(Clone, Copy)]
pub(crate) struct CopiesRead<'a> {
    /// The document.
    pub(crate) doc: DocView<'a>,
    /// The section of the parts.
    pub(crate) own: &'a OwnSection,
}

/// WHAT A PICK MEANS TO A TOOL THAT WORKS ON COPIES: a copy or an element of one itself; a sketch or something drawn in
/// it the copy of its part ([`part_meant`]). `None` for another thing the Machining lays and for a sketch of no part.
pub(crate) fn copy_meant(value: &SlotValue, read: CopiesRead<'_>) -> Option<SlotValue> {
    let CopiesRead { doc, own } = read;
    match *value {
        SlotValue::Item(Picked { item: ItemRef::Laid(laid), .. }) => copy_of(laid, own).map(|_| *value),
        SlotValue::Item(Picked { item: ItemRef::Record(id), .. }) if KINDS.contains(&RowKind::of(id)) => {
            let section = own.held_in(doc).ok()?;
            let part = part_meant(&section, doc, id)?;
            Some(SlotValue::Item(Picked::whole(ItemRef::Laid(copy_item(own, part)))))
        }
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            Some(*value)
        }
    }
}

/// `answer` to a click of a tool that works on copies, what it puts in a slot read as the copy it means
/// ([`copy_meant`]); what means no copy - the table, a sketch of no part brought in - refused in words.
pub(crate) fn hit_meant(answer: HitAnswer, read: CopiesRead<'_>) -> HitAnswer {
    let meant = |put: SlotPut| copy_meant(&put.value, read).map(|value| SlotPut { value, ..put });
    let refused = || HitAnswer::Refuse(told(&SetupSaid::PickNoCopy));
    match answer {
        HitAnswer::Fill(put) => meant(put).map_or_else(refused, HitAnswer::Fill),
        HitAnswer::Toggle(put) => meant(put).map_or_else(refused, HitAnswer::Toggle),
        HitAnswer::Replace(_)
        | HitAnswer::Finish(_)
        | HitAnswer::Refuse(_)
        | HitAnswer::HandOver(_)
        | HitAnswer::Pass => answer,
    }
}

/// The table under what is laid: that of `machine` when its profile says its size, else a plate around the bodies.
fn table_of(machine: Option<&Machine>) -> LaidPlate {
    let around = LaidPlate {
        item: LaidRef::new(TABLE, 0),
        reach: PlateReach::AroundBodies { margin: Relative::of(TABLE_MARGIN) },
        thickness: Length::mm(TABLE_DEPTH),
        under: PlateUnder::Bodies,
        side: PlateSide::Below,
    };
    match machine.map(Machine::table) {
        Some(Table::Plate(size)) => LaidPlate {
            reach: PlateReach::Fixed { width: size.width(), depth: size.depth() },
            thickness: size.thickness(),
            ..around
        },
        Some(Table::AroundParts) | None => around,
    }
}
