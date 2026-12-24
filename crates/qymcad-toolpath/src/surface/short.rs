//! The triangles a cutter may be held up by along a short way, picked out once for all the places tried on it. The one
//! job owned here: which triangles those are.
//!
//! A cutter stands over some hundreds of triangles of a fine mesh, and the places a way is tried at stand far nearer
//! than its radius: walked for one by one, the hierarchy of the part is gone through for each to the same few leaves.

use qymcad_curve2::Segment2;
use qymcad_math::{Point2, Span2, Span3, Vec2, work};
use qymcad_mesh::Visited;

use super::Surface;
use super::form::TouchForm;
use super::touch::{Over, touch_of};
use crate::plain::Plain;

/// How far under the height known the triangles are still picked, mm: the rounding of a height on another triangle.
const PICKED_UNDER: f64 = 1e-9;

/// The triangles that may hold a form over a height anywhere along a way, the one that may hold it highest first.
#[derive(Clone, Debug)]
pub(super) struct Short {
    pub(super) picked: Vec<Picked>,
    /// The height they were picked over. A place of the way held no higher is held by a triangle not picked, or by
    /// none: where the rim of the form runs along an upright wall, the last digit tells whether the wall is under it.
    pub(super) over: f64,
}

/// A triangle picked.
#[derive(Clone, Copy, Debug)]
pub(super) struct Picked {
    /// The most it may hold the form at, anywhere on the way.
    pub(super) most: f64,
    /// Its place among those of the surface.
    pub(super) by: u32,
}

/// A way of the axis of a form, and the height under which nothing is asked of it.
#[derive(Clone, Copy, Debug)]
pub(super) struct WayOver {
    pub(super) way: Segment2,
    pub(super) over: f64,
}

/// How far aside of each other two boxes of the plane stand.
fn aside(span: &Span3, along: Span2) -> f64 {
    Vec2 {
        x: (span.min.x - along.max.x).max(along.min.x - span.max.x).max(0.0),
        y: (span.min.y - along.max.y).max(along.min.y - span.max.y).max(0.0),
    }
    .long()
}

/// The most a triangle in the box `span` may hold `form` at, its axis anywhere in `along`.
pub(super) fn most_of(form: &TouchForm, span: &Span3, along: Span2) -> f64 {
    let off = aside(span, along);
    if off > form.reach() { f64::NEG_INFINITY } else { span.max.z - form.over(off) }
}

impl Surface {
    /// THE TRIANGLES THAT MAY HOLD `form` over the height of `asked` with its axis anywhere on its way.
    pub(super) fn short(&self, form: &TouchForm, asked: WayOver) -> Short {
        let WayOver { way: Segment2 { from, to }, over } = asked;
        let along = Span2 {
            min: Point2 { x: from.x.min(to.x), y: from.y.min(to.y) },
            max: Point2 { x: from.x.max(to.x), y: from.y.max(to.y) },
        };
        let over = over - PICKED_UNDER;
        let mut picked = Vec::new();
        let near = |span: &Span3| most_of(form, span, along) > over;
        let mut visited = Visited::default();
        self.boxes.walk_near(&near, &mut visited, &mut |by| {
            let most = self.faced(by).map(|faced| most_of(form, &faced.span(), along));
            picked.extend(most.filter(|most| *most > over).map(|most| Picked { most, by }));
        });
        work::did(work::WorkKind::BoxAsked, usize::try_from(visited.nodes).unwrap_or(usize::MAX));
        picked.sort_unstable_by(|one, other| other.most.total_cmp(&one.most).then(one.by.cmp(&other.by)));
        Short { picked, over }
    }

    /// The height `form` is held at or over with its axis anywhere on `way`, told by the triangles `held`: what one
    /// triangle holds a form at is a concave function of the place, so between two places it is no lower than at the
    /// lower of them. `None` where none of them reaches both ends.
    pub(super) fn held_along(&self, form: &TouchForm, way: Segment2, held: &[u32]) -> Option<f64> {
        let at = |by: u32, at| {
            let touch = touch_of(form, self.faced(by)?, Over { at, height: f64::NEG_INFINITY });
            touch.map(|touch| touch.height)
        };
        let low = |by: &u32| Some(at(*by, way.from)?.min(at(*by, way.to)?));
        held.iter().filter_map(low).reduce(f64::max)
    }
}
