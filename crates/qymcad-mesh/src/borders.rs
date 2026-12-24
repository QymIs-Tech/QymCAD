//! THE BORDERS OF THE FACES OF A BODY, chained once: what a preview is outlined by. The one job owned here: the sides
//! of a face's triangles that no other triangle of the face shares, chained into loops by the one stitching of this
//! crate ([`crate::stitch::chains`]).

use std::collections::BTreeMap;

use qymcad_math::Point3;

use crate::VertexIndex;
use crate::built::Built;
use crate::stitch::{Link, NodePair, chains};

/// A loop of the border of one face of a [`Built`] body: the points it passes, in order, ending on the point it starts
/// at.
#[derive(Clone, Debug, PartialEq)]
pub struct BorderRun {
    /// The points, in order along the loop.
    pub points: Vec<Point3>,
}

impl<T> Built<T> {
    /// THE BORDERS OF EVERY FACE: each side of a face's triangles that no other triangle of the face shares, chained
    /// into loops. Laid once when a trial lands, so a preview's outline costs one line a loop on a frame: a plate of 400
    /// square holes has some 9 600 sides of border in some 1 600 loops.
    #[must_use]
    pub fn face_borders(&self) -> Vec<BorderRun> {
        let triangles = self.mesh().triangles();
        let vertices = self.mesh().vertices();
        let mut runs = Vec::new();
        for face in self.faces() {
            // THE NODES ARE THE CORNERS OF THIS FACE ALONE: numbered over the whole body, every face set out a list for
            // every vertex, and the borders of 20 645 faces took 3.7 s of a preview
            let mut numbers: BTreeMap<VertexIndex, usize> = BTreeMap::new();
            let mut corners: Vec<VertexIndex> = Vec::new();
            let mut node = |v: VertexIndex| {
                *numbers.entry(v).or_insert_with(|| {
                    corners.push(v);
                    corners.len() - 1
                })
            };
            let mut count: BTreeMap<NodePair, usize> = BTreeMap::new();
            let mut order = Vec::new();
            for index in face.face.triangles() {
                let Some(triangle) = usize::try_from(index.get()).ok().and_then(|k| triangles.get(k)) else { continue };
                let [a, b, c] = triangle.corners;
                for [from, to] in [[a, b], [b, c], [c, a]] {
                    let link = Link { from: node(from), to: node(to) };
                    let seen = count.entry(link.pair()).or_insert(0);
                    if *seen == 0 {
                        order.push(link);
                    }
                    *seen += 1;
                }
            }
            let border: Vec<Link> = order.into_iter().filter(|l| count.get(&l.pair()) == Some(&1)).collect();
            let place = |n: &usize| {
                let corner = usize::try_from(corners.get(*n)?.get()).ok()?;
                vertices.get(corner).copied()
            };
            for chain in chains(&border, corners.len()).closed {
                let mut points: Vec<Point3> = chain.iter().filter_map(place).collect();
                if let Some(first) = points.first().copied() {
                    points.push(first);
                }
                if points.len() >= 2 {
                    runs.push(BorderRun { points });
                }
            }
        }
        runs
    }
}
