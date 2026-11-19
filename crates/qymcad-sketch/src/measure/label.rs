//! The label of a dimension dragged with nothing in hand: the press on a dimension of the open sketch takes this tool,
//! the drag leads the label (the line and the caption of a distance, the arc and the caption of an angle, the leader
//! of a radius, the arc of an arc length) and the release writes where it was left, one undo step
//! ([`SketchOp::MoveLabel`]). The drawing follows the pointer through the draft the view lays
//! ([`qymcad_tool::ViewOver::drafted`]).
//!
//! The one job owned here: where a label goes when the pointer is led from the place it grabbed it to another, in
//! sketch units only, so the drag holds at every zoom. The part of the move across a dimension line moves the line, the
//! part along it the caption, past an arrow onto a shelf; an angle's arc follows the pointer out and in and its caption
//! round; a radius turns its leader to the pointer and lays its caption on the line inside the circle or on the shelf
//! outside it; an arc length moves its arc out and in.

use qymcad_curve2::{Arc2, Ends2, Segment2};
use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, DimLabel, DistanceAxis, Evaluation, Id, ItemRef, LabelAlong, LabelStand,
    LinePoints, Refusal, RoundSize, SketchPointRec, SketchRec,
};
use qymcad_math::{Angle, Length, Point2, Relative, Unit2, Vec2, tol};
use qymcad_ops::{MoveDimLabel, OpRequest, SketchOp, curve_distance_places};
use qymcad_phrase::{MessageKey, key};
use qymcad_pick::{
    AngleLines, AngleRays, AngleSides, CaptionSize, DimensionOf, EdgeDistanceDimension, EdgeEndAt, Showing, SketchHit,
    SketchKind, TextTurn,
};
use qymcad_raster::OverlayList;
use qymcad_tool::{
    After, AfterApply, BodyGrab, BoxLayout, BoxPlace, Derived, Draft, Ends, Flow, Follow, Gesture, GrabBy, GrabHands,
    HitAnswer, IconId, IconRef, Made, Memo, Moved, Need, OpKind, Pick, PressAnswer, PressKey, PreviewKind, Product,
    ProductKind, Remember, ReopenTarget, Reset, SheetPoint, Shown, SlotFill, SlotKey, SlotSpec, SlotValue, Takes,
    TakesBefore, Tool, ToolContract, ToolHead, ToolId, ToolRead, ToolRun, ToolSpec, ToolStart, ToolState, Wanted,
    usual,
};

use super::Built;
use super::shared::builtin;
use crate::common::{
    BUDGET, Counted, EmptySheet, bench_id, fixture, missed_at, named, open_sketch, pointer_on_sheet, sheet_wants,
};
use crate::dimension_marks::DIMENSIONS;
use qymcad_tool::kit::KitFault;

/// The code of the tool: no command row takes it, only the drag of a dimension.
const TOOL: &str = "dim-label";

/// The help article of the dimensions.
const ARTICLE: &str = "sketch/11-dimensions";

/// The share of the line of a radius or a diameter its caption stands within, inside the circle: never on the centre
/// nor on the rim, where the leader meets the arrow.
const INSIDE_LEAST: f64 = 0.05;
/// See [`INSIDE_LEAST`].
const INSIDE_MOST: f64 = 0.95;

/// How far round an angle its caption is led, as a share of the angle from its first side: a turn past the sides by
/// as much as the angle itself, the arc running on to it.
const ANGLE_SHARE_LEAST: f64 = -1.0;
/// See [`ANGLE_SHARE_LEAST`].
const ANGLE_SHARE_MOST: f64 = 2.0;

/// The drag of a label.
pub(super) struct LabelDrag {
    spec: ToolSpec,
    dimension: SlotKey,
}

/// Where a drag holds: the point of the sheet the press grabbed and where the pointer is now.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hold {
    grip: Point2,
    now: Point2,
}

impl Hold {
    /// The hold the tool's own record keeps, once the drag has begun: four numbers.
    fn of(memo: &Memo) -> Option<Hold> {
        let numbers = memo.numbers();
        let [gx, gy, nx, ny] = numbers.as_slice() else { return None };
        Some(Hold { grip: Point2 { x: *gx, y: *gy }, now: Point2 { x: *nx, y: *ny } })
    }

