//! The corners of a sketch: rounded (corner fillet) and bevelled (corner chamfer), a corner at a time or, with "All
//! corners" ticked, every corner of a shape at once. The one job owned here: these two tools, their specs, hooks and
//! contracts, and the one reading of what was picked as a set of corners.
//!
//! A corner is picked by its point, or by a line clicked near the corner's end, or as the corners several picked
//! curves make: curves are paired in the order picked by the operations' one pairing ([`corner_pairs`]), a joint of
//! 180 deg among them is passed over and said on the plate, and two curves that do not meet are the corner of their
//! crossing in the quarter they were clicked in. A click replaces the set, Shift+click adds a corner or takes it out;
//! one value is given for the whole set and one Apply cuts all of it or none (the operation's own rule). The box of
//! the value shows only while the set holds a corner. A rounding is given by its radius, its chord or the length of
//! its arc; a bevel by one leg for both curves, by two legs, or by a leg and its angle.
//!
//! A corner with more than one side to give follows the pointer until a click on the sheet fixes it: the corner of a
//! crossing goes into the quarter the pointer stands in, and the first leg of a bevel of two legs or of a leg and an
//! angle lies on the curve the pointer is nearer. While it follows, its box waits and the plate asks for the click.
//! The corners as the value would cut them are drawn over the sheet: the corner under the pointer and a corner still
//! following it in the colour of what is not named yet, the corners of the set in the colour of what is fixed.

use std::collections::BTreeSet;

use qymcad_doc::{AnyId, EntityKind, EntityRec, Id, ItemRef, Refusal, SketchPointRec, SketchRec, ValueInput};
use qymcad_math::Point2;
use qymcad_notice::Notice;
use qymcad_ops::{
    CornerCrossing, CornerCut, CornerSet, CornerSize, CornerTool, SketchOp, SketchSize, corner_lines, corner_pairs,
};
use qymcad_phrase::{Arg, Key, Phrase, Tone, key};
use qymcad_pick::{Hit, SketchHit, SketchKind};
use qymcad_raster::OverlayList;
use qymcad_select::Picked;
use qymcad_tool::FrameHooks;
use qymcad_tool::GroupPlace;
use qymcad_tool::{
    AfterApply, Aim, Back, BoxKeyboard, BoxOption, ChoiceKey, Condition, ContractPoint, Draft, Editing, EditingKind,
    Ends, FactKey, FieldAnchor, FieldCase, FieldEntry, FieldKey, FieldOrigin, FixtureCase, Follow, HitAnswer, ModeCase,
    ModeGroup, ModeIs, ModeKey, ModeOutcome, Moved, NameReach, Need, OpField, OptionWords, Outcome, Pick, Product,
    Remember, ReopenTarget, Reopens, SheetPoint, Shown, SketchReopen, Skip, SkipWhy, SlotFill, SlotKey, SlotValue,
    Takes, TakesBefore, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, code, usual,
};

use super::corner_zone::{ON_A_POINT, Zoned, arm_count, arms_about, curve_under, makes_a_corner, zoned};
use super::kit::{
    Built, EditHooks, FieldPlace, Mark, SlotShape, adds, base_contract, base_spec, built, curve_at, ends_of, field,
    kept, kept_at, mark_of, marked, named, nearest_end, place_of, point_at, point_rec_of, sketch_draft, slot, unmarked,
    value,
};
use crate::common::hint_first;
use crate::common::{Counted, EmptySheet, choice, curve_of, curves, fixture, pointer_on_sheet, sheet_wants};
use crate::ghost::{self, Ghost};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

use crate::common;

mod chamfer;
mod click;
mod pair;
mod rounding;
mod whole;

use click::{CLICKED, LINE_PUT_AWAY, POINT_NAMED, POINT_TAKEN, corner_hit};
use pair::{Pair, pair_near, shared_end, straight_joint, straight_joint_in_the_way};
use qymcad_tool::kit::builtin;
use rounding::CornerAt;

