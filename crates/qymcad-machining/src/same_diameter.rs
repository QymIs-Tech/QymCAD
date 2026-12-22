//! "SAME DIAMETER": every hole of the diameter of the first one picked put in the slot of a tool of holes - the walls
//! of a copy, or the circles of a sketch (its lone points for a lone point). The one job owned here: the button and
//! what its press puts in the slot, written once for the drilling, the boring and the thread milling.

use qymcad_cam::Diameters;
use qymcad_doc::{ItemRef, Refusal, TopoKind};
use qymcad_math::{Length, tol};
use qymcad_ops::{SketchRead, sketch_spots};
use qymcad_phrase::key;
use qymcad_select::Picked;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    Condition, Draft, PressAnswer, PressFace, PressKey, PressSpec, Product, SectionRequest, Shown, SlotFill, SlotKey,
    SlotValue, ToolRead, ToolSpec, ToolState,
};

use crate::chain::{ChainRead, SectionHeld};
use crate::drills::{HOLES, HolesSaid, across_of, by_copy, copy_read};
use crate::kept::OwnSection;
use crate::laid::{copy_item, part_of_copy};
use crate::named::picks_in;
use crate::section::told;
use crate::taken::record;

/// The code of the button.
const SAME: &str = "same-diameter";

/// The button "Same diameter" of a tool of holes.
pub(crate) struct SameDiameter {
    press: PressKey,
    holes: SlotKey,
}

/// A press of a button of a tool: the button, the tool as it stands and the section it works on.
#[derive(Clone, Copy)]
pub(crate) struct Pressed<'a> {
    pub(crate) press: &'a PressKey,
    pub(crate) state: &'a ToolState,
    pub(crate) own: &'a OwnSection,
}

impl SameDiameter {
    /// The button put on `spec`, standing once a hole is in the slot `holes`.
    ///
    /// # Errors
    ///
    /// The code of the button is no code: a fault of this crate's own data.
    pub(crate) fn put_on(spec: &mut ToolSpec, holes: &SlotKey) -> Result<SameDiameter, KitFault> {
        let press = PressKey::new(SAME)?;
        spec.presses.push(PressSpec {
            key: press.clone(),
            word: builtin(key!("cam-drill-same-diameter")),
            face: PressFace::Words,
            shown: Shown::When(Condition::Filled(holes.clone())),
            hint: Some(builtin(key!("cam-drill-same-diameter-hint"))),
        });
        Ok(SameDiameter { press, holes: holes.clone() })
    }

    /// The answer to a press: the slot holding every hole of the diameter of those picked, read from the request
    /// `drafted` makes of the tool as it stands; passed by while the press is of another button or the tool holds no
    /// request.
    pub(crate) fn answer(
        &self,
        pressed: Pressed<'_>,
        read: &ToolRead<'_>,
        drafted: impl FnOnce() -> Draft,
    ) -> PressAnswer {
        let Pressed { press, state, own } = pressed;
        if *press != self.press {
            return PressAnswer::Pass;
        }
        let section = match own.held_in(read.doc) {
            Ok(held) => held,
            Err(refusal) => return PressAnswer::Refuse(refusal),
        };
        let chain = ChainRead::of_tool(read, SectionHeld { section: &section, own });
        let request = match drafted() {
            Draft::Ready(Product::Section(request)) => request,
            Draft::Refused(refused) => return PressAnswer::Refuse(refused.refusal),
            Draft::Ready(_) | Draft::Waiting(_) | Draft::Settled(_) => return PressAnswer::Pass,
        };
        match same_diameter(&request, chain) {
            Ok(values) => {
                let mut next = state.clone();
                next.slots.insert(self.holes.clone(), SlotFill::of(values));
                PressAnswer::Replace(Box::new(next))
            }
            Err(refusal) => PressAnswer::Refuse(refusal),
        }
    }
}

/// EVERY HOLE OF THE DIAMETER OF THE HOLES `request` NAMES on each copy they lie on ([`by_copy`]), each by the first
/// face of its wall; of a sketch, every circle of the diameter of the first picked, every lone point for a lone one.
///
/// # Errors
///
/// The refusal of [`copy_read`] on any copy, or of the reading of the sketch.
fn same_diameter(request: &SectionRequest, read: ChainRead<'_>) -> Result<Vec<SlotValue>, Refusal> {
    let records: Vec<qymcad_doc::AnyId> = picks_in(request, HOLES).iter().filter_map(record).collect();
    if !records.is_empty() {
        return same_in_sketch(&records, read);
    }
    let mut every = Vec::new();
    for one in by_copy(request, read.own) {
        every.extend(same_on_copy(&one, read)?);
    }
    Ok(every)
}

/// Every hole of the copy of the diameter of the holes `request` names on that one copy.
fn same_on_copy(request: &SectionRequest, read: ChainRead<'_>) -> Result<Vec<SlotValue>, Refusal> {
    let copied = copy_read(request, read)?;
    let across = copied.taken.holes.first().map(|hole| hole.diameter).ok_or_else(|| told(&HolesSaid::NotAHole))?;
    let copy = copy_item(read.own, copied.taken.part);
    let walls = across_of(&copied.found, across).filter_map(|hole| hole.faces.first());
    Ok(walls.map(|face| part_of_copy(copy, TopoKind::Face, *face)).collect())
}

/// Every place of the sketch the records `picks` are of as wide as the first of them; the centre of a circle picked is
/// the circle, as the whole sketch reads it.
fn same_in_sketch(picks: &[qymcad_doc::AnyId], read: ChainRead<'_>) -> Result<Vec<SlotValue>, Refusal> {
    let sketch = SketchRead { doc: read.doc, facts: read.facts, evaluation: read.evaluation };
    let picked = sketch_spots(sketch, picks).map_err(|refused| told(&refused))?;
    let first = *picked.spots.first().ok_or_else(|| told(&HolesSaid::NotAHole))?;
    let whole = [qymcad_doc::AnyId::Sketch(picked.sketch)];
    let every = sketch_spots(sketch, &whole).map_err(|refused| told(&refused))?;
    let stands = every.spots.iter().find(|spot| spot.at.distance(first.at) <= tol::SAME_POINT.mm);
    let wide = stands.unwrap_or(&first).across;
    let alike = |across: Option<Length>| match (wide, across) {
        (Some(wide), Some(across)) => Diameters { one: wide, other: across }.same(),
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    };
    let spots = every.spots.iter().filter(|spot| alike(spot.across));
    Ok(spots.map(|spot| SlotValue::Item(Picked::whole(ItemRef::Record(spot.of)))).collect())
}
