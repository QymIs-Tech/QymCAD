//! THE ANSWERS OF THE PARTS OF A KEPT LAYOUT, each by the part and with everything it was worked out from. A part
//! ([`super::KeptLayout`]) is worked out again only when something its answer reads differs from what its remembered
//! answer was worked out from: which points it holds in which order and which of them are fixed, where they stand and
//! its radii and their centres, bit for bit, its constraints and their values, what the solve asks of it (left as it
//! stands, solved, solved with the pointer leading a point of it and where the pointer is), the steps, the hold of
//! sizes and the size of the whole sketch the thresholds scale with. The answer is a function of these alone, so the
//! remembered one is the one the solve gives, bit for bit, whatever split of the sketch the part stands in.
//!
//! The frames of a drag solve one sketch twice a frame, and only the part of the point dragged moves: on the sketch of
//! 566 curves of the case example every part was laid out and its residual read in each of the two solves, the dragged
//! part alone changing. An answer the clock cut or did not begin is not remembered, and none is taken while the clock is out: what
//! the steps make is remembered, not what the time allowed.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_math::Point2;

use super::parts::{Accepted, Part};
use super::run::{PartAnswer, Scale};
use super::{ConstraintKey, Fixedness, KeyedConstraint, PartOutcome, PointKey, SizeHold};

/// THE REMEMBERED ANSWER OF EACH PART, by what the part is told by - its first point, else its first constraint - not
/// by its place in a split: a constraint laid or taken out makes a split of another shape, and every part it does not
/// touch keeps its answer, so a constraint laid among 4 096 separate rectangles works the part it ties, not the 4 096.
#[derive(Clone, Debug, Default)]
pub(crate) struct PartMemory {
    answers: BTreeMap<PartTold, Remembered>,
}

/// What a part is told by: the key of its first point, or of its first constraint for a part of none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum PartTold {
    Point(PointKey),
    Constraint(ConstraintKey),
}

impl PartTold {
    fn of(part: &Part, accepted: &Accepted<'_>) -> Option<PartTold> {
        let point = part.points.first().and_then(|i| accepted.points.get(*i)).map(|p| PartTold::Point(p.key));
        point.or_else(|| {
            part.constraints.first().and_then(|k| accepted.constraints.get(*k)).map(|c| PartTold::Constraint(c.key))
        })
    }
}

/// An answer and what it was worked out from.
#[derive(Clone, Debug)]
struct Remembered {
    from: PartInput,
    answer: PartAnswer,
}

/// What the solve asks of a part: everything besides the part itself its answer reads.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Asked {
    /// Left as it stands: a drag solves another part. Its residual reads the part alone.
    Leave,
    /// Solved.
    Solve(SolveAsked),
}

/// What the solve of a part reads besides the part.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SolveAsked {
    /// The point the pointer leads in this part, where the pointer is, and whether the point is pinned.
    pub(crate) led: Option<LedAsked>,
    /// The most steps of a run.
    pub(crate) steps: u32,
    /// The hold of sizes no constraint sets.
    pub(crate) sizes: SizeHold,
    /// The size of the whole sketch, which the thresholds of the solve scale with.
    pub(crate) scale: Scale,
}

/// The point the pointer leads and where the pointer is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LedAsked {
    pub(crate) point: PointKey,
    pub(crate) to: Point2,
}

/// Everything an answer of a part was worked out from.
#[derive(Clone, Debug)]
struct PartInput {
    asked: Asked,
    held: Vec<HeldPoint>,
    points: Vec<Point2>,
    centres: Vec<PointKey>,
    radii: Vec<f64>,
    constraints: Vec<KeyedConstraint>,
}

/// A point a part holds: its key and whether it is fixed.
#[derive(Clone, Copy, Debug)]
struct HeldPoint {
    key: PointKey,
    fixed: Fixedness,
}

/// A part of the problem a solve runs on: the part, what the accept took of the problem, and what the solve asks.
#[derive(Clone, Copy)]
pub(crate) struct PartAsked<'a> {
    pub(crate) part: &'a Part,
    pub(crate) accepted: &'a Accepted<'a>,
    pub(crate) asked: Asked,
}

impl PartMemory {
    /// The remembered answer of the part, where it was worked out from what the part and the solve hold now.
    pub(crate) fn answer(&self, asking: PartAsked<'_>) -> Option<&PartAnswer> {
        let remembered = self.answers.get(&PartTold::of(asking.part, asking.accepted)?)?;
        remembered.from.holds(asking).then_some(&remembered.answer)
    }