/// The corners picked.
const CORNERS: SlotKey = SlotKey::of(code!("corners"));
/// The side of a corner that follows the pointer: the empty sheet wanted until a click fixes it.
const SIDE: SlotKey = SlotKey::of(code!("side"));
/// The radius of a rounding; each field's code is the input the operation refuses that size at.
const RADIUS: FieldKey = FieldKey::of(code!("radius"));
/// The chord of a rounding.
const CHORD: FieldKey = FieldKey::of(code!("chord"));
/// The length of the arc of a rounding.
const ARC: FieldKey = FieldKey::of(code!("length"));
/// How a rounding is given.
const FILLET_BY: ModeKey = ModeKey::of(code!("fillet-by"));
/// By its radius.
const BY_RADIUS: ChoiceKey = ChoiceKey::of(code!("radius"));
/// By its chord.
const BY_CHORD: ChoiceKey = ChoiceKey::of(code!("chord"));
/// By the length of its arc.
const BY_ARC: ChoiceKey = ChoiceKey::of(code!("arc-length"));
/// Both legs of a symmetric bevel.
const SIZE: FieldKey = FieldKey::of(code!("size"));
/// The leg of a bevel along the first curve.
const FIRST: FieldKey = FieldKey::of(code!("first"));
/// The leg of a bevel along the second curve.
const SECOND: FieldKey = FieldKey::of(code!("second"));
/// The leg of a bevel given by a leg and an angle.
const LEG: FieldKey = FieldKey::of(code!("leg"));
/// The angle of a bevel from its first curve.
const ANGLE: FieldKey = FieldKey::of(code!("angle"));
/// How the legs of a bevel are given.
const CHAMFER_BY: ModeKey = ModeKey::of(code!("chamfer-by"));
/// Both legs alike.
const SYMMETRIC: ChoiceKey = ChoiceKey::of(code!("symmetric"));
/// Two legs.
const TWO_DISTANCES: ChoiceKey = ChoiceKey::of(code!("two-distances"));
/// A leg and an angle.
const LEG_ANGLE: ChoiceKey = ChoiceKey::of(code!("leg-angle"));

/// Where the keyboard goes when the box of a corner comes up, of every corner tool: into its first field, each time it
/// comes up and when a way chosen makes it anew.
pub(super) const CORNER_KEYBOARD: BoxKeyboard = BoxKeyboard::FirstField;

/// The size of a corner a first take offers: 3 mm, then what was given last.
const FIRST_SIZE: f64 = 3.0;
/// The angle of a bevel a first take offers: 45 deg, the bevel of equal legs on a square corner.
const FIRST_ANGLE: f64 = 45.0;

/// The fixture of a corner: one chain of the line tool from (30, 0) to the origin and up to (0, 30).
const CORNER_FIXTURE: &str = "corner-in-sketch";

/// The fixture of a corner at a crossing: a line from (-20, 0) to (20, 0) and an upright line from (0, -20) to
/// (0, 20), crossing at the origin, both picked.
const CROSSING_FIXTURE: &str = "lines-crossing-picked";

/// The fact of a set whose corner follows the pointer: no click has fixed its side yet, so its box waits.
const FOLLOWING: FactKey = Mark::Following.fact();

/// Whether a set of corners has a side to give: the bevel of two legs or of a leg and an angle has a first leg to lay
/// on one curve or the other; a rounding and a bevel of one leg do not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sides {
    /// The cut is the same whichever curve is first.
    Same,
    /// The first leg lies on the curve the pointer is nearer.
    FirstLeg,
}

/// The number of a corner field, judged as the operation judges that size of a sketch request.
fn size(of: SketchSize) -> OpField {
    OpField::SketchSize(of)
}

/// A spec of a corner tool: the corners picked or selected, the size fields at them shown once a corner is held,
/// applied by Enter, the tool staying in hand with the sizes and the mode kept.
fn corner_spec(tool: SketchTool) -> Result<ToolSpec, KitFault> {
    let mut spec = base_spec(tool)?;
    // the corners of the set and the one under the pointer are drawn over the sketch with the cut each value makes, as
    // the released corner tools drew them; nothing is tried in the document before Enter
    spec.preview = qymcad_tool::PreviewKind::InputsOnly;
    spec.flow = qymcad_tool::Flow::Command;
    spec.ends = Ends::ByBox;
    spec.after_apply = AfterApply::Fresh;
    spec.remembers = Remember::ModesAndFields;
    spec.box_place = qymcad_tool::BoxPlace::BySlot(CORNERS);
    // the empty sheet is taken too: a click beside a corner, within its zone, names it ([`zoned`]); one far from any
    // corner is refused by the tool
    let wants = sheet_wants(&[SketchKind::Point, SketchKind::Curve, SketchKind::Crossing], EmptySheet::Taken);
    // While a corner follows the pointer the empty sheet is wanted: the hover moves the corner from quarter to
    // quarter, and the click on the sheet fixes it there. Never filled: the click marks the corner fixed.
    let side_shape = SlotShape { takes: Takes::One, need: Need::Optional, before: TakesBefore::Never };
    let mut side = slot(SIDE, key!("sk-corner-click-to-fix"), sheet_wants(&[], EmptySheet::Taken), side_shape);
    side.shown = Shown::When(Condition::Fact(FOLLOWING));
    spec.slots = vec![slot(CORNERS, key!("sk-click-corner"), wants, SlotShape::MANY_SELECTED), side];
    spec.switches = vec![whole::all_corners_switch()];
    // how many corners one Enter cuts stands at the foot of the box where the size is typed, as the released corner
    // box said it there; the plate says it too, where the released status line said it at each click
    spec.layout.foot = vec![BoxOption::Readout(CORNERS)];
    Ok(spec)
}

/// Shown while the set holds a corner whose side a click fixed, or that has no side to give.
fn fixed_corners() -> Condition {
    Condition::All(vec![Condition::Filled(CORNERS), Condition::Not(Box::new(Condition::Fact(FOLLOWING)))])
}

