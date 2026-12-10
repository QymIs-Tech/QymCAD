//! THE CLICK OF A CORNER TOOL: what a click on a curve, a point or a crossing does to the set of corners, and the
//! facts it leaves for the plate and the next click.

use qymcad_math::tol;

use super::{
    AnyId, CORNERS, CornerSet, EntityRec, FactKey, Hit, HitAnswer, Id, ItemRef, Mark, ON_A_POINT, Pick, Picked, Point2,
    SheetPoint, Sides, SketchHit, SketchPointRec, SketchRec, SlotFill, SlotValue, ToolSpec, ToolState, Zoned,
    arm_count, code, common, corner_pairs, corner_set, crossing_starts, curve_at, curve_of, curve_under, has_sides,
    made_by_lines, makes_a_corner, mark_of, marked, point_at, point_rec_of, pointer_on_sheet, points_follow_lines,
    straight_joint, straight_joint_in_the_way, two_arms_at, unmarked, usual, zoned,
};

/// The fact of a tool clicked once since it was taken: the first click grows the set the selection brought, as a click
/// with Shift does, and every click after it acts as it lands (the released `corner_click`: the click that opens the
/// field grows the set rather than singling it out).
pub(super) const CLICKED: FactKey = FactKey::of(code!("corner-clicked"));

/// The facts of what the last click at a point did to the corner there: named it, or took it away. The plate says it
/// before the count of the set, as the released status line said it at each click at a point (`corner_point_says`);
/// the next click that moves the tool lets it go, and a point that makes no corner names none.
pub(super) const POINT_NAMED: FactKey = FactKey::of(code!("corner-point-named"));
/// See [`POINT_NAMED`].
pub(super) const POINT_TAKEN: FactKey = FactKey::of(code!("corner-point-taken"));
/// The fact of the last click at a point having put away the corner the lines make there ([`put_away_or_back`]); the
/// click that brings it back says the count of the set alone, as the released `LineShown` did.
pub(super) const LINE_PUT_AWAY: FactKey = FactKey::of(code!("corner-line-put-away"));

/// What a click does ([`landed`]), the tool marked clicked ([`CLICKED`]) by every click that replaces its state - on a
/// curve, a point, a crossing, the click fixing a quarter - as any click opened the field of the released tools; a
/// pick its slots take as they do any other (a face, an edge) is not. A click on nothing marks it too, and changes no
/// pick: the host owes the keyboard to the box only for a pick changed, so the caret stays in the second leg of a
/// bevel being typed.
pub(super) fn corner_hit(
    spec: &ToolSpec,
    state: &ToolState,
    pick: &Pick,
    sketch: &SketchRec,
    sides: Sides,
) -> HitAnswer {
    // what the last click at a point said goes with the next click that moves the tool: the rule starts from the
    // state without it, and says it again only where this click named or took away the corner of a point
    let mut fresh = state.clone();
    fresh.facts.remove(&POINT_NAMED);
    fresh.facts.remove(&POINT_TAKEN);
    fresh.facts.remove(&LINE_PUT_AWAY);
    match landed(spec, &fresh, pick, sketch, sides) {
        HitAnswer::Replace(mut next) => {
            next.facts.insert(CLICKED);
            HitAnswer::Replace(next)
        }
        // a click on nothing marks the tool clicked too, as it opened the field of the released tools: the next click
        // without Shift sets the corners anew. It changes no pick, so the keyboard stays where it is typing
        HitAnswer::Pass if !state.facts.contains(&CLICKED) => {
            let mut next = state.clone();
            next.facts.insert(CLICKED);
            HitAnswer::Replace(Box::new(next))
        }
        other @ (HitAnswer::Pass
        | HitAnswer::Fill(_)
        | HitAnswer::Toggle(_)
        | HitAnswer::Finish(_)
        | HitAnswer::Refuse(_)
        | HitAnswer::HandOver(_)) => other,
    }
}

