//! THE MIDDLE OF A LINE PICKED AT ITS MIDDLE, as each constraint reads it: a coincidence ties a point to the middle
//! itself, and with no point picked lays a point at the middle, held there by a midpoint, that lands on the other curve
//! or meets the other middle; a level or an upright picked with a point lines the point up with a point laid at the
//! middle, held there by a midpoint constraint ([`qymcad_ops::SketchOp::ReferencePoint`]), in the same step as the
//! constraint; a tangency takes the line and carries it onto the other curve by a point laid at its middle, held on
//! that curve in place of the end the tangency would hold there; any other constraint, and a level or an upright with
//! no point picked, takes the line. The one job owned here: the picks with their middles read, and the step that lays
//! the points at the middles with the constraints.

use qymcad_doc::{EntityKind, EntityRec, Id, LinePoints, PointMade, SketchPointRec};
use qymcad_ops::{
    AddConstraint, Batch, BatchStep, HeldTie, MadeIndex, MadePoint, MadeRecord, MadeTie, OnMade, OpRequest, Reference,
    ReferencePoint, SketchOp, StepDoes, StepIndex, TiePlace,
};

use super::made::place_among;
use super::shared::{Held, MadeSpot, Sheet, Straight, StraightOf, stand_in};
use super::ties::Ties;
use crate::names::ConstraintChoice;

/// A point laid at the middle of a line in the step of the constraint: its stand-in, and the line.
#[derive(Clone, Copy)]
pub(super) struct MadeMiddle {
    /// The stand-in id the constraint names it by until it is made.
    id: Id<SketchPointRec>,
    /// The line.
    line: Id<EntityRec>,
}

/// The picks with their middles read, the points the step lays at middles, and the sheet that reads them where they
/// will stand.
pub(super) struct Middles<'a> {
    /// The picks.
    pub(super) held: Vec<Held>,
    /// The points laid at middles, in the order picked.
    pub(super) made: Vec<MadeMiddle>,
    /// The sheet with the points laid read where they will stand.
    pub(super) sheet: Sheet<'a>,
    /// For a tangency of a line picked at its middle: the point at its middle, held on the other curve.
    pub(super) touch: Option<Id<SketchPointRec>>,
}

/// THE PICKS OF `choice` WITH THEIR MIDDLES READ: kept as middles for a coincidence with a point picked, else a point
/// laid at the middle; for a level or an upright picked with a point, a point of the sketch held at the middle already,
/// else a point laid there; the line otherwise.
pub(super) fn read_middles<'a>(sheet: Sheet<'a>, choice: ConstraintChoice, held: &[Held]) -> Middles<'a> {
    let with_point = held.iter().any(|h| matches!(h, Held::Point(_) | Held::Spot(_)));
    let reading = match choice {
        ConstraintChoice::Coincident if with_point => ReadAs::Middle,
        // the middle onto a line, an axis, a circle or another middle: a point of its own is laid there to be tied
        // (reported behaviour: the middle of a line could not be put on a line); the middle pinned, not the line, the
        // ends left free (reported behaviour: Fix on the middle of a line fixed both its ends)
        ConstraintChoice::Coincident | ConstraintChoice::Fix => ReadAs::Point,
        ConstraintChoice::Horizontal | ConstraintChoice::Vertical if with_point => ReadAs::Point,
        ConstraintChoice::Tangent => ReadAs::Touch,
        ConstraintChoice::Horizontal
        | ConstraintChoice::Vertical
        | ConstraintChoice::Parallel
        | ConstraintChoice::Perpendicular
        | ConstraintChoice::Equal
        | ConstraintChoice::Collinear
        | ConstraintChoice::Concentric
        | ConstraintChoice::Symmetric
        | ConstraintChoice::Midpoint => ReadAs::Line,
    };
    let mut made = Vec::new();
    let mut read = sheet;
    let mut touch = None;
    let picks = held
        .iter()
        .map(|pick| {
            let Held::Middle(of) = *pick else { return *pick };
            match reading {
                ReadAs::Middle => *pick,
                ReadAs::Line => Held::Straight(Straight { line: of, of: StraightOf::Drawn }),
                ReadAs::Point => match middle_point(sheet, of) {
                    Some(middle) => Held::Point(laid_at(middle, &mut made, &mut read)),
                    None => *pick,
                },
                ReadAs::Touch => {
                    touch = middle_point(sheet, of).map(|middle| laid_at(middle, &mut made, &mut read));
                    Held::Straight(Straight { line: of, of: StraightOf::Drawn })
                }
            }
        })
        .collect();
    Middles { held: picks, made, sheet: read, touch }
}

