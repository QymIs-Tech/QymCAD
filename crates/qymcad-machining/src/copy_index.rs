//! The triangles of a copy found by where they stand, not by a walk over all of them: those near a place, the farthest
//! corner along a way, the outline seen from a side. The one job owned here: a heavy copy has its hierarchy grown once
//! by a job of the seat of derived values, so a click and a value typed read some hundreds of its triangles; a light
//! one is walked whole.

use std::any::Any;
use std::sync::Arc;

use qymcad_cam::PartCopyId;
use qymcad_kernel_port::{Drawn, Stop};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Fnv128, Frame3, Placement, Point2, Point3, Span3, Unit3, Vec2, Vec3, hull, tol};
use qymcad_mesh::{Bvh, HighestAsk, Mesh, Triangle3, TriangleIndex, Visited, span_of};
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps, LastOf};
use qymcad_phrase::{Phrase, key};
use qymcad_threads::ThreadBudget;

use crate::derived::{Seen, seen};

#[cfg(test)]
mod tests;

/// A copy of so many triangles is read by its hierarchy; a lighter one is walked whole in under a tenth of a
/// millisecond, and waits for no job.
const HEAVY_COPY: usize = 20_000;
/// What tells the index of a copy apart from another value the Machining derives under its digest.
const INDEX_TAG: &str = "machining-copy-index";

/// THE TRIANGLES OF A COPY in its own frame, found by where they stand.
#[derive(Clone, Debug)]
pub(crate) struct CopyIndex {
    mesh: Mesh,
    /// The hierarchy of the triangles; `None` for a copy walked whole.
    tree: Option<Arc<Bvh>>,
}

/// The copy an index is asked of.
#[derive(Clone, Copy)]
pub(crate) struct IndexAsk<'a> {
    /// The part it is the copy of: one index is kept for each.
    pub(crate) part: PartCopyId,
    /// What tells its shape from another.
    pub(crate) digest: u128,
    /// The copy, drawn.
    pub(crate) drawn: &'a Drawn,
}

/// A side of an outline being sought, run counter-clockwise.
#[derive(Clone, Copy)]
struct Side {
    from: Point2,
    to: Point2,
}

/// THE INDEX OF THE COPY `ask`, grown once by a job; `None` while it is being grown. A light copy has it at once, and
/// one no job indexes is walked whole.
pub(crate) fn index_seen(ask: IndexAsk<'_>, facts: &dyn DerivedFacts) -> Option<CopyIndex> {
    let mesh = ask.drawn.built.mesh();
    if mesh.triangles().len() < HEAVY_COPY {
        return Some(CopyIndex::walked(ask.drawn));
    }
    let mut hash = Fnv128::new();
    hash.bytes(INDEX_TAG.as_bytes());
    hash.bytes(&ask.digest.to_le_bytes());
    hash.bytes(&ask.drawn.strays.mm.to_le_bytes());
    let make = || -> Arc<dyn Derive> { Arc::new(IndexMade { mesh: mesh.clone(), threads: facts.threads().cloned() }) };
    let keeps = Keeps::LastOf(LastOf { name: INDEX_TAG, of: u128::from(ask.part.raw()) });
    let asked = DeriveAsk { key: hash.value(), make: &make, keeps };
    match seen::<CopyIndex>(facts, &asked, key!("cam-path-unfinished")) {
        Seen::Ready(index) => Some(index),
        Seen::Waiting => None,
        Seen::Refused(_) => Some(CopyIndex::walked(ask.drawn)),
    }
}

/// A mesh to be indexed.
struct IndexMade {
    mesh: Mesh,
    threads: Option<ThreadBudget>,
}

impl Derive for IndexMade {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let tree = Arc::new(qymcad_scene::tree_of(&self.mesh, self.threads.as_ref()));
        Ok(Arc::new(CopyIndex { mesh: self.mesh.clone(), tree: Some(tree) }))
    }
}

/// The corner of `corners` farthest along `way`.
fn farthest(corners: impl IntoIterator<Item = Point3>, way: Vec3) -> Option<Point3> {
    let along = |corner: &Point3| corner.to_vec().dot(way);
    corners.into_iter().max_by(|one, other| along(one).total_cmp(&along(other)))
}

impl CopyIndex {
    /// The copy `drawn` with no hierarchy: every question walks it whole.
    pub(crate) fn walked(drawn: &Drawn) -> CopyIndex {
        CopyIndex { mesh: drawn.built.mesh().clone(), tree: None }
    }

    /// The triangle an entry of the hierarchy is.
    fn triangle(&self, item: u32) -> Option<Triangle3> {
        self.mesh.placed(TriangleIndex::new(item))
    }