    /// The record that keeps the hold.
    fn memo(self) -> Memo {
        Memo::of_numbers(&[self.grip.x, self.grip.y, self.now.x, self.now.y])
    }
}

impl LabelDrag {
    fn new() -> Result<LabelDrag, KitFault> {
        let dimension = named("dimension", SlotKey::new)?;
        let spec = ToolSpec {
            id: tool()?,
            head: ToolHead {
                name: MessageKey::Builtin(key!("sk-move-dim-label")),
                icon: IconRef::Builtin(IconId::SketchDimLinear),
                help: qymcad_tool::kit::article(ARTICLE)?,
            },
            flow: Flow::Drag,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![SlotSpec {
                key: dimension.clone(),
                ask: builtin(key!("sk-dim-pick-hint")),
                readout: builtin(key!("opt-selected-n")),
                wants: sheet_wants(&[SketchKind::Dimension], EmptySheet::Refused),
                rows: Vec::new(),
                takes: Takes::One,
                need: Need::Required,
                before: TakesBefore::Never,
                reset: Reset::Never,
                shown: Shown::Always,
                picks: Shown::Always,
            }],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::Nothing,
            after_apply: AfterApply::PutDown,
            product: ProductKind::Operation(OpKind::Sketch),
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::ByPicks,
            // the label moved is laid in the document frame by frame through a gesture of the session, as the drag of
            // the geometry is: the released label followed the pointer every frame of the drag
            preview: PreviewKind::Gesture,
            layout: BoxLayout::default(),
        };
        Ok(LabelDrag { spec, dimension })
    }

    /// The dimension the drag holds, read off its slot.
    fn held(&self, state: &ToolState) -> Option<Id<ConstraintRec>> {
        state.values(&self.dimension).first().and_then(|value| match value {
            SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Dimension(id)), .. }) => Some(*id),
            SlotValue::Item(picked) => match picked.item {
                ItemRef::Record(AnyId::Constraint(id)) => Some(id),
                ItemRef::Record(_) | ItemRef::Body(_) => None,
            },
            SlotValue::Sheet(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => None,
        })
    }
}

/// The id of the tool.
fn tool() -> Result<ToolId, KitFault> {
    Ok(ToolId { bench: bench_id()?, tool: named(TOOL, qymcad_tool::Code::new)? })
}

impl Tool for LabelDrag {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        open_sketch(read)?;
        Ok(usual::start_from_selection(&self.spec, start))
    }

    /// The press that begins the drag takes the dimension and holds the point grabbed; the release moves the hold to
    /// where it is let go (the host then lays the drag, one step).
    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        let Some(at) = pointer_on_sheet(pick.at) else { return HitAnswer::Pass };
        match pick.gesture {
            Gesture::DragBegin => {
                let HitAnswer::Fill(put) = usual::fill_by_wants(&self.spec, state, pick) else {
                    return HitAnswer::Pass;
                };
                let mut next = state.clone();
                next.slots.insert(put.slot, SlotFill { values: vec![put.value] });
                next.memo = Hold { grip: at, now: at }.memo();
                HitAnswer::Replace(Box::new(next))
            }
            Gesture::DragEnd => match Hold::of(&state.memo) {
                Some(hold) => {
                    let mut next = state.clone();
                    next.memo = Hold { now: at, ..hold }.memo();
                    HitAnswer::Replace(Box::new(next))
                }
                None => HitAnswer::Pass,
            },
            Gesture::Click | Gesture::DragStep | Gesture::Rest | Gesture::Frame { .. } => HitAnswer::Pass,
        }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    /// Each step of the drag moves the hold to the pointer, so the label drawn follows it.
    fn pointer(&self, state: &ToolState, at: &Pick, _read: &ToolRead<'_>) -> Follow {
        let (Gesture::DragStep, Some(now), Some(hold)) = (at.gesture, pointer_on_sheet(at.at), Hold::of(&state.memo))
        else {
            return Follow::Nothing;
        };
        let mut next = state.clone();
        next.memo = Hold { now, ..hold }.memo();
        Follow::Moves(Box::new(Moved { state: next, ghost: OverlayList::default() }))
    }

    fn derive(&self, _state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        Derived::default()
    }

    /// The label of the dimension held, moved by the drag; waiting until the drag has begun and moved it.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let wanted = || Draft::Waiting(Wanted::Slot(self.dimension.clone()));
        let (Some(sketch), Some(constraint), Some(hold)) =
            (read.sketch.and_then(|id| read.doc.sketch(id)), self.held(state), Hold::of(&state.memo))
        else {
            return wanted();
        };
        let Some(record) = sketch.constraints.get(constraint) else { return wanted() };
        let Some(was) = record.dimension().map(|dimension| dimension.label) else { return wanted() };
        let ask = LeadAsk { sketch, evaluation: read.evaluation, kind: &record.kind, was, hold };
        match led(&ask) {
            Some(label) if label != was => {
                let moved = MoveDimLabel { sketch: sketch.id, constraint, label };
                Draft::Ready(Product::Operation(Box::new(OpRequest::Sketch(SketchOp::MoveLabel(moved)))))
            }
            Some(_) | None => wanted(),
        }
    }

    fn back(&self, state: &ToolState) -> qymcad_tool::Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        crate::common::reopens_no_record(target)
    }
}

