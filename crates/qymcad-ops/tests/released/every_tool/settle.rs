//! The settle of the whole sketch every tool is held to, and the work of each tool kept until it is measured.

use qymcad_doc::{Id, SketchRec};
use qymcad_math::Point2;
use qymcad_math::work::WorkDone;
use qymcad_ops::{CircleBy, Shape, Spot};

use super::size::Size;
use crate::bench::Bench;

/// The work of a tool on a sketch, held to the settle of the sketch once every tool ran.
pub(super) struct Measured {
    pub(super) label: String,
    pub(super) did: WorkDone,
    pub(super) size: Size,
}

/// The work of one settle of the whole of `sketch`: a circle drawn far from everything, undone, the last of two, on a
/// session that settles from nothing ([`qymcad_session::Session::settle_from_nothing`]) - the settle that keeps
/// patches a circle drawn into its problem and solves its part alone, a step of a few records.
pub(super) fn settle_of(bench: &mut Bench, sketch: Id<SketchRec>) -> WorkDone {
    let far = Point2 { x: -5_000.0, y: -5_000.0 };
    let rim = Point2 { x: -4_990.0, y: -5_000.0 };
    let mut last = WorkDone::default();
    for _ in 0..2 {
        last = crate::bench::work_of(|| {
            let _circle = bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(far), rim }));
        });
        bench.undo_steps(1);
    }
    last
}
