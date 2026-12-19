//! THE ARROWS ON THE FACES OF A BOX: where an arrow that drives a size stands on a box and which way it points, in the
//! axes the box is told in, and the handle that stands there in the world. The one job owned here: that place, for the
//! stock of a setup and the boxes of a clamp alike.

use qymcad_math::{Placement, Point3, Span3, Unit3};
use qymcad_tool::{HandleItem, HandleKey, HandlePlace, HandleRate};

/// How far in from its edge an arrow on the top stands, a share of the depth or the width: a quarter, clear of what
/// stands at the middle of the top (the zero of a setup, the bolt of a strap).
const TOP_IN: f64 = 0.25;

/// A face of a box an arrow stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BoxFace {
    /// The middle of the face toward +X.
    Right,
    /// The middle of the face toward +Y.
    Back,
    /// The top, a quarter in from an edge.
    Top(TopIn),
    /// The middle of the bottom, pointing down.
    Bottom,
}

/// From which edge an arrow on the top stands a quarter in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TopIn {
    /// From the front (-Y), over the middle across.
    Front,
    /// From the back (+Y), over the middle across.
    Back,
    /// From the left (-X), over the middle along.
    Left,
}

/// Where an arrow stands on a box and which way it points, in the axes of the box.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ArrowOnBox {
    /// Where.
    pub(crate) at: Point3,
    /// Which way.
    pub(crate) dir: Unit3,
}

/// THE ARROW STANDING ON THE FACE `face` OF THE BOX `block`, pointing out of it.
pub(crate) fn arrow_at(face: BoxFace, block: Span3) -> ArrowOnBox {
    let middle = block.centre();
    match face {
        BoxFace::Right => ArrowOnBox { at: Point3 { x: block.max.x, ..middle }, dir: Unit3::X },
        BoxFace::Back => ArrowOnBox { at: Point3 { y: block.max.y, ..middle }, dir: Unit3::Y },
        BoxFace::Top(from) => {
            let at = match from {
                TopIn::Front => Point3 { y: block.min.y + (block.max.y - block.min.y) * TOP_IN, ..middle },
                TopIn::Back => Point3 { y: block.max.y - (block.max.y - block.min.y) * TOP_IN, ..middle },
                TopIn::Left => Point3 { x: block.min.x + (block.max.x - block.min.x) * TOP_IN, ..middle },
            };
            ArrowOnBox { at: Point3 { z: block.max.z, ..at }, dir: Unit3::Z }
        }
        BoxFace::Bottom => ArrowOnBox { at: Point3 { z: block.min.z, ..middle }, dir: Unit3::Z.reversed() },
    }
}

/// THE HANDLE `handle` OF THE ARROW `arrow` IN THE WORLD, the box standing in it by `frame`; a drag of it moves its
/// size by `rate`.
pub(crate) fn arrow_handle(handle: &HandleKey, arrow: ArrowOnBox, frame: Placement, rate: HandleRate) -> HandlePlace {
    HandlePlace {
        handle: handle.clone(),
        at: frame.point(arrow.at),
        dir: frame.rotation.apply_unit(arrow.dir),
        rate,
        item: HandleItem::Whole,
    }
}