/// What a click does: the point or the line clicked replaces the set, and with Shift - or as the first click since the
/// tool was taken ([`CLICKED`]) - goes into the set or out when the set holds it; a set with a side to give then
/// follows the pointer. A click on the sheet while a corner follows the pointer fixes it there.
fn landed(spec: &ToolSpec, state: &ToolState, pick: &Pick, sketch: &SketchRec, sides: Sides) -> HitAnswer {
    // a corner following the pointer is fixed by the click, on the side the click is, and the click does nothing else
    //
    if mark_of(state) == Some(Mark::Following)
        && let Some(place) = pointer_on_sheet(pick.at)
    {
        return HitAnswer::Replace(Box::new(marked(&quarter_kept(state, place), Mark::Fixed, place)));
    }
    let zone = zoned(pick, sketch);
    if let Some(Zoned::Crossing { curve, with, at }) = zone
        && let Some(next) = crossing_clicked(state, pick, CrossingNamed { sketch: sketch.id, curve, with, at })
    {
        return HitAnswer::Replace(Box::new(next));
    }
    let Some(value) = clicked_value(pick, sketch, zone) else {
        // A CLICK ON NOTHING CHANGES NOTHING AND SAYS NOTHING, the set kept: the released corner tools answered it with
        // no word of a miss (`CornerClick::SingleMode`; stand `the_fillet_of_corners_at_a_straight_joint_and_a_click_
        // on_nothing`), and the take hint stands on the plate
        if let Hit::Place { .. } = pick.on {
            return HitAnswer::Pass;
        }
        return usual::fill_by_wants(spec, state, pick);
    };
    if let Some(answer) = whole_shape_clicked(state, &value, pick, sketch, sides) {
        return answer;
    }
    let click = Click::of(state, pick);
    if let Some(point) = point_rec_of(&value)
        && made_by_lines(state.values(&CORNERS), sketch).contains(&point)
    {
        if click == Click::Grows {
            return HitAnswer::Replace(Box::new(put_away_or_back(state, value)));
        }
        // a plain click at a corner the lines make is a single selection of a point the set holds: the whole set
        // goes and the point with it, as the released click without Shift at an occupied point (`PointRemoved`)
        let mut next = unmarked(state);
        next.slots.remove(&CORNERS);
        next.facts.insert(POINT_TAKEN);
        return HitAnswer::Replace(Box::new(next));
    }
    regrouped(state, Clicked { pick, value, click }, sketch, sides)
}

/// A click with "All corners" ticked on a curve or a point of a shape that has corners ([`landed`]); `None` with the
/// tick off or off every such shape, for the click to act as it lands.
fn whole_shape_clicked(
    state: &ToolState,
    value: &SlotValue,
    pick: &Pick,
    sketch: &SketchRec,
    sides: Sides,
) -> Option<HitAnswer> {
    // with "All corners" ticked a curve clicked, or a point of it, brings every corner of its shape: with Shift, or as
    // the first click, into the set, or out of it when the set holds them all; else in place of it. A click at a
    // crossing (handled above) names the corner of the crossing, which is no corner of one shape.
    if !super::whole::takes_whole_shapes(state) {
        return None;
    }
    let corners = super::whole::corners_of_shapes(&[*value], sketch);
    let first = corners.first().copied()?;
    let mut next = unmarked(state);
    let held = next.slots.entry(CORNERS).or_default();
    let holds = |held: &SlotFill, corner: &SlotValue| {
        held.values().iter().any(|v| same_pick(Picks { held: v, clicked: corner }))
    };
    match Click::of(state, pick) {
        Click::Single => held.values_mut().clear(),
        Click::Grows if corners.iter().all(|c| holds(held, c)) => {
            held.values_mut().retain(|v| !corners.iter().any(|c| same_pick(Picks { held: v, clicked: c })));
            if next.values(&CORNERS).is_empty() {
                next.slots.remove(&CORNERS);
            }
            return Some(HitAnswer::Replace(Box::new(next)));
        }
        Click::Grows => {}
    }
    for corner in corners {
        if !holds(held, &corner) {
            held.values_mut().push(corner);
        }
    }
    Some(settled(next, &first, pick, sketch, sides))
}

/// How a click treats the set: with Shift, or as the first click since the tool was taken ([`CLICKED`]), it puts in
/// or takes out; otherwise it singles out what it lands on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Click {
    /// Into the set, or out when the set holds it.
    Grows,
    /// The set replaced by what the click lands on.
    Single,
}

impl Click {
    fn of(state: &ToolState, pick: &Pick) -> Self {
        if pick.modifiers.adds() || !state.facts.contains(&CLICKED) { Self::Grows } else { Self::Single }
    }
}

/// A click that landed on something of the sketch: the pick, what it took and how it treats the set.
#[derive(Clone, Copy)]
struct Clicked<'a> {
    pick: &'a Pick,
    value: SlotValue,
    click: Click,
}

