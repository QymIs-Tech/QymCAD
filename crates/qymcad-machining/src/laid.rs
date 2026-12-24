//! What the Machining lays in the view: the copy of every part brought in, where the section lays it, and the table
//! under them ([`crate::table`]). The one job owned here: the copies read off the section, each by its side file, and
//! what a pick of one means, so the view shows what goes on the machine and not the bodies of the CAD.

use qymcad_cam::{CamSection, PartCopyId, PartEntry, SetupId, SetupSide, copy_name};
use qymcad_doc::{DocView, ElementOf, ItemRef, LaidRef, NameId, Section, SideFile, TopoKind};
use qymcad_math::{Placement, Unit3};
use qymcad_scene::LaidLook;
use qymcad_select::{Picked, SubRef};
use qymcad_tool::{
    BenchLaid, BenchView, HitAnswer, LaidShape, Pick, RowKind, SlotFill, SlotKey, SlotPut, SlotValue, ToolSpec,
    ToolState, usual,
};

use crate::eyes::Hidden;
use crate::kept::OwnSection;
use crate::kit::{KitFrom, kit_now};
use crate::named::{FixtureSort, Named, RowSort, SetupSort, item_of};
use crate::section::told;
use crate::setups::SetupSaid;
use crate::sketch_rows::{KINDS, part_meant};
use crate::table::{PartsSeen, Stood, Under, stand_of};

/// THE ITEM THE COPY OF `part` IS LAID AS in the view: what a click on it picks.
pub(crate) fn copy_item(own: &OwnSection, part: PartCopyId) -> LaidRef {
    LaidRef::new(own.code().as_str(), part.raw())
}

/// THE FACE OR THE EDGE `name` OF THE COPY LAID AS `copy` PICKED, as the slot of a tool holds it.
pub(crate) fn part_of_copy(copy: LaidRef, kind: TopoKind, name: NameId) -> SlotValue {
    SlotValue::Item(Picked { item: ItemRef::Laid(copy), sub: Some(SubRef::on(ElementOf::Laid(copy), kind, name)) })
}

/// THE COPY OF `part` PICKED WHOLE, as the slot of a tool holds it: no face, no edge of it.
pub(crate) fn copy_whole(own: &OwnSection, part: PartCopyId) -> SlotValue {
    SlotValue::Item(Picked::whole(ItemRef::Laid(copy_item(own, part))))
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

/// THE COPIES OF THE PARTS BROUGHT IN and the table under them, read off the section `own`: the table of the machine
/// worked with ([`kit_now`]), which stands with no part on it too, so a part is brought in onto it, and the clamps of
/// the active setup. Nothing for a section whose bytes do not read.
pub(crate) fn laid(view: &BenchView<'_>, own: &OwnSection) -> BenchLaid {
    let Ok(section) = own.held_in(view.doc) else { return BenchLaid::default() };
    let active = section.active_setup().map(|entry| entry.id);
    let parts = PartsLaid::Ticked(Hidden::of(view.eyes, own, &section));
    let laid = laid_with(view, &Laying { own, section: &section, setup: active, parts });
    BenchLaid { records: records(own, &section), carried: crate::sketch_rows::carried(view, &section), ..laid }
}

/// THE SETUP `setup` OF `section` ALONE, as a picture of it shows it: the copies of its parts, its clamps and the table
/// under them; no record and no sketch.
pub(crate) fn setup_laid(view: &BenchView<'_>, own: &OwnSection, section: &CamSection, setup: SetupId) -> BenchLaid {
    laid_with(view, &Laying { own, section, setup: Some(setup), parts: PartsLaid::OfSetup })
}

/// What is laid: of which section, around which setup, and which parts.
struct Laying<'a> {
    own: &'a OwnSection,
    section: &'a CamSection,
    setup: Option<SetupId>,
    parts: PartsLaid<'a>,
}

/// Which parts are laid.
#[derive(Clone, Copy)]
enum PartsLaid<'a> {
    /// Every one brought in the person's ticks leave in the view ([`Hidden::copy_hidden`]).
    Ticked(Hidden<'a>),
    /// Those of the setup alone, whatever is ticked: a picture of the setup shows what is clamped.
    OfSetup,
}