    /// Every triangle, counted as sought.
    fn whole(&self) -> impl Iterator<Item = Triangle3> + '_ {
        did(WorkKind::TriangleSought, self.mesh.triangles().len());
        self.mesh.placed_triangles()
    }

    /// EVERY TRIANGLE A BOX `near` ACCEPTS MAY HOLD handed to `visit`: those of the leaves reached, so `visit` judges
    /// each by itself; every triangle of a copy with no hierarchy.
    pub(crate) fn near(&self, near: &dyn Fn(&Span3) -> bool, visit: &mut dyn FnMut(Triangle3)) {
        let Some(tree) = &self.tree else {
            self.whole().for_each(visit);
            return;
        };
        let mut sought: usize = 0;
        tree.walk_near(near, &mut Visited::default(), &mut |item| {
            sought += 1;
            if let Some(triangle) = self.triangle(item) {
                visit(triangle);
            }
        });
        did(WorkKind::TriangleSought, sought);
    }

    /// WHETHER ONE OF THE TRIANGLES in the boxes `near` accepts `meets`: the walk ends at the first.
    pub(crate) fn any_near(&self, near: &dyn Fn(&Span3) -> bool, meets: &dyn Fn(Triangle3) -> bool) -> bool {
        let Some(tree) = &self.tree else { return self.whole().any(meets) };
        let mut sought: usize = 0;
        let ask = HighestAsk { over: 0.0, enough: 0.0 };
        let found = tree.walk_highest(
            ask,
            |span| f64::from(near(span)),
            |item, _| {
                sought += 1;
                f64::from(self.triangle(item).is_some_and(meets))
            },
        );
        did(WorkKind::TriangleSought, sought);
        found.is_some()
    }

    /// THE CORNER OF THE COPY FARTHEST ALONG `way`; `None` for a copy of no triangle.
    pub(crate) fn corner_along(&self, way: Vec3) -> Option<Point3> {
        let Some(tree) = &self.tree else {
            return farthest(self.whole().flat_map(|triangle| triangle.corners), way);
        };
        let along = |corner: Point3| corner.to_vec().dot(way);
        let mut found: Option<Point3> = None;
        let mut sought: usize = 0;
        let ask = HighestAsk { over: f64::NEG_INFINITY, enough: f64::INFINITY };
        let most = |span: &Span3| farthest(span.corners(), way).map_or(f64::NEG_INFINITY, along);
        let _height = tree.walk_highest(ask, most, |item, over| {
            sought += 1;
            let corner = self.triangle(item).and_then(|triangle| farthest(triangle.corners, way));
            match corner.filter(|corner| along(*corner) > over) {
                Some(corner) => {
                    found = Some(corner);
                    along(corner)
                }
                None => over,
            }
        });
        did(WorkKind::TriangleSought, sought);
        found
    }

    /// THE CONVEX OUTLINE OF THE COPY seen along the normal of `frame`, laid in it, counter-clockwise. By the
    /// hierarchy each side is pushed out to the farthest corner past it until none stands farther than two points of
    /// one place do: a corner of the outline costs two questions, whatever the count of the triangles.
    pub(crate) fn outline_in(&self, frame: Frame3) -> Vec<Point2> {
        if self.tree.is_none() {
            return hull(self.whole().flat_map(|triangle| triangle.corners).map(|corner| frame.project(corner)));
        }
        let farthest = |way: Vec2| {
            self.corner_along(frame.x.get() * way.x + frame.y.get() * way.y).map(|corner| frame.project(corner))
        };
        let along = Vec2 { x: 1.0, y: 0.0 };
        let up = along.left();
        let mut corners = hull([along, up, -along, -up].into_iter().filter_map(farthest));
        let next = corners.iter().cycle().skip(1);
        let mut sides: Vec<Side> = corners.iter().zip(next).map(|(from, to)| Side { from: *from, to: *to }).collect();
        while let Some(Side { from, to }) = sides.pop() {
            let Some(way) = (to - from).unit() else { continue };
            let out = -way.left().get();
            let Some(at) = farthest(out) else { continue };
            if (at - from).dot(out) > tol::SAME_POINT.mm {
                corners.push(at);
                sides.extend([Side { from, to: at }, Side { from: at, to }]);
            }
        }
        hull(corners)
    }

    /// THE BOX OF THE COPY carried by `into`; `None` for a copy of no triangle.
    pub(crate) fn box_in(&self, into: Placement) -> Option<Span3> {
        if self.tree.is_none() {
            return span_of(self.whole().flat_map(|triangle| triangle.moved(into).corners));
        }
        let back = into.rotation.inverse();
        let ways = [Unit3::X, Unit3::Y, Unit3::Z].into_iter().flat_map(|axis| {
            let way = back.apply(axis.get());
            [way, -way]
        });
        span_of(ways.filter_map(|way| self.corner_along(way)).map(|corner| into.point(corner)))
    }
}