/// What a click takes: the point its zone names, else a point or a curve under it, else - placed on the sheet - the
/// curve beneath.
fn clicked_value(pick: &Pick, sketch: &SketchRec, zone: Option<Zoned>) -> Option<SlotValue> {
    let zoned_point = match zone {
        Some(Zoned::Point(point)) => Some(SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::SketchPoint(point))))),
        Some(Zoned::Crossing { .. }) | None => None,
    };
    let placed = matches!(pick.on, Hit::Place { .. });
    zoned_point
        .or_else(|| point_at(pick, sketch.id))
        .or_else(|| curve_at(pick, sketch))
        .or_else(|| if placed { curve_under(pick, sketch) } else { None })
}

/// The set of corners a click on a point or a curve leaves - or the refusal of a straight joint in the way - then
/// fixed at the click or following the pointer ([`settled`]).
fn regrouped(state: &ToolState, clicked: Clicked<'_>, sketch: &SketchRec, sides: Sides) -> HitAnswer {
    let Clicked { pick, value, click } = clicked;
    let mut next = unmarked(state);
    // a point names a corner where two curves end at it and turn there ([`makes_a_corner`]): a free end or a joint of
    // 180 deg names none, as the released tool said nothing of a click at such a point
    let names_a_corner = point_rec_of(&value).is_some_and(|point| makes_a_corner(sketch, point));
    let held = next.slots.entry(CORNERS).or_default();
    let at = held.values().iter().position(|v| same_pick(Picks { held: v, clicked: &value }));
    let joins = click == Click::Grows && at.is_none();
    if (joins || second_of_a_pair(held.values(), &value, sketch))
        && let Some(at) = straight_joint_in_the_way(held.values(), &value, sketch)
    {
        return HitAnswer::Refuse(common::said(straight_joint(at)));
    }
    let said = changed(held, Change { value, at, click }, sketch);
    if names_a_corner && let Some(fact) = said {
        next.facts.insert(fact);
    }
    // the points of the set follow the lines this click changed
    if let Some(fill) = next.slots.get_mut(&CORNERS) {
        points_follow_lines(state.values(&CORNERS), fill.values_mut(), sketch);
    }
    if next.values(&CORNERS).is_empty() {
        next.slots.remove(&CORNERS);
    }
    settled(next, &value, pick, sketch, sides)
}

/// A value clicked, where the set holds it (if it does), and how the click treats the set.
#[derive(Clone, Copy)]
struct Change {
    value: SlotValue,
    at: Option<usize>,
    click: Click,
}

/// The set `held` changed by a click, and what it says of the corner at a point that names one: named, or taken.
fn changed(held: &mut SlotFill, change: Change, sketch: &SketchRec) -> Option<FactKey> {
    let Change { value, at, click } = change;
    if click == Click::Grows || (at.is_some() && curve_of(&value).is_some()) {
        // Shift puts in or takes out; a chosen curve clicked again goes, with Shift or without, its corner with it
        // (the released `LineLetGo`)
        let Some(at) = at else {
            held.values_mut().push(value);
            return Some(POINT_NAMED);
        };
        match crossing_of_side(held.values(), at) {
            Some(start) => {
                held.values_mut().drain(start..start + 2);
            }
            None => {
                held.values_mut().remove(at);
            }
        }
        return Some(POINT_TAKEN);
    }
    if at.is_some() {
        // a chosen point clicked again without Shift empties the set (the released `PointRemoved` of a plain click)
        held.values_mut().clear();
        return Some(POINT_TAKEN);
    }
    if second_of_a_pair(held.values(), &value, sketch) {
        held.values_mut().push(value);
        return None;
    }
    *held = SlotFill::of(vec![value]);
    Some(POINT_NAMED)
}

/// The state a click on the set leaves, the corner fixed at the click or following the pointer when the set has a
/// side to give.
fn settled(next: ToolState, value: &SlotValue, pick: &Pick, sketch: &SketchRec, sides: Sides) -> HitAnswer {
    if let Some(place) = pointer_on_sheet(pick.at).filter(|_| has_sides(next.values(&CORNERS), sketch, sides)) {
        // A click beside the corner's point, or on one of its lines, is on a side already - the side the preview
        // showed under the pointer - and fixes the corner there; a click right on the point, or on two curves that
        // cross, leaves the side to the pointer until a click fixes it.
        // only the point of several corners follows the pointer, as the released tools let it: at a corner of two
        // curves the click fixes it at once, the curve nearer the click the first leg of a bevel
        let on_point = point_rec_of(value)
            .is_some_and(|point| arm_count(sketch, point) > 2 && on_the_point(pick, sketch, point, place));
        let crossing = matches!(corner_set(next.values(&CORNERS), sketch, None), Some(CornerSet::Pair { .. }));
        let mark = if on_point || crossing { Mark::Following } else { Mark::Fixed };
        return HitAnswer::Replace(Box::new(marked(&next, mark, place)));
    }
    HitAnswer::Replace(Box::new(next))
}

