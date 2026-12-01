//! What the measuring and constraining tools share: the reading of a pick as what a dimension or a constraint ties (a
//! point, a straight, a round curve, an ellipse, a spline, the middle of a line, a bare spot of the sheet, a body
//! edge), what the sketch holds of them (a size driving, a point pinned, a constraint held already), and the notes the
//! tools say on the plate. The one job owned here: a pick of the sheet is read once, the same way by every tool of
//! the group.

use qymcad_doc::{
    AnyId, ArcPoints, ConstraintKind, ConstraintRec, CurveRef, DimMode, EllipseFrame, EllipseSpan, EntityKind,
    EntityRec, Id, IdAlloc, ItemRef, LinePoints, SketchPointRec, SketchRec, TopoKind,
};
use qymcad_math::Point2;
use qymcad_ops::{EdgeRef, FaceRef};
use qymcad_phrase::{Key, key};
use qymcad_pick::{SheetAxis, SketchHit};
use qymcad_tool::{SheetPoint, SlotValue, ToolRead};

use crate::common::{edge_ref, round_dimensions};

pub(super) use qymcad_tool::kit::builtin;

/// Whether a straight is a drawn line or an axis of the sheet. An axis is a straight to tie to, never a length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StraightOf {
    /// A line of the sketch.
    Drawn,
    /// An axis of the sheet, by the frame's points.
    Axis,
}

/// A straight a pick gave: its two points and what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Straight {
    /// Its ends (for an axis, the anchor and the guide).
    pub(super) line: LinePoints,
    /// What it is.
    pub(super) of: StraightOf,
}

/// A round curve a pick gave: its centre, its radius as the sketch stands, and whether it is a whole circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Round {
    /// The centre.
    pub(super) centre: Id<SketchPointRec>,
    /// The radius, in sketch units.
    pub(super) radius: f64,
    /// A whole circle, or the arc drawn.
    pub(super) shape: RoundShape,
}

/// A whole circle or an arc of one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum RoundShape {
    /// A whole circle.
    Circle,
    /// An arc, by its points.
    Arc(ArcPoints),
}

/// An ellipse a pick gave: its frame, and its span for an arc of one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Oval {
    /// The frame.
    pub(super) frame: EllipseFrame,
    /// The span of an arc of it.
    pub(super) span: Option<EllipseSpan>,
}

/// What a pick of the sheet is to a dimension or a constraint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Held {
    /// A point of the sketch, the origin among them.
    Point(Id<SketchPointRec>),
    /// A line, or an axis of the sheet.
    Straight(Straight),
    /// A circle or an arc.
    Round(Round),
    /// An ellipse or an arc of one.
    Oval(Oval),
    /// A spline.
    Spline(Id<EntityRec>),
    /// The middle of a line: no point of the sketch, the line it halves.
    Middle(LinePoints),
    /// A place of the sheet that is no point of the sketch.
    Spot(Point2),
}

impl Held {
    /// What the released dimension tool said once this was its first pick and the second was awaited
    /// (`dim_click_inner`): the length of a line or the size of a curve following the pointer, or an axis, a point, a
    /// spline waiting for a second thing.
    pub(super) fn first_pick_words(self) -> Key {
        match self {
            Held::Straight(Straight { line: _, of: StraightOf::Drawn }) => key!("sk-length-hint"),
            Held::Straight(Straight { line: _, of: StraightOf::Axis }) => key!("sk-axis-picked"),
            Held::Point(_) | Held::Middle(_) | Held::Spot(_) => key!("sk-point-picked"),
            Held::Round(_) | Held::Oval(_) => key!("sk-size-hint"),
            Held::Spline(_) => key!("sk-curve-picked"),
        }
    }

    /// The curve a constraint or a distance refers to: an arc as it is drawn, a circle as its whole round.
    pub(super) fn curve(self) -> Option<CurveRef> {
        match self {
            Held::Point(point) => Some(CurveRef::Point { point }),
            Held::Straight(straight) => Some(CurveRef::Line(straight.line)),
            Held::Round(round) => Some(match round.shape {
                RoundShape::Circle => CurveRef::Round { centre: round.centre },
                RoundShape::Arc(arc) => CurveRef::Arc(arc),
            }),
            Held::Oval(oval) => Some(CurveRef::Oval { ellipse: oval.frame, span: oval.span }),
            Held::Spline(curve) => Some(CurveRef::Spline { curve }),
            Held::Middle(_) | Held::Spot(_) => None,
        }
    }

