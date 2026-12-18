//! THE PLACE A CONTOUR BEGINS AT, picked at its tool: the switch that asks for one, the slot the click lands in while
//! it is on. The one job owned here: that slot filled, read into the record and put back when a
//! contour is reopened. The place is kept in the frame of the copy it was picked on, so it goes with the part; the
//! contour begins at the place of its course nearest to it.

use qymcad_cam::{CamSection, CurvesTaken, OperationKind, PartPoint};
use qymcad_doc::ItemRef;
use qymcad_math::Point3;
use qymcad_phrase::{Phrase, key};
use qymcad_pick::{PickScope, SketchKind, WantKind, Wants};
use qymcad_select::Picked;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    Condition, HitAnswer, Lit, Need, OptionOf, OptionWords, Pick, PointerPlace, Reset, SectionRequest, Shown, SlotFill,
    SlotKey, SlotPut, SlotSpec, SlotValue, SpacePoint, SwitchKey, Takes, TakesBefore, ToolSpec, ToolState,
};

use crate::chain::ChainRead;
use crate::cuts::switched;
use crate::laid::copy_of;
use crate::named::{operation_named, picks_in};
use crate::tool_parts::{TickWords, switch_on, tick, with_switch};

/// The switch of a contour that begins at the place picked; off, the program chooses it.
pub(crate) const PLACED: &str = "start-placed";
/// Its words.
const PLACED_WORDS: TickWords = TickWords { word: key!("cam-start-placed"), hint: key!("cam-start-placed-hint") };
/// The slot of the place.
const START: &str = "start";

/// THE SWITCH AND THE SLOT OF THE PLACE PUT ON `spec`, whose curves stand in `curves`: once there are some and the
/// switch is on, a click names the place, and the curves take none.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn put_on(spec: &mut ToolSpec, curves: &SlotKey) -> Result<(), KitFault> {
    spec.switches.push(tick(&SwitchKey::new(PLACED)?, &PLACED_WORDS));
    let asked = Condition::All(vec![Condition::Filled(curves.clone()), switch_on(PLACED)?]);
    for slot in spec.slots.iter_mut().filter(|slot| slot.key == *curves) {
        slot.picks = Shown::When(Condition::Not(Box::new(asked.clone())));
    }
    spec.slots.push(SlotSpec {
        key: SlotKey::new(START)?,
        ask: builtin(key!("cam-start-ask")),
        readout: builtin(key!("cam-start-picked")),
        wants: Wants {
            kinds: vec![WantKind::Edge, WantKind::Face, WantKind::Laid, WantKind::Sketch(SketchKind::Curve)],
            scope: PickScope::AnyVisible,
        },
        rows: Vec::new(),
        takes: Takes::One,
        need: Need::Optional,
        before: TakesBefore::Never,
        reset: Reset::Offered,
        shown: Shown::When(asked),
        picks: Shown::Always,
    });
    Ok(())
}

/// What the slot of the place asks for while it is asked and holds none.
pub(crate) fn words(spec: &ToolSpec, state: &ToolState) -> Option<OptionWords> {
    let slot = spec.slots.iter().find(|slot| slot.key.as_str() == START)?;
    (slot.shown.holds(state) && state.values(&slot.key).is_empty()).then(|| OptionWords {
        of: OptionOf::Slot(slot.key.clone()),
        word: Phrase::new(key!("cam-start-ask")),
        hint: None,
    })
}

/// THE PLACE THE CLICK `pick` NAMES while the tool of `spec` in `state` asks for one; `None` while it does not.
pub(crate) fn hit(spec: &ToolSpec, state: &ToolState, pick: &Pick) -> Option<HitAnswer> {
    space_hit(spec, state, PointHit { pick, slot: START })
}

/// A click and the slot of a point it may fill.
#[derive(Clone, Copy)]
pub(crate) struct PointHit<'a> {
    /// The click.
    pub(crate) pick: &'a Pick,
    /// The code of the slot.
    pub(crate) slot: &'a str,
}