/// A CLICK AT A POINT WHERE THE LINES OF THE SET MAKE A CORNER, with Shift or as the first click since the tool was
/// taken: the corner is put away - the point goes into the set, which leaves that corner uncut ([`made_by_lines`]) -
/// and the same click brings it back. The lines stay as they are, as the released click at a point with Shift moved
/// no line of the selection (`CornerSet::click_at_point`).
fn put_away_or_back(state: &ToolState, value: SlotValue) -> ToolState {
    let mut next = unmarked(state);
    let held = next.slots.entry(CORNERS).or_default();
    let back = held.values().iter().position(|v| same_pick(Picks { held: v, clicked: &value }));
    if let Some(at) = back {
        held.values_mut().remove(at);
    } else {
        held.values_mut().push(value);
        next.facts.insert(LINE_PUT_AWAY);
    }
    next
}

/// A CLICK AT THE CROSSING OF TWO CURVES, or within the zone of one where no corner stands, names the corner of that
/// crossing in place of the set - or, with Shift, beside the corners the set holds, as the released tool named the
/// corner of a crossing in the set at a click with Shift.
/// A click on the crossing, within the reach of a point, leaves the corner following the pointer until a click
/// on the sheet fixes its quarter; a click beside it is in a quarter already and fixes the corner there.
fn crossing_clicked(state: &ToolState, pick: &Pick, crossing: CrossingNamed) -> Option<ToolState> {
    let place = pointer_on_sheet(pick.at)?;
    let CrossingNamed { sketch, curve, with, at } = crossing;
    let mut next = unmarked(state);
    let mut values = if pick.modifiers.adds() { next.values(&CORNERS).to_vec() } else { Vec::new() };
    // Shift at a crossing the set holds takes it out, as Shift at a chosen point does
    if let Some(start) = crossing_held(&values, CurvePair { one: curve, other: with, at }) {
        values.drain(start..start + 2);
        if values.is_empty() {
            next.slots.remove(&CORNERS);
        } else {
            next.slots.insert(CORNERS, SlotFill::of(values));
        }
        return Some(next);
    }
    let mark = if at.distance(place) <= pick.grab.on_screen(ON_A_POINT) { Mark::Following } else { Mark::Fixed };
    // a corner fixed by this click keeps its quarter in its sides at once; one that follows keeps it at the click
    // that fixes it ([`quarter_kept`])
    let kept = if mark == Mark::Fixed { place } else { at };
    // the place of a side is the quarter its corner keeps; the hit of its curve stays at the crossing, which tells two
    // crossings of one pair of curves apart
    let side = |one| SlotValue::Sheet(SheetPoint { sketch, at: kept, on: Some(SketchHit::Curve { curve: one, at }) });
    values.extend([side(curve), side(with)]);
    next.slots.insert(CORNERS, SlotFill::of(values));
    Some(marked(&next, mark, place))
}

/// Two curves where they cross, as the sides of a crossing: two curves may cross at more than one place.
#[derive(Clone, Copy)]
struct CurvePair {
    one: Id<EntityRec>,
    other: Id<EntityRec>,
    at: Point2,
}

/// Where in `values` the crossing of `pair` starts, when the set holds it ([`crossing_starts`]): the same two curves,
/// hit at the same crossing.
fn crossing_held(values: &[SlotValue], pair: CurvePair) -> Option<usize> {
    let hit = |value: &SlotValue| match value {
        SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Curve { curve, at }), .. }) => {
            (at.distance(pair.at) <= tol::SAME_POINT.mm).then_some(*curve)
        }
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            None
        }
    };
    crossing_starts(values).into_iter().find(|start| {
        let sides = [values[*start], values[start + 1]].map(|value| hit(&value));
        sides == [Some(pair.one), Some(pair.other)] || sides == [Some(pair.other), Some(pair.one)]
    })
}