    /// Remembers `answer` of the part, worked out from what the part and the solve hold now. An answer the clock cut
    /// or did not begin is not remembered, and the answer remembered before for the part is let go.
    pub(crate) fn remember(&mut self, asking: PartAsked<'_>, answer: PartAnswer) {
        let Some(told) = PartTold::of(asking.part, asking.accepted) else { return };
        match answer.outcome {
            PartOutcome::Cut | PartOutcome::NotBegun => {
                let _gone = self.answers.remove(&told);
            }
            PartOutcome::Solved | PartOutcome::NotSolved | PartOutcome::Untouched | PartOutcome::Failed { .. } => {
                let _was = self.answers.insert(told, Remembered { from: PartInput::of(asking), answer });
            }
        }
    }

    /// Lets go the answers of the parts no part of `parts` is told by: those of a split made before, gone from the
    /// sketch since, so the memory holds no more answers than the sketch has parts.
    pub(crate) fn keep_only(&mut self, parts: &[Part], accepted: &Accepted<'_>) {
        let told: BTreeSet<PartTold> = parts.iter().filter_map(|part| PartTold::of(part, accepted)).collect();
        self.answers.retain(|key, _| told.contains(key));
    }
}

impl PartInput {
    fn of(asking: PartAsked<'_>) -> PartInput {
        let PartAsked { part, accepted, asked, .. } = asking;
        PartInput {
            asked,
            held: part
                .points
                .iter()
                .filter_map(|i| accepted.points.get(*i))
                .map(|p| HeldPoint { key: p.key, fixed: p.fixed })
                .collect(),
            points: part.points.iter().filter_map(|i| accepted.points.get(*i)).map(|p| p.at).collect(),
            centres: part.radii.iter().filter_map(|j| accepted.radii.get(*j)).map(|r| r.centre).collect(),
            radii: part.radii.iter().filter_map(|j| accepted.radii.get(*j)).map(|r| r.value.mm).collect(),
            constraints: part
                .constraints
                .iter()
                .filter_map(|k| accepted.constraints.get(*k))
                .map(|c| (*c).clone())
                .collect(),
        }
    }

    /// Whether the part and the solve hold now what this was worked out from: numbers by their bits.
    fn holds(&self, asking: PartAsked<'_>) -> bool {
        let PartAsked { part, accepted, asked, .. } = asking;
        let told =
            part.points.len() == self.held.len()
                && part.points.iter().zip(&self.held).all(|(i, held)| {
                    accepted.points.get(*i).is_some_and(|p| p.key == held.key && p.fixed == held.fixed)
                })
                && part.radii.len() == self.centres.len()
                && part
                    .radii
                    .iter()
                    .zip(&self.centres)
                    .all(|(j, centre)| accepted.radii.get(*j).is_some_and(|r| r.centre == *centre));
        let points = part.points.len() == self.points.len()
            && part
                .points
                .iter()
                .zip(&self.points)
                .all(|(i, was)| accepted.points.get(*i).is_some_and(|p| same_point(Pair { was: *was, now: p.at })));
        let radii = part.radii.len() == self.radii.len()
            && part
                .radii
                .iter()
                .zip(&self.radii)
                .all(|(j, was)| accepted.radii.get(*j).is_some_and(|r| r.value.mm.to_bits() == was.to_bits()));
        let constraints = part.constraints.len() == self.constraints.len()
            && part
                .constraints
                .iter()
                .zip(&self.constraints)
                .all(|(k, was)| accepted.constraints.get(*k).is_some_and(|c| *c == was));
        told && points && radii && constraints && self.asked.is(asked)
    }
}

impl Asked {
    /// Whether `now` asks what this asked, numbers by their bits.
    fn is(self, now: Asked) -> bool {
        match (self, now) {
            (Asked::Leave, Asked::Leave) => true,
            (Asked::Solve(was), Asked::Solve(now)) => {
                let led = match (was.led, now.led) {
                    (None, None) => true,
                    (Some(a), Some(b)) => a.point == b.point && same_point(Pair { was: a.to, now: b.to }),
                    (Some(_), None) | (None, Some(_)) => false,
                };
                led && was.steps == now.steps
                    && was.sizes == now.sizes
                    && was.scale.span.to_bits() == now.scale.span.to_bits()
                    && was.scale.extent.to_bits() == now.scale.extent.to_bits()
            }
            (Asked::Leave, Asked::Solve(_)) | (Asked::Solve(_), Asked::Leave) => false,
        }
    }
}

/// A point an answer was worked out from and the point that stands there now.
#[derive(Clone, Copy)]
struct Pair {
    was: Point2,
    now: Point2,
}

/// Whether the two points of `pair` are one, by the bits of their coordinates.
fn same_point(pair: Pair) -> bool {
    let Pair { was, now } = pair;
    was.x.to_bits() == now.x.to_bits() && was.y.to_bits() == now.y.to_bits()
}