/// Where a size of a corner stands: at the corners, while the set holds one fixed and the mode shows it.
fn at_corners(mode: ModeIs) -> FieldPlace {
    let shown = Condition::All(vec![fixed_corners(), Condition::Mode(mode)]);
    FieldPlace { anchor: FieldAnchor::AtSlot(CORNERS), shown: Shown::When(shown) }
}

/// Whether the set the picks name has a side to give: the corner of a crossing has four quarters, and a single corner
/// of a bevel of unequal legs has two curves its first leg may lie on.
fn has_sides(values: &[SlotValue], sketch: &SketchRec, sides: Sides) -> bool {
    match corner_set(values, sketch, None) {
        Some(CornerSet::Pair { first, second, near: _ }) => {
            shared_end(sketch, Pair { first, second }).is_none() || sides == Sides::FirstLeg
        }
        Some(CornerSet::Vertex(point)) => sides == Sides::FirstLeg || arm_count(sketch, point) > 2,
        Some(CornerSet::Set { .. } | CornerSet::Curves(_) | CornerSet::All) | None => false,
    }
}

/// The set the picks name, steered by the place a corner follows or was fixed at: the corner of a crossing in the
/// quarter of that place, and for a bevel of unequal legs, a single corner with the curve nearer that place first.
fn steered(values: &[SlotValue], sketch: &SketchRec, steer: Option<Point2>, sides: Sides) -> Option<CornerSet> {
    let set = match (corner_set(values, sketch, steer)?, steer) {
        // where more than two curves end at the point, the two the place stands between are its corner
        (CornerSet::Vertex(point), Some(place)) if arm_count(sketch, point) > 2 => arms_about(sketch, point, place)
            .map_or(CornerSet::Vertex(point), |arms| CornerSet::Pair {
                first: arms.first,
                second: arms.second,
                near: place,
            }),
        (set, _) => set,
    };
    let (Some(place), Sides::FirstLeg) = (steer, sides) else { return Some(set) };
    let (point, pair) = match set {
        CornerSet::Vertex(point) => (Some(point), two_arms_at(sketch, point)),
        CornerSet::Pair { first, second, near: _ } => (None, Some(Pair { first, second })),
        CornerSet::Set { .. } | CornerSet::Curves(_) | CornerSet::All => return Some(set),
    };
    let Some(pair) = pair else { return Some(set) };
    let gap = |curve: Id<EntityRec>| {
        sketch
            .entities
            .get(curve)
            .and_then(|e| sketch.curve(e))
            .map_or(f64::INFINITY, |c| c.nearest(place).point.distance(place))
    };
    let (first, second) =
        if gap(pair.second) < gap(pair.first) { (pair.second, pair.first) } else { (pair.first, pair.second) };
    let near = point.and_then(|p| sketch.points.get(p)).map_or(place, |p| p.at);
    Some(CornerSet::Pair { first, second, near })
}

/// The state a corner tool is taken with: the selection in its slot and, for a set with a side to give, its corner
/// following the pointer from where the set names it, so the box waits for the click that fixes it.
fn corner_start(spec: &ToolSpec, start: &ToolStart, read: &ToolRead<'_>, sides: Sides) -> ToolState {
    let state = usual::start_from_selection(spec, start);
    let Some(sketch) = read.sketch.and_then(|id| read.doc.sketch(id)) else { return state };
    let mut state = whole::whole_shapes(state, sketch);
    // a point selected where the lines selected make a corner is that corner, not the corner put away: the released
    // tool took the lines of the selection alone (`start_corner_tool`)
    if let Some(fill) = state.slots.get_mut(&CORNERS) {
        points_follow_lines(&[], fill.values_mut(), sketch);
    }
    let values = state.values(&CORNERS);
    let near = match corner_set(values, sketch, None) {
        Some(CornerSet::Pair { near, .. }) => Some(near),
        Some(CornerSet::Vertex(point)) => sketch.point_at(point),
        Some(CornerSet::Set { .. } | CornerSet::Curves(_) | CornerSet::All) | None => None,
    };
    match near.filter(|_| has_sides(values, sketch, sides)) {
        Some(place) => marked(&state, Mark::Following, place),
        None => state,
    }
}

/// The two curves that end at a point, when exactly two do: the arms of the corner there.
fn two_arms_at(sketch: &SketchRec, point: Id<SketchPointRec>) -> Option<Pair> {
    match qymcad_ops::curves_ending_at(sketch, point)[..] {
        [first, second] => Some(Pair { first, second }),
        _ => None,
    }
}

/// The place a corner of the set is steered by: where it follows the pointer, or where a click fixed it.
fn steer_of(state: &ToolState) -> Option<Point2> {
    kept_at(state, Mark::Following).or_else(|| kept_at(state, Mark::Fixed))
}

