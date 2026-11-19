//! What a step of a sketch carried and whether its constraints held it: the points a move or a turn asked to carry,
//! where it asked them to go, and the judge of the document after the step. The one job owned here: tell a step that
//! went from one its constraints held, as the released sketch told it after its move and its turn.

use qymcad_doc::{DocView, Id, SketchPointRec, SketchRec};
use qymcad_math::{Point2, tol};
use qymcad_notice::Notice;

/// The share of what was asked under which a step counts as held.
const HELD_SHARE: f64 = 0.1;

/// The least distance, in millimetres, that counts as a step at all, however short the step asked (released: a
/// hundredth of a millimetre).
const HELD_LEAST_MM: f64 = 0.01;

/// Words said in place of what a step came to when its constraints held what it carried.
#[derive(Clone, Debug, PartialEq)]
pub struct SaidHeld {
    /// What the step carried and where to.
    pub carried: Carried,
    /// The words.
    pub said: Notice,
}

/// The points of a sketch a step carries, each from where it stands to where the step asks it to go.
#[derive(Clone, Debug, PartialEq)]
pub struct Carried {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The points.
    pub points: Vec<CarriedPoint>,
    /// How the step is judged held.
    pub judged: HeldBy,
}

/// A point carried by a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarriedPoint {
    /// The point.
    pub point: Id<SketchPointRec>,
    /// Where it stands before the step.
    pub from: Point2,
    /// Where the step asks it to go.
    pub to: Point2,
}

/// How a step is judged held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldBy {
    /// By the middle of the points: held when it went less than a tenth of the way asked.
    Middle,
    /// By each point: held when the points stand, on the mean, further than a tenth of the way asked from where they
    /// were asked to go.
    EachPoint,
}

impl Carried {
    /// Whether the step held: what it carried stands, in `doc` after the step, short of where it was asked to go by
    /// more than a tenth of the way and at least a hundredth of a millimetre. A step that asked no way, or whose
    /// points are gone, is not held.
    #[must_use]
    pub fn held(&self, doc: &DocView<'_>) -> bool {
        let Some(sketch) = doc.sketch(self.sketch) else { return false };
        let now: Option<Vec<Point2>> = self.points.iter().map(|p| sketch.point_at(p.point)).collect();
        let Some(now) = now else { return false };
        let bar = |asked: f64| (asked * HELD_SHARE).max(HELD_LEAST_MM);
        match self.judged {
            HeldBy::Middle => {
                let from: Vec<Point2> = self.points.iter().map(|p| p.from).collect();
                let to: Vec<Point2> = self.points.iter().map(|p| p.to).collect();
                let (Some(from), Some(to), Some(now)) = (middle(&from), middle(&to), middle(&now)) else {
                    return false;
                };
                let asked = from.distance(to);
                asked > tol::SAME_POINT.mm && from.distance(now) < bar(asked)
            }
            HeldBy::EachPoint => {
                let asked = mean(self.points.iter().map(|p| p.from.distance(p.to)));
                let off = mean(self.points.iter().zip(&now).map(|(p, now)| now.distance(p.to)));
                match (asked, off) {
                    (Some(asked), Some(off)) => asked > tol::SAME_POINT.mm && off > bar(asked),
                    _ => false,
                }
            }
        }
    }
}

/// The mean of some numbers; none of none.
fn mean(numbers: impl Iterator<Item = f64>) -> Option<f64> {
    let all: Vec<f64> = numbers.collect();
    if all.is_empty() {
        return None;
    }
    let count = qymcad_value::real(all.len());
    Some(all.iter().sum::<f64>() / count)
}

/// The middle of some points; none of none.
fn middle(points: &[Point2]) -> Option<Point2> {
    Some(Point2 { x: mean(points.iter().map(|p| p.x))?, y: mean(points.iter().map(|p| p.y))? })
}
