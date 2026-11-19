//! The points a dimension stands on that its own step makes: a quadrant of a circle or an arc clicked with the
//! dimension tool is a point made there, held on the curve and level (or upright) with its centre, and the middle of a
//! line clicked with it is a point made there, held at the middle ([`qymcad_ops::SketchOp::ReferencePoint`]); the
//! dimension is laid on it in the same step ([`OnMade`]), as the released tool made the point at a quadrant and
//! measured from it (`quadrant_under`). The one job owned here: a quadrant or a middle picked is read as a point before
//! it exists, and the step that makes it and lays the dimension is written.

use qymcad_doc::{ConstraintKind, EntityKind, EntityRec, Id, PointMade, SketchPointRec};
use qymcad_math::Point2;
use qymcad_ops::{
    AddDimension, Batch, BatchStep, HeldSize, MadeIndex, MadePoint, MadeRecord, MadeTie, OnMade, OpRequest,
    QuadrantSide, Reference, ReferencePoint, SketchOp, StepDoes, StepIndex, TiePlace,
};
use qymcad_pick::{QuadrantSide as PickSide, SketchHit};
use qymcad_tool::{Draft, SheetPoint, SlotValue, ToolRead, ToolState, Wanted};

use super::geometry;
use super::shared::{Held, MadeSpot, Sheet, stand_in};
use super::value::{Laid, Repeat, ValueKeys, mode_of, ready};

/// A place of a curve picked where the dimension's step makes a point: the place on the curve (a quadrant of a circle
/// or an arc, the middle of a line) and where it stands.
#[derive(Clone, Copy)]
pub(super) struct MadePick {
    /// The place on the curve the point is made at and held to.
    reference: Reference,
    /// Where it stands.
    at: Point2,
}

impl MadePick {
    /// A point made at the middle of a line, where none stands yet.
    pub(super) fn middle(laid: &super::middles::LaidMiddle) -> MadePick {
        MadePick { reference: Reference::Middle(laid.line), at: laid.at }
    }

    /// Whether the place picked is the middle of a line.
    pub(super) fn is_middle(&self) -> bool {
        matches!(self.reference, Reference::Middle(_))
    }

    /// The curve the place is on.
    pub(super) fn curve(&self) -> Id<EntityRec> {
        match self.reference {
            Reference::Middle(curve) | Reference::Quadrant { curve, side: _ } => curve,
        }
    }
}

/// The quadrant of a circle or an arc a value of a slot was picked at; `None` for anything else, a quadrant of an
/// ellipse among them (the released tool laid a point on the quadrants of circles and arcs only).
pub(super) fn round_quadrant(sheet: Sheet<'_>, value: &SlotValue) -> Option<MadePick> {
    let SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Quadrant { curve, side, at }), .. }) = value else {
        return None;
    };
    let entity = sheet.rec().entities.get(*curve)?;
    if !matches!(entity.kind, EntityKind::Circle { .. } | EntityKind::Arc(_)) {
        return None;
    }
    let side = match side {
        PickSide::First => QuadrantSide::Right,
        PickSide::Second => QuadrantSide::Top,
        PickSide::FirstBack => QuadrantSide::Left,
        PickSide::SecondBack => QuadrantSide::Bottom,
    };
    Some(MadePick { reference: Reference::Quadrant { curve: *curve, side }, at: *at })
}

/// The curve a pick at its quadrant stood on.
pub(super) fn quadrant_curve(value: &SlotValue) -> Option<Id<EntityRec>> {
    let SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Quadrant { curve, .. }), .. }) = value else {
        return None;
    };
    Some(*curve)
}

/// The curve of the sketch a pick stood on, when it stood on one; a line clicked at its middle is that line.
pub(super) fn curve_of_pick(value: &SlotValue) -> Option<Id<EntityRec>> {
    let SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Curve { curve, .. }), .. }) = value else {
        return middle_line(value);
    };
    Some(*curve)
}