/// The point at a middle: the one held there, or a point laid there named by a stand-in, read where it will stand.
fn laid_at(middle: MiddlePoint, made: &mut Vec<MadeMiddle>, read: &mut Sheet<'_>) -> Id<SketchPointRec> {
    match middle {
        MiddlePoint::Held(point) => point,
        MiddlePoint::Laid(laid) => {
            let id = stand_in(made.len());
            made.push(MadeMiddle { id, line: laid.line });
            *read = read.with_made(MadeSpot { id, at: laid.at });
            id
        }
    }
}

/// What a middle picked is read as.
#[derive(Clone, Copy)]
enum ReadAs {
    /// The middle itself.
    Middle,
    /// A point at the middle.
    Point,
    /// The line.
    Line,
    /// The line, carried onto the other curve by a point at its middle.
    Touch,
}

/// The point at the middle of a line: one of the sketch held there already, or one to lay.
pub(super) enum MiddlePoint {
    /// A point the sketch holds at the middle by a midpoint constraint.
    Held(Id<SketchPointRec>),
    /// None held there: one is laid at the middle of a line.
    Laid(LaidMiddle),
}

/// A point to lay at the middle of a line: the line, and where its middle stands.
pub(super) struct LaidMiddle {
    /// The line.
    pub(super) line: Id<EntityRec>,
    /// Its middle.
    pub(super) at: qymcad_math::Point2,
}

/// The point at the middle of the line `of`; `None` where no line of the sketch runs between those points.
pub(super) fn middle_point(sheet: Sheet<'_>, of: LinePoints) -> Option<MiddlePoint> {
    let line = sheet.rec().entities.iter().find(|e| e.kind == EntityKind::Line(of))?.id;
    Some(match qymcad_ops::reference_point(sheet.rec(), Reference::Middle(line)) {
        Some(point) => MiddlePoint::Held(point),
        None => MiddlePoint::Laid(LaidMiddle { line, at: sheet.at(of.start)?.lerp(sheet.at(of.end)?, 0.5) }),
    })
}

/// A TANGENCY OF A LINE PICKED AT ITS MIDDLE: the touching alone, and the point at the middle held on the other curve,
/// in place of the end the tangency held there.
pub(super) fn touch_by_middle(laid: &mut Ties, point: Id<SketchPointRec>, picks: &[Held]) {
    let Some(on) = picks.iter().find_map(|held| super::ties::point_on(point, *held).filter(|_| !is_straight(*held)))
    else {
        return;
    };
    laid.constraints.truncate(1);
    laid.constraints.push(on);
}

/// Whether a pick is a straight.
fn is_straight(held: Held) -> bool {
    matches!(held, Held::Straight(_))
}

/// THE STEP OF CONSTRAINTS ON POINTS LAID AT MIDDLES: the points laid first, then what goes before the constraints,
/// the constraints - one naming a point laid by its stand-in laid on the point made ([`OnMade`]) - and what goes after
/// them; one undo step named as the constraint (the reference points support it).
pub(super) fn made_step(sheet: Sheet<'_>, laid: Ties, made: &[MadeMiddle]) -> OpRequest {
    let sketch = sheet.rec().id;
    let request = |op: SketchOp| BatchStep { at: None, does: StepDoes::Request(OpRequest::Sketch(op)) };
    let mut steps: Vec<BatchStep> = made
        .iter()
        .map(|m| {
            request(SketchOp::ReferencePoint(ReferencePoint {
                sketch,
                at: Reference::Middle(m.line),
                made: PointMade::Drawn,
            }))
        })
        .collect();
    steps.extend(laid.before.into_iter().map(request));
    let if_held = if laid.constraints.len() > 1 { HeldTie::LeftOut } else { HeldTie::Refused };
    for kind in laid.constraints {
        let points: Vec<MadePoint> = made
            .iter()
            .enumerate()
            .filter_map(|(index, m)| {
                Some(MadePoint {
                    place: TiePlace { index: place_among(&kind, m.id)? },
                    made: MadeRecord { step: StepIndex { index }, among: MadeIndex::FIRST },
                })
            })
            .collect();
        let add = AddConstraint { sketch, kind: kind.clone(), if_held };
        if points.is_empty() {
            steps.push(request(SketchOp::Constrain(add)));
        } else {
            let on = OnMade { tie: MadeTie::Constrain(add), points, curves: Vec::new() };
            steps.push(BatchStep { at: None, does: StepDoes::OnMade(on) });
        }
    }
    steps.extend(laid.after.into_iter().map(request));
    OpRequest::Batch(Batch { steps })
}