/// The cut a tool would lay on `corners` with the value it holds.
fn cut_on(sketch: &SketchRec, corners: CornerSet, tool: CornerTool) -> CornerCut {
    CornerCut { sketch: sketch.id, corners, tool }
}

/// What follows the pointer of a corner tool: a corner that follows it goes with it, its preview with it, drawn in the
/// colour of what is not named yet; and the corner under the pointer that the set does not hold, drawn the same.
fn corner_pointer(state: &ToolState, at: &Pick, sketch: &SketchRec, read: &ToolRead<'_>, cut: CutOf<'_>) -> Follow {
    let Ok(tool) = (cut.tool)(state) else { return Follow::Nothing };
    let following = mark_of(state) == Some(Mark::Following);
    let next = match pointer_on_sheet(at.at).filter(|_| following) {
        Some(place) => marked(state, Mark::Following, place),
        None => state.clone(),
    };
    let mut lines = Vec::new();
    if following && let Some(corners) = steered(next.values(&CORNERS), sketch, steer_of(&next), cut.sides) {
        lines.extend(corner_lines(read.doc, sketch, &cut_on(sketch, corners, tool.clone())));
    }
    // the corner within the zone under the pointer that the set does not hold: at a point, the one the pointer stands
    // in; at a crossing, the one of its quarter
    let under = whole::shape_under(&next, at, sketch).or_else(|| match (zoned(at, sketch), pointer_on_sheet(at.at)) {
        (Some(Zoned::Point(point)), Some(place))
            if !next.values(&CORNERS).iter().any(|value| point_rec_of(value) == Some(point))
                && !made_by_lines(next.values(&CORNERS), sketch).contains(&point) =>
        {
            let value = SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::SketchPoint(point))));
            steered(&[value], sketch, Some(place), cut.sides)
        }
        (Some(Zoned::Crossing { curve, with, at: _ }), Some(place)) if !following => {
            Some(CornerSet::Pair { first: curve, second: with, near: place })
        }
        (Some(Zoned::Point(_) | Zoned::Crossing { .. }) | None, _) => None,
    });
    if let Some(corners) = under {
        lines.extend(corner_lines(read.doc, sketch, &cut_on(sketch, corners, tool)));
    }
    let ghost = ghost::corners(sketch.id, &lines, Ghost::UnderPointer);
    if following { Follow::Moves(Box::new(Moved { state: next, ghost })) } else { Follow::Ghost(ghost) }
}

/// The corners of the set as the value would cut them, drawn in the colour of what is fixed; nothing while a corner
/// follows the pointer, which draws it.
fn corner_inputs(state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>, cut: CutOf<'_>) -> OverlayList {
    if mark_of(state) == Some(Mark::Following) {
        return OverlayList::new();
    }
    let (Ok(tool), Some(corners)) =
        ((cut.tool)(state), steered(state.values(&CORNERS), sketch, steer_of(state), cut.sides))
    else {
        return OverlayList::new();
    };
    ghost::corners(sketch.id, &corner_lines(read.doc, sketch, &cut_on(sketch, corners, tool)), Ghost::Fixed)
}

/// What a corner tool cuts with: the cut its mode and fields give, and whether its set has a side to give.
#[derive(Clone, Copy)]
struct CutOf<'t> {
    /// The cut of the state.
    tool: &'t dyn Fn(&ToolState) -> Result<CornerTool, Wanted>,
    /// Whether a single corner has a side to give.
    sides: Sides,
}

/// The corners the picks name.
///
/// - Curves alone: one curve clicked is the corner at its end nearest the click; two curves that share no end are the
///   corner of their crossing nearest where they were clicked; otherwise the curves are paired in the order picked
///   ([`CornerSet::Curves`], by [`corner_pairs`]).
/// - Points among them: each point is its corner, and the corners the curves picked with them pair into are added.
fn corner_set(values: &[SlotValue], sketch: &SketchRec, steer: Option<Point2>) -> Option<CornerSet> {
    let Crossings { crossings, rest } = crossings_of(values);
    if crossings.is_empty() {
        return single_set(values, sketch, steer);
    }
    // the corner of the crossing still following the pointer stands in the quarter the pointer is in; one fixed by a
    // click keeps its quarter in its two sides ([`click`])
    let mut crossings = crossings;
    let last = crossings.len() - 1;
    let ends_with_crossing = crossing_starts(values).last().is_some_and(|start| start + 2 == values.len());
    if let Some(steer) = steer.filter(|_| ends_with_crossing) {
        crossings[last].near = steer;
    }
    let mut points = Vec::new();
    match single_set(&rest, sketch, None) {
        None => {}
        Some(CornerSet::Vertex(point)) => points.push(point),
        Some(CornerSet::Set { points: more, crossings: others }) => {
            points.extend(more);
            crossings.extend(others);
        }
        Some(CornerSet::Curves(picked)) => {
            points.extend(corner_pairs(sketch, &picked).corners.iter().map(|corner| corner.point));
        }
        Some(CornerSet::Pair { first, second, near }) => crossings.push(CornerCrossing { first, second, near }),
        Some(CornerSet::All) => return Some(CornerSet::All),
    }
    if points.is_empty()
        && let [one] = crossings[..]
    {
        return Some(CornerSet::Pair { first: one.first, second: one.second, near: one.near });
    }
    Some(CornerSet::Set { points, crossings })
}