/// What a label is led by: the sketch as it stands, its values, what the dimension measures, where its label stood
/// when the drag began and the hold.
struct LeadAsk<'a> {
    sketch: &'a SketchRec,
    evaluation: &'a Evaluation,
    kind: &'a ConstraintKind,
    was: DimLabel,
    hold: Hold,
}

/// WHERE THE LABEL GOES when the pointer is led from the grip to where it is now; `None` where a point the dimension
/// stands on is gone.
fn led(ask: &LeadAsk<'_>) -> Option<DimLabel> {
    let sketch = ask.sketch;
    let at = |id: Id<SketchPointRec>| sketch.point_at(id);
    let segment = |line: LinePoints| Some(Segment2 { from: at(line.start)?, to: at(line.end)? });
    match ask.kind {
        ConstraintKind::Distance { first, second, axis } => {
            let between = Segment2 { from: at(*first)?, to: at(*second)? };
            let run = between.to - between.from;
            let line = match axis {
                DistanceAxis::Horizontal => Along { from: between.from, run: Vec2 { x: run.x, y: 0.0 }, side: -UP },
                DistanceAxis::Vertical => Along { from: between.from, run: Vec2 { x: 0.0, y: run.y }, side: RIGHT },
                DistanceAxis::Aligned => Along { from: between.from, run, side: way_or_up(-run.left()) },
            };
            Some(line.lead(ask))
        }
        ConstraintKind::DistancePL { point, line, .. } => {
            let point = at(*point)?;
            let line = segment(*line)?;
            let way = way_or_right(line.to - line.from);
            let foot = line.from + way * (point - line.from).dot(way);
            Some(Along { from: point, run: foot - point, side: way }.lead(ask))
        }
        ConstraintKind::EdgeDistance { first, second } => {
            let end = |end: &qymcad_doc::EdgeEnd| {
                Some(EdgeEndAt {
                    centre: at(end.centre)?,
                    radius: sketch.radius_about(end.centre).unwrap_or(Length::mm(0.0)),
                    side: end.side,
                })
            };
            let laid = EdgeDistanceDimension {
                layout: DIMENSIONS,
                of: DimensionOf::Draft,
                first: end(first)?,
                second: end(second)?,
                label: ask.was,
                caption: CaptionSize { width: 0.0, height: 0.0 },
                turn: TextTurn::AlongLine,
                shown: Showing::Shown,
            };
            let places = laid.places();
            Some(aligned(places).lead(ask))
        }
        ConstraintKind::CurveDistance { .. } => {
            Some(aligned(curve_distance_places(sketch, ask.evaluation, ask.kind)?).lead(ask))
        }
        ConstraintKind::Angle { from, vertex, to } => Some(angle_lead(
            ask,
            AngleSides::at_vertex(AngleRays { from: at(*from)?, vertex: at(*vertex)?, to: at(*to)? }),
        )),
        ConstraintKind::AngleLines { first, second } => {
            let sides = AngleSides::of_lines(AngleLines { first: segment(*first)?, second: segment(*second)? })?;
            Some(angle_lead(ask, sides))
        }
        ConstraintKind::Diameter { centre, size } => {
            let round =
                Round { centre: at(*centre)?, radius: sketch.radius_about(*centre).map_or(0.0, |r| r.mm), size: *size };
            Some(radial_lead(ask, round))
        }
        ConstraintKind::ArcLength { arc } => {
            let centre = at(arc.centre)?;
            let middle = arc_middle(centre, Segment2 { from: at(arc.start)?, to: at(arc.end)? }, arc.turning);
            let moved = (ask.hold.now - ask.hold.grip).dot(middle);
            Some(DimLabel { stand: LabelStand::Off(Length::mm(stand_of(ask.was) + moved)), along: ask.was.along })
        }
        ConstraintKind::Fixed { .. }
        | ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Horizontal { .. }
        | ConstraintKind::Vertical { .. }
        | ConstraintKind::Orientation { .. }
        | ConstraintKind::Coincident { .. }
        | ConstraintKind::Parallel { .. }
        | ConstraintKind::Perpendicular { .. }
        | ConstraintKind::Equal { .. }
        | ConstraintKind::Collinear { .. }
        | ConstraintKind::Midpoint { .. }
        | ConstraintKind::MidpointOnArc { .. }
        | ConstraintKind::Tangent { .. }
        | ConstraintKind::CircleTangent { .. }
        | ConstraintKind::Symmetric { .. }
        | ConstraintKind::PointOnLine { .. }
        | ConstraintKind::EqualRadius { .. }
        | ConstraintKind::PointOnCircle { .. }
        | ConstraintKind::PointOnEllipse { .. }
        | ConstraintKind::PointOnCurve { .. }
        | ConstraintKind::TangentCurves { .. }
        | ConstraintKind::Concentric { .. } => None,
    }
}

