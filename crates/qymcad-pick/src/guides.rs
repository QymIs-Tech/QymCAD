//! The centre lines of the circles of a sketch: the level and the upright line through the centre of every whole
//! circle, a quarter of its radius past the rim either side. The one job owned here: where they stand, for the drawing
//! (dashed and faint) and the snap alike, so a centre line is snapped to where it is drawn.

use qymcad_curve2::{Curve, Segment2, Sweep};
use qymcad_doc::{EntityRec, Id};
use qymcad_math::Point2;

use crate::SheetSketch;

/// How far a centre line runs from the centre, in radii of its circle: a quarter of the radius past the rim, as a
/// drawing marks the centre of a hole.
const CENTRE_LINE_REACH: f64 = 1.25;

/// Which of the two centre lines of a circle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CentreWay {
    /// The level one, along the X axis of the sketch.
    Level,
    /// The upright one, along the Y axis of the sketch.
    Upright,
}

/// One centre line of a whole circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CentreLine {
    /// The circle.
    pub circle: Id<EntityRec>,
    /// Which line.
    pub way: CentreWay,
    /// Where it runs, in sketch units.
    pub piece: Segment2,
}

/// THE CENTRE LINES of the whole circles `sketch` shows, two per circle, in the order of its curves. An arc has none:
/// its centre lines would cross nothing a person drew.
#[must_use]
pub fn centre_lines(sketch: &SheetSketch) -> Vec<CentreLine> {
    let mut out = Vec::new();
    for item in &sketch.curves {
        let Curve::Round(arc) = &item.curve else { continue };
        if !matches!(arc.sweep, Sweep::Whole) {
            continue;
        }
        let reach = arc.radius * CENTRE_LINE_REACH;
        let c = arc.centre;
        out.push(CentreLine {
            circle: item.id,
            way: CentreWay::Level,
            piece: Segment2 { from: Point2 { x: c.x - reach, y: c.y }, to: Point2 { x: c.x + reach, y: c.y } },
        });
        out.push(CentreLine {
            circle: item.id,
            way: CentreWay::Upright,
            piece: Segment2 { from: Point2 { x: c.x, y: c.y - reach }, to: Point2 { x: c.x, y: c.y + reach } },
        });
    }
    out
}