/// The crossings a set holds and the rest of its values.
struct Crossings {
    /// The corners of crossings, each held as two sides at one place.
    crossings: Vec<CornerCrossing>,
    /// The other values of the set.
    rest: Vec<SlotValue>,
}

/// The crossings among `values`: two sides of curves standing at one place, as a click at a crossing lays them
/// ([`click`]), each the corner of that crossing near that place; the rest as they stand.
fn crossings_of(values: &[SlotValue]) -> Crossings {
    let starts = crossing_starts(values);
    let mut crossings = Vec::new();
    let mut rest = Vec::new();
    let mut k = 0;
    while k < values.len() {
        if starts.contains(&k)
            && let Some(one) = side_of(&values[k])
            && let Some(other) = side_of(&values[k + 1])
        {
            crossings.push(CornerCrossing { first: one.curve, second: other.curve, near: one.at });
            k += 2;
        } else {
            rest.push(values[k]);
            k += 1;
        }
    }
    Crossings { crossings, rest }
}

/// Where in `values` a crossing starts: each index whose value and the next are two sides of two curves standing at
/// one place, the pairs taken in order and never sharing a value.
pub(super) fn crossing_starts(values: &[SlotValue]) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut k = 0;
    while k + 1 < values.len() {
        let crossing = side_of(&values[k]).is_some_and(|one| {
            side_of(&values[k + 1]).is_some_and(|other| {
                one.curve != other.curve && one.at.distance(other.at) <= qymcad_math::tol::SAME_POINT.mm
            })
        });
        if crossing {
            starts.push(k);
            k += 2;
        } else {
            k += 1;
        }
    }
    starts
}

/// A side of a crossing as a click at it lays it: the curve and the place.
struct Side {
    /// The curve.
    curve: Id<EntityRec>,
    /// The place.
    at: Point2,
}

/// The side a value holds, when it is a curve clicked at a place of the sheet.
fn side_of(value: &SlotValue) -> Option<Side> {
    match value {
        SlotValue::Sheet(SheetPoint { at, on: Some(SketchHit::Curve { curve, .. }), .. }) => {
            Some(Side { curve: *curve, at: *at })
        }
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            None
        }
    }
}

/// The set the values name, with no crossing among them held as two sides of one place.
fn single_set(values: &[SlotValue], sketch: &SketchRec, steer: Option<Point2>) -> Option<CornerSet> {
    let picked = curves(values);
    let mut points: Vec<Id<SketchPointRec>> = values.iter().filter_map(point_rec_of).collect();
    if points.is_empty() {
        return match picked[..] {
            [] => None,
            [one] => clicked_end(values, sketch, one).map(CornerSet::Vertex),
            [first, second] if shared_end(sketch, Pair { first, second }).is_none() => {
                let near = steer.or_else(|| pair_near(values, sketch, Pair { first, second }))?;
                Some(CornerSet::Pair { first, second, near })
            }
            _ => Some(CornerSet::Curves(picked)),
        };
    }
    match picked[..] {
        [] => {}
        [one] => points.extend(clicked_end(values, sketch, one)),
        _ => {
            // a point picked where the lines make a corner puts that corner away ([`click`]): it is not cut
            let made = made_by_lines(values, sketch);
            let put_away: BTreeSet<Id<SketchPointRec>> = points.iter().copied().filter(|p| made.contains(p)).collect();
            points.retain(|point| !put_away.contains(point));
            points.extend(made.iter().copied().filter(|point| !put_away.contains(point)));
        }
    }
    let mut seen = BTreeSet::new();
    points.retain(|point| seen.insert(*point));
    match points[..] {
        [] => None,
        [one] => Some(CornerSet::Vertex(one)),
        _ => Some(CornerSet::Set { points, crossings: Vec::new() }),
    }
}

/// THE POINTS WHERE THE LINES PICKED MAKE CORNERS ([`corner_pairs`]), two curves or more beside the crossings of the
/// set; one curve alone makes none. A point of the set standing at one of them puts that corner away, as the released
/// set kept the corners of its lines put away by a click at their point (`CornerSet::hidden`).
fn made_by_lines(values: &[SlotValue], sketch: &SketchRec) -> BTreeSet<Id<SketchPointRec>> {
    let picked = curves(&crossings_of(values).rest);
    if picked.len() < 2 {
        return BTreeSet::new();
    }
    corner_pairs(sketch, &picked).corners.iter().map(|corner| corner.point).collect()
}