/// THE POINT A CLICK NAMES IN THE SLOT `hit.slot` of the tool of `spec` while it takes clicks: where the click landed
/// and what it landed on, a face or an edge of a copy; `None` while the slot takes none.
pub(crate) fn space_hit(spec: &ToolSpec, state: &ToolState, hit: PointHit<'_>) -> Option<HitAnswer> {
    let PointHit { pick, slot } = hit;
    let slot = spec.slots.iter().find(|one| one.key.as_str() == slot)?;
    let PointerPlace::Space(at) = pick.at else { return None };
    slot.takes_clicks(state).then(|| {
        let value = SlotValue::Space(SpacePoint { at, on: pick.on.picked(), frame: None });
        HitAnswer::Fill(SlotPut { slot: slot.key.clone(), value })
    })
}

/// The picks of the place `state` holds, as the request carries them: none with the switch off.
pub(crate) fn picks(state: &ToolState) -> Vec<SlotPut> {
    let on = SwitchKey::new(PLACED).is_ok_and(|key| state.lit(&key) == Lit::On);
    let Some(slot) = SlotKey::new(START).ok().filter(|_| on) else { return Vec::new() };
    state.values(&slot).iter().map(|value| SlotPut { slot: slot.clone(), value: *value }).collect()
}

/// THE PLACE `request` ASKS A CONTOUR OF `curves` TO BEGIN AT, in the frame of the copy it was picked on; picked on
/// anything else - a curve of a sketch - in that of the part the place kept was on, else of the first of the curves.
/// `None` where none is asked.
pub(crate) fn asked(request: &SectionRequest, read: ChainRead<'_>, curves: &[CurvesTaken]) -> Option<PartPoint> {
    if switched(request, PLACED) == Lit::Off {
        return None;
    }
    let SlotValue::Space(point) = picks_in(request, START).into_iter().next()? else { return None };
    let kept = operation_named(request, read.section).and_then(|op| start_of(&op.kind));
    // the place put back when the contour was opened is kept as it is: carried to the world and back it comes a last
    // digit off, and a contour left alone would be another one
    if let Some(kept) = kept.filter(|kept| point.on.is_none() && in_world(*kept, read.section) == Some(point.at)) {
        return Some(kept);
    }
    let on = match point.on {
        Some(Picked { item: ItemRef::Laid(laid), .. }) => copy_of(laid, read.own),
        Some(_) => None,
        None => kept.map(|start| start.part),
    };
    let cut = |part| curves.iter().any(|taken| taken.part == part);
    let part = on.filter(|part| cut(*part)).or_else(|| curves.first().map(|taken| taken.part))?;
    let placed = read.section.part(part)?.placed;
    Some(PartPoint { part, at: placed.inverse().point(point.at) })
}

/// Where `start` stands in the world, its part where its copy stands now; `None` for a part not in the section.
pub(crate) fn in_world(start: PartPoint, section: &CamSection) -> Option<Point3> {
    Some(section.part(start.part)?.placed.point(start.at))
}

/// The place the operation `kind` begins at, where the person picked one.
pub(crate) fn start_of(kind: &OperationKind) -> Option<PartPoint> {
    match kind {
        OperationKind::Contour(record) => record.start,
        OperationKind::Pocket(_)
        | OperationKind::Slot(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_)
        | OperationKind::Chamfer(_) => None,
    }
}

/// `state` of a contour reopened with the place it begins at, `at` in the world.
pub(crate) fn reopened(state: ToolState, at: Option<Point3>) -> ToolState {
    let mut state = with_switch(state, PLACED, if at.is_some() { Lit::On } else { Lit::Off });
    if let (Some(at), Ok(slot)) = (at, SlotKey::new(START)) {
        let value = SlotValue::Space(SpacePoint { at, on: None, frame: None });
        state.slots.insert(slot, SlotFill::of(vec![value]));
    }
    state
}