/// The copies, the clamps and the table `laying` names.
fn laid_with(view: &BenchView<'_>, laying: &Laying<'_>) -> BenchLaid {
    let Laying { own, section, setup, parts } = *laying;
    let from = KitFrom::of_view(view, own);
    let held = setup.and_then(|id| section.setup(id));
    let shown = |part: PartCopyId| match parts {
        PartsLaid::Ticked(hidden) => !hidden.copy_hidden(part),
        PartsLaid::OfSetup => held.is_some_and(|held| held.parts.contains(&part)),
    };
    let in_turn = |part: PartCopyId| match parts {
        PartsLaid::Ticked(hidden) => !hidden.of_another_setup(part),
        PartsLaid::OfSetup => held.is_some_and(|held| held.parts.contains(&part)),
    };
    // the table stands under the stock of the setup shown; with its row unticked, under the parts shown
    let setup = setup.filter(|id| match parts {
        PartsLaid::Ticked(hidden) => !hidden.setup_hidden(*id),
        PartsLaid::OfSetup => true,
    });
    let shape = |entry: PartEntry<'_>| {
        if !shown(entry.id) {
            return None;
        }
        let shape = copy_side(from.sides?, entry)?.clone();
        let look = LaidLook::Part { of: entry.part.source.component };
        Some(LaidShape { item: copy_item(own, entry.id), shape, world: entry.part.placed, look })
    };
    let machine = kit_now(section, from, view.settings).and_then(|kit| kit.machine(from));
    let laid = setup.and_then(|id| section.setup(id)).and_then(|held| section.measured(held).ok());
    let of = crate::setup_bodies::BodiesOf { held: section, sides: from.sides };
    let bodies = setup.map_or_else(Vec::new, |id| crate::setup_bodies::fixtures_at_rest(of, view.facts, id));
    BenchLaid {
        shapes: section.parts().filter_map(shape).collect(),
        bodies,
        stand: Some(stand_of(&Stood {
            under: Under::of(laid, section, PartsSeen { ticked: &shown, in_turn: &in_turn }),
            machine: machine.as_deref(),
        })),
        records: Vec::new(),
        carried: Vec::new(),
    }
}

/// The setups, the rows of the plan, the clamps and the parts of `section` as the items their rows select: the row of a
/// part whose copy is not in the view - unticked, clamped in another setup, its shape not drawn - is selected too, and
/// so deleted.
fn records(own: &OwnSection, section: &CamSection) -> Vec<LaidRef> {
    let setups = section.setups().map(|entry| item_of(Named { id: entry.id, sort: SetupSort::Setup }));
    let rows = section.rows().map(|entry| item_of(Named { id: entry.id, sort: RowSort::of(entry.row) }));
    let fixtures = section.fixtures().map(|entry| item_of(Named { id: entry.id, sort: FixtureSort::Fixture }));
    let parts = section.parts().map(|entry| copy_item(own, entry.id));
    setups.chain(rows).chain(fixtures).chain(parts).collect()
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

/// THE SLOT `slot` OF `state` LEFT WITH WHOLE COPIES OF PARTS ALONE, each once: a face or an edge of a copy selected
/// stands for the copy whole ([`copies_alone`]). What a tool that lays copies takes of the selection.
pub(crate) fn whole_copies(state: &mut ToolState, slot: &SlotKey, read: CopiesRead<'_>) {
    copies_alone(state, slot, read);
    let Some(fill) = state.slots.remove(slot) else { return };
    let mut copies: Vec<SlotValue> = Vec::new();
    for value in fill.values() {
        let whole = match *value {
            SlotValue::Item(picked) if matches!(picked.item, ItemRef::Laid(_)) => {
                SlotValue::Item(Picked::whole(picked.item))
            }
            SlotValue::Item(_)
            | SlotValue::Plane(_)
            | SlotValue::Axis(_)
            | SlotValue::Space(_)
            | SlotValue::Sheet(_) => *value,
        };
        if !copies.contains(&whole) {
            copies.push(whole);
        }
    }
    if !copies.is_empty() {
        state.slots.insert(slot.clone(), SlotFill::of(copies));
    }
}

/// THE ANSWER OF A TOOL THAT WORKS ON COPIES TO A CLICK: what the spec's slots want of `pick`, read as the copy it
/// means ([`hit_meant`]).
pub(crate) fn copy_hit(spec: &ToolSpec, state: &ToolState, pick: &Pick, read: CopiesRead<'_>) -> HitAnswer {
    hit_meant(usual::fill_by_wants(spec, state, pick), read)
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
            Some(copy_whole(own, part))
        }
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            Some(*value)
        }
    }
}

/// `answer` to a click of a tool that works on copies, what it puts in a slot read as the copy it means
/// ([`copy_meant`]); what means no copy - a stock, a clamp, a sketch of no part brought in - refused in words.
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