/// THE POINTS OF THE SET KEPT TRUE TO ITS LINES, changed from `before` to `after`, as the released set followed its
/// lines (`CornerSet::follow_from`): a corner put away goes with a line of it let go, a corner named at a point gives
/// way to the lines that come to make a corner there, and dies with a line let go that ends at its point.
fn points_follow_lines(before: &[SlotValue], after: &mut Vec<SlotValue>, sketch: &SketchRec) {
    let made_before = made_by_lines(before, sketch);
    let made_after = made_by_lines(after, sketch);
    let kept = curves(&crossings_of(after).rest);
    let lost: Vec<Id<EntityRec>> =
        curves(&crossings_of(before).rest).into_iter().filter(|curve| !kept.contains(curve)).collect();
    let ends_at =
        |curve: &Id<EntityRec>, point: Id<SketchPointRec>| ends_of(sketch, *curve).is_some_and(|ends| ends.has(point));
    after.retain(|value| {
        point_rec_of(value).is_none_or(|point| {
            made_before.contains(&point) == made_after.contains(&point)
                && (made_after.contains(&point) || !lost.iter().any(|curve| ends_at(curve, point)))
        })
    });
}

/// The end of a curve nearest where it was clicked; a curve selected before the tool, with no click, names none.
fn clicked_end(values: &[SlotValue], sketch: &SketchRec, curve: Id<EntityRec>) -> Option<Id<SketchPointRec>> {
    values.iter().find_map(|value| match value {
        SlotValue::Sheet(clicked) if curve_of(value) == Some(curve) => nearest_end(sketch, curve, clicked.at),
        SlotValue::Sheet(_) | SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => {
            None
        }
    })
}

/// How many corners one Apply of a set cuts.
fn corner_count(corners: &CornerSet, sketch: &SketchRec) -> usize {
    match corners {
        CornerSet::Vertex(_) | CornerSet::Pair { .. } => 1,
        CornerSet::Set { points, crossings } => points.len() + crossings.len(),
        CornerSet::Curves(picked) => corner_pairs(sketch, picked).corners.len(),
        CornerSet::All => 0,
    }
}

/// HOW MANY CORNERS ONE ENTER CUTS, as the plate and the box say it; `None` while the lines picked make no corner yet:
/// one line alone, or lines that meet nowhere, where the plate asks to click. The released set held no corner until a
/// second line met the first (`corner_set_says`; stand `the_words_of_the_fillet_of_corners`), though one line clicked
/// cuts the corner at its nearer end.
fn corner_cut_count(corners: &CornerSet, values: &[SlotValue], sketch: &SketchRec) -> Option<usize> {
    let n = corner_count(corners, sketch);
    let alone = curves(values).len() == 1 && values.iter().all(|value| point_rec_of(value).is_none());
    match corners {
        CornerSet::Vertex(_) if alone => None,
        CornerSet::Curves(_) if n == 0 => None,
        CornerSet::Vertex(_)
        | CornerSet::Pair { .. }
        | CornerSet::Set { .. }
        | CornerSet::Curves(_)
        | CornerSet::All => Some(n),
    }
}

/// THE COUNT OF THE SET at the foot of the box of a corner tool, in the words `count` of this tool; none while the set
/// cuts no corner ([`corner_cut_count`]).
fn corner_readout(state: &ToolState, sketch: &SketchRec, count: Key) -> Vec<OptionWords> {
    let values = state.values(&CORNERS);
    let naming = usual::SlotNaming { slot: CORNERS, words: count, arg: "n" };
    let Some(corners) = corner_set(values, sketch, steer_of(state)) else {
        // every corner of the lines put away: the set cuts none, and the bar says so rather than the values held
        let made = made_by_lines(values, sketch);
        let put_away = values.iter().any(|value| point_rec_of(value).is_some_and(|point| made.contains(&point)));
        return if put_away {
            usual::slot_readout(state, &naming, Some(Arg::count(0))).into_iter().collect()
        } else {
            Vec::new()
        };
    };
    let Some(n) = corner_cut_count(&corners, values, sketch).filter(|n| *n > 0) else { return Vec::new() };
    usual::slot_readout(state, &naming, Some(Arg::count(n))).into_iter().collect()
}