/// Up the sheet.
const UP: Vec2 = Vec2 { x: 0.0, y: 1.0 };
/// Right along the sheet.
const RIGHT: Vec2 = Vec2 { x: 1.0, y: 0.0 };

/// The direction of `v`, or up the sheet for none.
fn way_or_up(v: Vec2) -> Vec2 {
    v.unit().map_or(UP, Unit2::get)
}

/// The direction of `v`, or right along the sheet for none.
fn way_or_right(v: Vec2) -> Vec2 {
    v.unit().map_or(RIGHT, Unit2::get)
}

/// A dimension line before its stand: from where it starts, the way and length it runs, and the side a positive stand
/// shifts it to, of unit length.
struct Along {
    from: Point2,
    run: Vec2,
    side: Vec2,
}

/// The line of an aligned distance between `places`, shifted to the right of the way between them.
fn aligned(places: Segment2) -> Along {
    let run = places.to - places.from;
    Along { from: places.from, run, side: way_or_up(-run.left()) }
}

impl Along {
    /// The share of the line a point stands at, along it from its start; nought on a line of no length.
    fn share(&self, p: Point2) -> f64 {
        let length = self.run.dot(self.run);
        if length <= tol::SAME_POINT.mm * tol::SAME_POINT.mm { 0.0 } else { (p - self.from).dot(self.run) / length }
    }

    /// The label led: the stand moved by the part of the move across the line, the caption by the part along it,
    /// from where it stood: the middle for a caption left at its place, unless the grip stood past an arrow on a
    /// shelf.
    fn lead(&self, ask: &LeadAsk<'_>) -> DimLabel {
        let Hold { grip, now } = ask.hold;
        let stand = stand_of(ask.was) + (now - grip).dot(self.side);
        let from = match ask.was.along {
            LabelAlong::Share(led) => led.share,
            LabelAlong::Default => {
                let gripped = self.share(grip);
                if (0.0..=1.0).contains(&gripped) { 0.5 } else { gripped }
            }
        };
        let share = from + self.share(now) - self.share(grip);
        DimLabel { stand: LabelStand::Off(Length::mm(stand)), along: LabelAlong::Share(Relative { share }) }
    }
}

/// How far a label stands off, in sketch units: nought at its default place.
fn stand_of(label: DimLabel) -> f64 {
    match label.stand {
        LabelStand::Off(length) => length.mm,
        LabelStand::Default | LabelStand::Toward(_) => 0.0,
    }
}