/// The start of the crossing of the set whose side the value at `at` is: a side picked again takes its crossing out
/// whole, the other side not left behind as a curve of its own.
fn crossing_of_side(values: &[SlotValue], at: usize) -> Option<usize> {
    crossing_starts(values).into_iter().find(|start| at == *start || at == start + 1)
}

/// The crossing of two curves a click names.
#[derive(Clone, Copy)]
struct CrossingNamed {
    sketch: Id<SketchRec>,
    curve: Id<EntityRec>,
    with: Id<EntityRec>,
    at: Point2,
}

/// Whether a click at `place` stands right on `point` rather than on a side of it: within a third of the grab of the
/// pick for a corner of two curves, within the reach of a point where more than two curves end.
fn on_the_point(pick: &Pick, sketch: &SketchRec, point: Id<SketchPointRec>, place: Point2) -> bool {
    let reach =
        if arm_count(sketch, point) > 2 { pick.grab.on_screen(ON_A_POINT) } else { pick.grab.reach() * ON_THE_POINT };
    sketch.points.get(point).is_some_and(|p| p.at.distance(place) <= reach)
}

/// Whether a click without Shift on `value` takes the second curve of a pair: the set holds one curve, which makes no
/// corner alone, and `value` is another curve that meets it at an end or crosses it - as the released corner tools
/// took it (`second_of_a_pair`), so a click on each of two curves names their corner as the same clicks with Shift do.
fn second_of_a_pair(held: &[SlotValue], value: &SlotValue, sketch: &SketchRec) -> bool {
    let [one] = held else { return false };
    if same_pick(Picks { held: one, clicked: value }) || curve_of(one).is_none() || curve_of(value).is_none() {
        return false;
    }
    // a curve alone names the corner at its end nearest the click, which is a corner only where two curves end
    let alone = match corner_set(std::slice::from_ref(one), sketch, None) {
        Some(CornerSet::Vertex(point)) => two_arms_at(sketch, point).is_some(),
        Some(CornerSet::Pair { .. } | CornerSet::Set { .. } | CornerSet::Curves(_) | CornerSet::All) => true,
        None => false,
    };
    if alone {
        return false;
    }
    match corner_set(&[*one, *value], sketch, None) {
        Some(CornerSet::Pair { .. }) => true,
        Some(CornerSet::Curves(curves)) => !corner_pairs(sketch, &curves).corners.is_empty(),
        Some(CornerSet::Vertex(_) | CornerSet::Set { .. } | CornerSet::All) | None => false,
    }
}

/// WHETHER TWO VALUES NAME THE SAME THING OF THE SKETCH: the same point, or the same curve wherever it was clicked, as
/// the released corner tools compared their picks by id. A curve value holds the place of its click, so `==` told one
/// line clicked at two places apart, and Shift on a chosen line put it in twice instead of taking it out.
fn same_pick(picks: Picks<'_>) -> bool {
    let Picks { held, clicked } = picks;
    match (point_rec_of(held), point_rec_of(clicked)) {
        (Some(x), Some(y)) => x == y,
        (None, None) => curve_of(held).is_some_and(|curve| curve_of(clicked) == Some(curve)),
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// A value a corner tool holds and the value a click gives, compared by [`same_pick`].
#[derive(Clone, Copy)]
struct Picks<'a> {
    /// The value held.
    held: &'a SlotValue,
    /// The value of the click.
    clicked: &'a SlotValue,
}

/// The share of the reach of a pick within which a click stands right on a corner's point rather than beside it, on a
/// side: a third of the reach, as the released program judged it (its corner zone over three).
const ON_THE_POINT: f64 = 1.0 / 3.0;

/// The state with the quarter `place` a click fixes kept in the corner that followed the pointer, where that corner is
/// a crossing: its two sides, the last values of the set, stand at the place from now on, so the corner keeps its
/// quarter when a later click names another corner and the pointer no longer steers it.
fn quarter_kept(state: &ToolState, place: Point2) -> ToolState {
    let mut next = state.clone();
    let Some(fill) = next.slots.get_mut(&CORNERS) else { return next };
    let n = fill.values().len();
    if crossing_starts(fill.values()).last().is_some_and(|start| start + 2 == n) {
        for value in &mut fill.values_mut()[n - 2..] {
            if let SlotValue::Sheet(sheet) = value {
                sheet.at = place;
            }
        }
    }
    next
}