/// The words on the plate of a corner tool: what the last click at a point did to the corner there ([`POINT_NAMED`]),
/// how many corners the set holds (`count` says it for this tool), or what to click while the lines picked make none
/// ([`corner_cut_count`]), and, as a warning, the joints of 180 deg the curves picked pass over
/// ([`qymcad_ops::CornerPairs::passed_over`]).
fn corner_says(state: &ToolState, sketch: &SketchRec, count: Key) -> Vec<Notice> {
    let mut says = Vec::new();
    if state.facts.contains(&POINT_NAMED) {
        says.push(Notice { tone: Tone::Info, phrase: Phrase::new(key!("sk-corner-point-added")) });
    }
    if state.facts.contains(&POINT_TAKEN) {
        says.push(Notice { tone: Tone::Info, phrase: Phrase::new(key!("sk-corner-point-off")) });
    }
    if state.facts.contains(&LINE_PUT_AWAY) {
        says.push(Notice { tone: Tone::Info, phrase: Phrase::new(key!("sk-corner-set-off")) });
    }
    let values = state.values(&CORNERS);
    let Some(corners) = corner_set(values, sketch, steer_of(state)) else { return says };
    let set = match corner_cut_count(&corners, values, sketch) {
        Some(n) => Phrase::new(count).with("n", Arg::count(n)),
        None => Phrase::new(key!("sk-click-corner")),
    };
    says.push(Notice { tone: Tone::Info, phrase: set });
    if mark_of(state) == Some(Mark::Following) {
        says.push(Notice { tone: Tone::Info, phrase: Phrase::new(key!("sk-corner-click-to-fix")) });
    }
    let picked = curves(values);
    if picked.len() > 1 {
        says.extend(corner_pairs(sketch, &picked).passed_over().map(|phrase| Notice { tone: Tone::Warning, phrase }));
    }
    says
}

/// The corner fillet.
struct Fillet {
    spec: ToolSpec,
}

impl Fillet {
    /// The rounding the mode and its field give.
    fn rounding(state: &ToolState) -> Result<CornerTool, Wanted> {
        let by = state.choice(&FILLET_BY);
        if by == Some(&BY_CHORD) {
            return value(state, &CHORD).map(|chord| CornerTool::FilletChord { chord });
        }
        if by == Some(&BY_ARC) {
            return value(state, &ARC).map(|length| CornerTool::FilletArc { length });
        }
        value(state, &RADIUS).map(|radius| CornerTool::Fillet { radius })
    }
}

/// THE STEP BACK OF A CORNER TOOL: the whole set and the mark of a corner following the pointer let go, the tool kept
/// for the next corner, as the released corner box did ("the set goes and the corner tool stays for the next corner;
/// the next Esc puts it down"). A corner reopened is put down: its set is the one record edited. Nothing is cut before
/// Enter, so nothing is taken back in the sketch.
fn corner_back(spec: &ToolSpec, state: &ToolState) -> Back {
    if state.editing.kind() == EditingKind::Existing {
        return Back::Nothing;
    }
    match usual::release_every_pick(spec, state) {
        Back::Replace(next) => Back::Replace(Box::new(unmarked(&next))),
        back @ (Back::Released(_) | Back::Finish(_) | Back::Nothing) => back,
    }
}

impl EditHooks for Fillet {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn keyboard_at_box(&self) -> BoxKeyboard {
        CORNER_KEYBOARD
    }

    fn box_anew_on(&self) -> Vec<ModeKey> {
        vec![FILLET_BY]
    }

    fn back(&self, state: &ToolState) -> Back {
        corner_back(&self.spec, state)
    }

    /// Esc and Close take the set of lines with the tool, said once.
    fn cancelled(&self) -> Option<Notice> {
        Some(common::told(Phrase::new(key!("in-selection-cleared"))))
    }
    fn done(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> Option<Notice> {
        super::kit::corners_done(&self.request(state, sketch, read))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        corner_hit(&self.spec, state, pick, sketch, Sides::Same)
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        if let Editing::SketchItem(AnyId::Entity(corner)) = state.editing {
            return rounding::resized(state, CornerAt { sketch: sketch.id, corner });
        }
        let Some(corners) = steered(state.values(&CORNERS), sketch, steer_of(state), Sides::Same) else {
            return Draft::Waiting(Wanted::Slot(CORNERS));
        };
        match Fillet::rounding(state) {
            Ok(tool) => sketch_draft(SketchOp::Corner(cut_on(sketch, corners, tool))),
            Err(wanted) => Draft::Waiting(wanted),
        }
    }

    /// The arc of a rounded corner reopened by a double click on it ([`rounding::reopened`]).
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        rounding::reopened(&self.spec, target, read)
    }

    fn says(&self, state: &ToolState, sketch: &SketchRec) -> Vec<Notice> {
        hint_first(state, key!("opt-fillet-hint"), corner_says(state, sketch, key!("sk-corner-set-n")))
    }

    fn readouts(&self, state: &ToolState, sketch: &SketchRec) -> Vec<OptionWords> {
        corner_readout(state, sketch, key!("sk-corner-set-n"))
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(corner_start(&self.spec, start, read, Sides::Same))
    }

    fn pointer(&self, state: &ToolState, at: &Pick, sketch: &SketchRec, read: &ToolRead<'_>) -> Follow {
        corner_pointer(state, at, sketch, read, CutOf { tool: &Fillet::rounding, sides: Sides::Same })
    }