/// The line a pick stood on the middle of.
pub(super) fn middle_line(value: &SlotValue) -> Option<Id<EntityRec>> {
    let SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Midpoint { line, .. }), .. }) = value else {
        return None;
    };
    Some(*line)
}

/// The points the step laying a dimension makes first, each at a quadrant or a middle picked, read by its stand-in.
#[derive(Default)]
pub(super) struct MadePoints {
    /// Each point made: its stand-in and the place picked.
    made: Vec<MadeAt>,
}

/// A point made at a quadrant or a middle, read as its stand-in until it is made.
#[derive(Clone, Copy)]
struct MadeAt {
    /// The stand-in id the dimension names it by.
    id: Id<SketchPointRec>,
    /// The place picked.
    pick: MadePick,
}

impl MadePoints {
    /// The point made at `pick`, as the dimension names it.
    pub(super) fn point(&mut self, pick: MadePick) -> Held {
        let id = stand_in(self.made.len());
        self.made.push(MadeAt { id, pick });
        Held::Point(id)
    }

    /// Whether no point is made.
    pub(super) fn is_empty(&self) -> bool {
        self.made.is_empty()
    }

    /// The sheet with the points made read where they will stand.
    pub(super) fn on<'a>(&self, sheet: Sheet<'a>) -> Sheet<'a> {
        self.made.iter().fold(sheet, |sheet, made| sheet.with_made(MadeSpot { id: made.id, at: made.pick.at }))
    }
}

/// A dimension on points its own step makes: the dimension, naming them by their stand-ins, and the points.
pub(super) struct OnMadePoints {
    /// The dimension.
    pub(super) laid: Laid,
    /// The points made.
    pub(super) made: MadePoints,
}

/// THE DIMENSION ON A QUADRANT, ONE STEP: a point made at each quadrant picked and the dimension laid on the points
/// made, one undo step named as the dimension (the reference point supports it, [`qymcad_ops::Batch`]). Clicked on the
/// far sides of two circles it measures between those sides, not the least distance between the near ones.
pub(super) fn draft(state: &ToolState, read: &ToolRead<'_>, keys: &ValueKeys<'_>, on: &OnMadePoints) -> Draft {
    let waiting = || Draft::Waiting(Wanted::Field(keys.value.clone()));
    let Some(sheet) = Sheet::open(read) else { return waiting() };
    let Some(input) = state.input(keys.value) else { return waiting() };
    let sketch = sheet.rec().id;
    let add = AddDimension {
        sketch,
        kind: on.laid.kind.clone(),
        value: input.clone(),
        mode: mode_of(state, keys.reference, Repeat::No),
        label: geometry::label(on.made.on(sheet), &on.laid.kind, on.laid.place),
        name: None,
        if_held: HeldSize::Reference,
    };
    let mut points = Vec::new();
    let mut steps = Vec::new();
    for (index, made) in on.made.made.iter().enumerate() {
        let Some(place) = place_among(&add.kind, made.id) else { return waiting() };
        points.push(MadePoint {
            place: TiePlace { index: place },
            made: MadeRecord { step: StepIndex { index }, among: MadeIndex::FIRST },
        });
        let reference = ReferencePoint { sketch, at: made.pick.reference, made: PointMade::ForDimension };
        steps.push(BatchStep {
            at: None,
            does: StepDoes::Request(OpRequest::Sketch(SketchOp::ReferencePoint(reference))),
        });
    }
    let tie = MadeTie::Dimension(add);
    steps.push(BatchStep { at: None, does: StepDoes::OnMade(OnMade { tie, points, curves: Vec::new() }) });
    ready(OpRequest::Batch(Batch { steps }))
}

/// The place of `point` among the points a constraint or a dimension ties, in the order they are handed.
pub(super) fn place_among(kind: &ConstraintKind, point: Id<SketchPointRec>) -> Option<usize> {
    let mut place = None;
    let mut at = 0;
    kind.each_point(&mut |each| {
        if each == point && place.is_none() {
            place = Some(at);
        }
        at += 1;
    });
    place
}