    /// The centre of a round curve or an ellipse.
    pub(super) fn centre(self) -> Option<Id<SketchPointRec>> {
        match self {
            Held::Round(round) => Some(round.centre),
            Held::Oval(oval) => Some(oval.frame.centre),
            Held::Point(_) | Held::Straight(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => None,
        }
    }
}

/// The most points a dimension stands on that its own step makes: one for each of its two picks.
const MADE_AT_MOST: usize = 2;

/// A point a dimension stands on that the step laying it makes first (a quadrant of a circle clicked): until the step
/// runs it has no record, so it is named by a stand-in id no record of a document holds ([`stand_in`]) and read where
/// it will be made, and the dimension is measured and its label laid as it will stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MadeSpot {
    /// The stand-in id.
    pub(super) id: Id<SketchPointRec>,
    /// Where the point will be made.
    pub(super) at: Point2,
}

/// The `n`-th stand-in id of a point made in the step that lays a dimension on it: counted down from the top of the
/// range of ids, which a document allocating from 1 upward never reaches.
pub(super) fn stand_in(n: usize) -> Id<SketchPointRec> {
    let below_top = u64::try_from(n).unwrap_or(u64::MAX / 2).saturating_add(1);
    IdAlloc::past(u64::MAX - below_top, None).fresh()
}

/// The sketch open, as the tools of the group read it, with the points a dimension's own step will make.
#[derive(Clone, Copy)]
pub(super) struct Sheet<'a> {
    rec: &'a SketchRec,
    made: [Option<MadeSpot>; MADE_AT_MOST],
}

impl<'a> Sheet<'a> {
    /// The sketch open for editing, when there is one and the document holds it.
    pub(super) fn open(read: &ToolRead<'a>) -> Option<Sheet<'a>> {
        read.doc.sketch(read.sketch?).map(|rec| Sheet { rec, made: [None; MADE_AT_MOST] })
    }

    /// The sketch `rec` as it stands, with no point made by a step.
    pub(super) fn of(rec: &'a SketchRec) -> Sheet<'a> {
        Sheet { rec, made: [None; MADE_AT_MOST] }
    }

    /// The sheet with `spot` read as a point of it; past [`MADE_AT_MOST`] spots the sheet is as it was.
    pub(super) fn with_made(self, spot: MadeSpot) -> Sheet<'a> {
        let mut made = self.made;
        if let Some(free) = made.iter_mut().find(|slot| slot.is_none()) {
            *free = Some(spot);
        }
        Sheet { made, ..self }
    }

    /// The points the step will make, as points of the sketch.
    pub(super) fn made(self) -> Vec<SketchPointRec> {
        self.made.iter().flatten().map(|spot| SketchPointRec::drawn(spot.id, spot.at)).collect()
    }

    /// The record.
    pub(super) fn rec(self) -> &'a SketchRec {
        self.rec
    }

    /// Where a point stands: a point of the sketch, or a point the dimension's own step will make.
    pub(super) fn at(self, point: Id<SketchPointRec>) -> Option<Point2> {
        let made = self.made.iter().flatten().find(|spot| spot.id == point).map(|spot| spot.at);
        made.or_else(|| self.rec.point_at(point))
    }

    /// The straight of an axis of the sheet: from the anchor at (0, 0) to the guide of the axis.
    pub(super) fn axis(self, axis: SheetAxis) -> Straight {
        let frame = &self.rec.frame;
        let end = match axis {
            SheetAxis::X => frame.x_guide,
            SheetAxis::Y => frame.y_guide,
        };
        Straight { line: LinePoints { start: frame.anchor, end }, of: StraightOf::Axis }
    }

    /// What a curve of the sketch is to a dimension or a constraint.
    pub(super) fn curve(self, id: Id<EntityRec>) -> Option<Held> {
        let entity = self.rec.entities.get(id)?;
        Some(match &entity.kind {
            EntityKind::Line(line) => Held::Straight(Straight { line: *line, of: StraightOf::Drawn }),
            EntityKind::Arc(arc) => {
                let qymcad_curve2::Curve::Round(round) = self.rec.curve(entity)? else { return None };
                Held::Round(Round { centre: arc.centre, radius: round.radius, shape: RoundShape::Arc(*arc) })
            }
            EntityKind::Circle { centre, radius } => {
                Held::Round(Round { centre: *centre, radius: radius.mm, shape: RoundShape::Circle })
            }
            EntityKind::Ellipse { frame, span, values: _ } => Held::Oval(Oval { frame: *frame, span: *span }),
            EntityKind::Spline { nodes: _, ends: _ } => Held::Spline(id),
        })
    }