/// The label of an angle led: the arc out and in by the pointer's distance from the vertex, from the radius it stood
/// at (or where the grip stood, for an arc at its default radius), the caption round to the share of the angle the
/// pointer stands at, past a side by as much as the angle at most.
fn angle_lead(ask: &LeadAsk<'_>, sides: AngleSides) -> DimLabel {
    let Hold { grip, now } = ask.hold;
    let vertex = sides.vertex;
    let radius = match ask.was.stand {
        LabelStand::Off(length) if length.mm > 0.0 => length.mm,
        LabelStand::Off(_) | LabelStand::Default | LabelStand::Toward(_) => grip.distance(vertex),
    };
    let radius = (radius + now.distance(vertex) - grip.distance(vertex)).max(tol::SAME_POINT.mm);
    let first = sides.first.toward - vertex;
    let second = sides.second.toward - vertex;
    let sweep = first.cross(second).atan2(first.dot(second));
    let pointer = now - vertex;
    let along = if sweep.abs() > tol::DIRECTION && pointer.length() > tol::SAME_POINT.mm {
        let turn = first.cross(pointer).atan2(first.dot(pointer));
        LabelAlong::Share(Relative { share: (turn / sweep).clamp(ANGLE_SHARE_LEAST, ANGLE_SHARE_MOST) })
    } else {
        ask.was.along
    };
    DimLabel { stand: LabelStand::Off(Length::mm(radius)), along }
}

/// A circle or an arc a radius or a diameter measures.
#[derive(Clone, Copy)]
struct Round {
    centre: Point2,
    radius: f64,
    size: RoundSize,
}

/// The label of a radius or a diameter led: the leader turned to the pointer, the caption on the line inside the
/// circle at the share of the line the pointer stands at, on the shelf past the knee outside it.
fn radial_lead(ask: &LeadAsk<'_>, round: Round) -> DimLabel {
    let out = ask.hold.now - round.centre;
    let reach = out.length();
    let stand = if reach > tol::SAME_POINT.mm { LabelStand::Toward(out.heading()) } else { ask.was.stand };
    let along = if reach > round.radius || round.radius <= tol::SAME_POINT.mm {
        LabelAlong::Default
    } else {
        let share = match round.size {
            RoundSize::Radius => reach / round.radius,
            RoundSize::Diameter => (reach + round.radius) / (2.0 * round.radius),
        };
        LabelAlong::Share(Relative { share: share.clamp(INSIDE_LEAST, INSIDE_MOST) })
    };
    DimLabel { stand, along }
}

/// The direction from the centre of an arc to the middle of it, the way it turns from its start to its end.
fn arc_middle(centre: Point2, ends: Segment2, turning: qymcad_doc::Turning) -> Vec2 {
    let arc = Arc2::from_ends(centre, Ends2 { start: ends.from, end: ends.to }, turning.winding());
    let middle = arc.map_or(0.0, |arc| arc.start.to_radians() + 0.5 * arc.sweep.radians());
    Vec2::at_heading(Angle::radians(middle))
}

/// The press of the view that takes the drag: the start of a drag on a dimension of the open sketch.
pub(super) fn grab() -> Result<BodyGrab, KitFault> {
    Ok(BodyGrab {
        by: GrabBy::Drag,
        wants: sheet_wants(&[SketchKind::Dimension], EmptySheet::Refused),
        tool: ToolRun { tool: tool()?, preset: None },
        hands: GrabHands::Nothing,
    })
}

/// The drag of a label and its contract: no command takes it, so the contract holds the rectangle of the fixture as it
/// is, the drag laying no dimension of its own.
pub(super) fn drag() -> Result<Built, KitFault> {
    let tool = LabelDrag::new()?;
    let still = Counted { points: 5, lines: 4, constraints: Some(8), ..Counted::default() }.outcome();
    let contract = ToolContract {
        taken: qymcad_tool::TakenBy::Grab(GrabBy::Drag),
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: tool.spec.id.clone(),
        fixture: fixture("sized-rectangle-in-sketch")?,
        // the label of the height, laid 8 right of the right side at (48, 15), carried 8 further right
        picks: vec![
            qymcad_tool::Aim::Sheet(Point2 { x: 48.0, y: 15.0 }),
            qymcad_tool::Aim::Sheet(Point2 { x: 56.0, y: 15.0 }),
        ],
        wrong: vec![missed_at(Point2 { x: 100.0, y: 100.0 })],
        typical: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: still,
        node: None,
        undo: Some(builtin(key!("sk-move-dim-label"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    };
    Ok(Built::of(tool, contract))
}