    fn inputs(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> OverlayList {
        corner_inputs(state, sketch, read, CutOf { tool: &Fillet::rounding, sides: Sides::Same })
    }
}

/// The corner fillet: one radius, chord or arc length for the set of corners picked.
fn fillet() -> Result<Built, KitFault> {
    let mut spec = corner_spec(SketchTool::Corner)?;
    spec.modes = vec![ModeGroup {
        place: GroupPlace::Row,
        key: FILLET_BY,
        caption: None,
        choices: vec![
            choice(&BY_RADIUS, builtin(key!("opt-radius"))),
            choice(&BY_CHORD, builtin(key!("opt-fillet-chord"))),
            choice(&BY_ARC, builtin(key!("opt-fillet-arc-length"))),
        ],
        default: BY_RADIUS,
        shown: Shown::Always,
    }];
    let by = |choice: ChoiceKey| ModeIs { group: FILLET_BY, choice };
    spec.fields = vec![
        named(
            field(
                RADIUS,
                key!("opt-radius"),
                size(SketchSize::FilletRadius),
                kept(FIRST_SIZE),
                at_corners(by(BY_RADIUS)),
            ),
            NameReach::EveryLaid,
        ),
        named(
            field(
                CHORD,
                key!("opt-fillet-chord"),
                size(SketchSize::FilletChord),
                kept(FIRST_SIZE),
                at_corners(by(BY_CHORD)),
            ),
            NameReach::EveryLaid,
        ),
        named(
            field(
                ARC,
                key!("opt-fillet-arc-length"),
                size(SketchSize::FilletArc),
                kept(FIRST_SIZE),
                at_corners(by(BY_ARC)),
            ),
            NameReach::EveryLaid,
        ),
    ];
    // the corner at the origin rounded 3 (a radius of 3, or a radius of 2.12 by a chord of 3, or of 1.91 by an arc of
    // 3): the two far ends, the corner kept as the point the sides are held by, the two ends of the arc and its
    // centre - six points, the two lines and the arc
    let rounded = Counted { points: 6, lines: 2, arcs: 1, circles: 0, ..Counted::default() }.outcome();
    spec.reopens = vec![Reopens::SketchItem(SketchReopen::Rounding)];
    let mut contract = corner_contract(&spec, key!("tool-fillet"), &rounded)?;
    contract.typical = vec![
        FieldCase { field: RADIUS, typical: FIRST_SIZE, outcome: rounded.clone() },
        FieldCase { field: CHORD, typical: FIRST_SIZE, outcome: rounded.clone() },
        FieldCase { field: ARC, typical: FIRST_SIZE, outcome: rounded.clone() },
    ];
    contract.modes = [BY_CHORD, BY_ARC]
        .into_iter()
        .map(|choice| ModeCase { mode: by(choice), outcome: ModeOutcome::Builds(rounded.clone()) })
        .collect();
    // the two crossing lines picked: the corner follows the pointer, and the click at (5, 5) fixes it in the quarter
    // between (20, 0) and (0, 20); the pieces beyond the crossing go - the two far ends, the crossing kept as the sharp
    // corner, the two ends of the arc and its centre, as on the corner of a chain
    contract.fixtures = vec![FixtureCase {
        fixture: fixture(CROSSING_FIXTURE)?,
        picks: vec![Aim::Sheet(Point2 { x: 5.0, y: 5.0 })],
        outcome: ModeOutcome::Builds(rounded.clone()),
        mode: None,
        setup: qymcad_tool::FixtureSetup::default(),
    }];
    Ok(built(Fillet { spec }, contract))
}

/// The contract both corner tools start from: the corner of the fixture named by a click on its side, no click refused,
/// the size fields hidden until a corner is held (their values checked in the mode cases that show them).
fn corner_contract(spec: &ToolSpec, undo: Key, outcome: &Outcome) -> Result<qymcad_tool::ToolContract, KitFault> {
    let mut contract = base_contract(spec, fixture(CORNER_FIXTURE)?, undo);
    // the corner named by its side along X clicked 10 from it: the badge of the tie of the corner to the origin stands
    // over its point, and a click there with nothing in hand picks the badge
    contract.picks = vec![Aim::Sheet(Point2 { x: 10.0, y: 0.0 })];
    contract.result = outcome.clone();
    // "All corners" ticked: the side clicked brings every corner of its chain, here the one corner of the fixture - the
    // case keeps the tick from breaking a single corner; the shapes of several corners are the harness's
    // (`sketch::corners`)
    contract.switches = vec![qymcad_tool::SwitchCase {
        mode: None,
        switch: qymcad_tool::SwitchIs { key: whole::ALL_CORNERS, is: qymcad_tool::Lit::On },
        outcome: ModeOutcome::Builds(outcome.clone()),
    }];
    // a click on nothing is passed over in silence and a click on a curve or a point names a corner, as the released
    // corner tools took them: no click of the fixture is refused (a third line at a straight joint is, and needs three
    // lines - harness `sketch::corners`)
    contract.skips = vec![
        Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault },
        Skip { point: ContractPoint::WrongPicks, why: SkipWhy::TakesEveryClick },
    ];
    Ok(contract)
}

/// The two tools of the module.
pub(super) fn tools() -> Vec<Result<Built, KitFault>> {
    vec![fillet(), chamfer::chamfer()]
}