    /// What a value of a slot is to a dimension or a constraint; `None` for a value that is nothing of the sheet.
    pub(super) fn held(self, value: &SlotValue) -> Option<Held> {
        match value {
            SlotValue::Item(picked) => match picked.item {
                // a guide of the frame selected is the axis of the sheet it runs through: the arrow selects an axis
                // as its guide ([`qymcad_pick::Hit::picked_on`])
                ItemRef::Record(AnyId::SketchPoint(point)) if point == self.rec.frame.x_guide => {
                    Some(Held::Straight(self.axis(SheetAxis::X)))
                }
                ItemRef::Record(AnyId::SketchPoint(point)) if point == self.rec.frame.y_guide => {
                    Some(Held::Straight(self.axis(SheetAxis::Y)))
                }
                ItemRef::Record(AnyId::SketchPoint(point)) => Some(Held::Point(point)),
                ItemRef::Record(AnyId::Entity(curve)) => self.curve(curve),
                ItemRef::Record(_) | ItemRef::Body(_) => None,
            },
            // A curve clicked for a slot of one comes with the place on it the click stood at; to a dimension or a
            // constraint it is the curve.
            SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Curve { curve, at: _ }), .. }) => self.curve(*curve),
            SlotValue::Sheet(point) => Some(match point.on {
                Some(SketchHit::Axis(axis)) => Held::Straight(self.axis(axis)),
                Some(SketchHit::Midpoint { line, at }) => match self.curve(line) {
                    Some(Held::Straight(straight)) => Held::Middle(straight.line),
                    Some(_) | None => Held::Spot(at),
                },
                Some(
                    SketchHit::Point(_)
                    | SketchHit::Curve { .. }
                    | SketchHit::Quadrant { .. }
                    | SketchHit::Crossing { .. }
                    | SketchHit::GridNode { .. }
                    | SketchHit::OnEdge { .. }
                    | SketchHit::Text(_)
                    | SketchHit::Note(_)
                    | SketchHit::Dimension(_)
                    | SketchHit::Badge(_)
                    | SketchHit::Handle { .. }
                    | SketchHit::SizeCaption(_),
                )
                | None => Held::Spot(point.at),
            }),
            SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => None,
        }
    }

    /// What every value of a slot list is, in the order picked; `None` when one of them is nothing of the sheet.
    pub(super) fn all_held(self, values: &[SlotValue]) -> Option<Vec<Held>> {
        values.iter().map(|value| self.held(value)).collect()
    }

    /// The dimension of the sketch that holds the size of the round curve about `centre`, when one does.
    pub(super) fn size_dimension(self, centre: Id<SketchPointRec>) -> Option<Id<ConstraintRec>> {
        round_dimensions(self.rec, centre).next().map(|held| held.constraint)
    }

    /// The dimension that drives the size of the round curve about `centre`, when one does: a reference size holds
    /// nothing.
    pub(super) fn driving_size(self, centre: Id<SketchPointRec>) -> Option<Id<ConstraintRec>> {
        round_dimensions(self.rec, centre).find(|held| held.mode == DimMode::Driving).map(|held| held.constraint)
    }

    /// Whether a point is held where it stands by something of its own: a point of the sketch's frame, or a point
    /// pinned by a fix.
    pub(super) fn pinned(self, point: Id<SketchPointRec>) -> bool {
        crate::common::pinned(self.rec, point)
    }

    /// Whether the sketch holds a constraint of exactly this kind already.
    pub(super) fn holds_kind(self, kind: &ConstraintKind) -> bool {
        self.rec.constraints.iter().any(|c| c.kind == *kind)
    }

    /// The points of the ellipse whose frame is `frame`: its centre, the ends of its axes, the ends of its span.
    pub(super) fn ellipse_points(self, frame: EllipseFrame) -> Vec<Id<SketchPointRec>> {
        self.rec
            .entities
            .iter()
            .find(|e| matches!(&e.kind, EntityKind::Ellipse { frame: held, .. } if *held == frame))
            .map(|e| e.kind.points())
            .unwrap_or_default()
    }
}

/// The body edge a value of a slot names, as a projection or a dimension on an edge takes it; `None` for anything
/// else.
pub(super) fn edge_of(value: &SlotValue) -> Option<EdgeRef> {
    let SlotValue::Item(item) = value else { return None };
    item.sub.filter(|sub| sub.kind() == TopoKind::Edge).map(edge_ref)
}

/// The body face a value of a slot names, as a projection of its outline takes it; `None` for anything else.
pub(super) fn face_of(value: &SlotValue) -> Option<FaceRef> {
    let SlotValue::Item(item) = value else { return None };
    let sub = item.sub.filter(|sub| sub.kind() == TopoKind::Face)?;
    Some(FaceRef {
        body: sub.body(),
        face: qymcad_doc::TopoRef::picks(vec![qymcad_doc::Picked { name: sub.name(), seen: None }]),
    })
}

/// Whether a value of a slot is a line picked at its middle.
pub(super) fn at_middle(value: &SlotValue) -> bool {
    matches!(value, SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Midpoint { .. }), .. }))
}

/// A note on the plate: something to know, nothing gone wrong - the one door of the sketch's words of information.
pub(super) use crate::common::told as note;
