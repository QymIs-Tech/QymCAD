//! The subdivision cage: a coarse polyhedron turned into a smooth surface by Catmull-Clark, its limit points, and its
//! regular faces as exact bicubic Bezier patches the kernel builds a smooth shell from ([`Cage::to_bezier_patches`]).
//!
//! The points of a coarse cage are what a person drags and the smooth surface is what is seen; a cage forgives where
//! editing spline poles directly makes smoothness across patch seams a matter of hand work.
//!
//! # The Catmull-Clark rules
//!
//! One step turns every n-gon into n quadrilaterals:
//!
//! - the face point is the mean of the face's corners;
//! - the edge point is the mean of the edge's two ends and the two face points beside it; at a border, the edge's
//!   middle;
//! - a vertex moves to `(F + 2 R + (n - 3) P) / n`: `F` the mean of the face points around it, `R` the mean of the
//!   middles of its edges, `n` its valence.
//!
//! A border vertex moves as a point of a cubic curve along the border, `(A + 6 P + B) / 8`: without that rule an
//! open cage pulls toward its centre on every step.

mod patch;

pub use patch::{BezierPatch, PatchParameter, PatchSet};

use std::collections::BTreeMap;

use qymcad_math::{Box3, Length, Point3, Vec2, Vec3};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::mesh::VertexIndex;
use crate::topology::{EdgeKey, Side};
use qymcad_value::real;

/// A face of a cage: its corners, counter-clockwise seen from outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CageFace {
    /// The corners; three or more.
    pub corners: Vec<VertexIndex>,
}

/// A cage: points and polygonal faces over them. Triangles and n-gons are taken: the first step makes every face a
/// quadrilateral. Made only by [`Cage::new`] and the shapes beside it, so every corner is in range.
#[derive(Clone, Debug, PartialEq)]
pub struct Cage {
    points: Vec<Point3>,
    faces: Vec<CageFace>,
}

/// A flat grid cage in the XY plane, centred on the origin: an open cage with a border.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CageGrid {
    /// Faces along X; at least one.
    pub columns: usize,
    /// Faces along Y; at least one.
    pub rows: usize,
    /// The size along X and Y.
    pub size: Vec2,
}

/// A torus cage about Z: closed, every vertex of valence four, so every face has an exact patch. The reference for
/// the conversion into patches; a cube has eight extraordinary corners and leaves holes around them by
/// construction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CageTorus {
    /// Faces around Z; at least three.
    pub around: usize,
    /// Faces around the tube; at least three.
    pub across: usize,
    /// The distance from Z to the tube's centre line.
    pub major: Length,
    /// The tube's radius.
    pub minor: Length,
}

/// Why a cage was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CageRefusal {
    /// More points than a `u32` index reaches (a cage subdivided too many times).
    TooManyPoints {
        /// The number of points.
        count: usize,
    },
    /// A point that is NaN or infinite.
    PointNotFinite {
        /// The place of the point.
        point: usize,
    },
    /// A face of fewer than three corners.
    TooFewCorners {
        /// The place of the face.
        face: usize,
        /// Its corners.
        corners: usize,
    },
    /// A face corner naming a point the cage does not have.
    CornerOutOfRange {
        /// The place of the face.
        face: usize,
        /// The point place the corner names.
        corner: u32,
        /// The number of points.
        points: usize,
    },
}

impl Said for CageRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            CageRefusal::TooManyPoints { count } => {
                Phrase::new(key!("mesh-cage-too-many-points")).with("count", Arg::count(count))
            }
            CageRefusal::PointNotFinite { point } => {
                Phrase::new(key!("mesh-cage-point-not-finite")).with("point", Arg::place(point))
            }
            CageRefusal::TooFewCorners { face, corners } => Phrase::new(key!("mesh-cage-too-few-corners"))
                .with("face", Arg::place(face))
                .with("corners", Arg::count(corners)),
            CageRefusal::CornerOutOfRange { face, corner, points } => {
                Phrase::new(key!("mesh-cage-corner-out-of-range"))
                    .with("face", Arg::place(face))
                    .with("corner", Arg::place(corner))
                    .with("points", Arg::count(points))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CageRefusal::TooManyPoints { .. }
            | CageRefusal::PointNotFinite { .. }
            | CageRefusal::TooFewCorners { .. }
            | CageRefusal::CornerOutOfRange { .. } => Tone::Error,
        }
    }
}

/// Who touches whom in a cage, computed once per question.
struct Topology {
    /// The faces at every edge.
    edge_faces: BTreeMap<EdgeKey, Vec<usize>>,
    /// The edges at every point.
    point_edges: Vec<Vec<EdgeKey>>,
    /// The faces at every point.
    point_faces: Vec<Vec<usize>>,
}

impl Topology {
    fn is_border(&self, edge: EdgeKey) -> bool {
        self.edge_faces.get(&edge).is_some_and(|faces| faces.len() == 1)
    }

    /// The border edges at point `v`.
    fn border_at(&self, v: usize) -> Vec<EdgeKey> {
        self.point_edges[v].iter().copied().filter(|e| self.is_border(*e)).collect()
    }
}

impl CageFace {
    fn sides(&self) -> impl Iterator<Item = Side> + '_ {
        self.corners.iter().zip(self.corners.iter().cycle().skip(1)).map(|(&from, &to)| Side { from, to })
    }
}

impl Cage {
    /// The cage of `points` and `faces`.
    ///
    /// # Errors
    ///
    /// A [`CageRefusal`] for too many points, a point not finite, a face of fewer than three corners or a corner out
    /// of range.
    pub fn new(points: Vec<Point3>, faces: Vec<CageFace>) -> Result<Cage, CageRefusal> {
        if u32::try_from(points.len()).is_err() {
            return Err(CageRefusal::TooManyPoints { count: points.len() });
        }
        if let Some(point) = points.iter().position(|p| !p.is_finite()) {
            return Err(CageRefusal::PointNotFinite { point });
        }
        for (face, f) in faces.iter().enumerate() {
            if f.corners.len() < 3 {
                return Err(CageRefusal::TooFewCorners { face, corners: f.corners.len() });
            }
            if let Some(corner) = f.corners.iter().find(|c| c.slot() >= points.len()) {
                return Err(CageRefusal::CornerOutOfRange { face, corner: corner.get(), points: points.len() });
            }
        }
        Ok(Cage { points, faces })
    }

    /// A cube of edge `side` about the origin: the usual starting cage.
    #[must_use]
    pub fn cube(side: Length) -> Cage {
        let h = side.mm / 2.0;
        let points = vec![
            Point3 { x: -h, y: -h, z: -h },
            Point3 { x: h, y: -h, z: -h },
            Point3 { x: h, y: h, z: -h },
            Point3 { x: -h, y: h, z: -h },
            Point3 { x: -h, y: -h, z: h },
            Point3 { x: h, y: -h, z: h },
            Point3 { x: h, y: h, z: h },
            Point3 { x: -h, y: h, z: h },
        ];
        let face = |corners: [u32; 4]| CageFace { corners: corners.map(VertexIndex::new).to_vec() };
        let faces = vec![
            face([0, 3, 2, 1]),
            face([4, 5, 6, 7]),
            face([0, 1, 5, 4]),
            face([1, 2, 6, 5]),
            face([2, 3, 7, 6]),
            face([3, 0, 4, 7]),
        ];
        Cage { points, faces }
    }

    /// A flat grid cage (see [`CageGrid`]).
    ///
    /// # Errors
    ///
    /// [`CageRefusal::TooManyPoints`] for a grid past `u32` points.
    pub fn grid(grid: CageGrid) -> Result<Cage, CageRefusal> {
        let columns = grid.columns.max(1);
        let rows = grid.rows.max(1);
        let mut points = Vec::with_capacity((columns + 1) * (rows + 1));
        for j in 0..=rows {
            for i in 0..=columns {
                points.push(Point3 {
                    x: grid.size.x * (real(i) / real(columns) - 0.5),
                    y: grid.size.y * (real(j) / real(rows) - 0.5),
                    z: 0.0,
                });
            }
        }
        let row = |j: usize| j * (columns + 1);
        let mut faces = Vec::with_capacity(columns * rows);
        for j in 0..rows {
            for i in 0..columns {
                faces.push([row(j) + i, row(j) + i + 1, row(j + 1) + i + 1, row(j + 1) + i]);
            }
        }
        Cage::of_slots(points, &faces)
    }

    /// A torus cage (see [`CageTorus`]).
    ///
    /// # Errors
    ///
    /// [`CageRefusal::TooManyPoints`] for a torus past `u32` points.
    pub fn torus(torus: CageTorus) -> Result<Cage, CageRefusal> {
        let around = torus.around.max(3);
        let across = torus.across.max(3);
        let mut points = Vec::with_capacity(around * across);
        for i in 0..around {
            let turn = core::f64::consts::TAU * real(i) / real(around);
            for j in 0..across {
                let tube = core::f64::consts::TAU * real(j) / real(across);
                let reach = torus.major.mm + torus.minor.mm * tube.cos();
                points.push(Point3 { x: reach * turn.cos(), y: reach * turn.sin(), z: torus.minor.mm * tube.sin() });
            }
        }
        let ring = |i: usize| (i % around) * across;
        let mut faces = Vec::with_capacity(around * across);
        for i in 0..around {
            for j in 0..across {
                let next = (j + 1) % across;
                faces.push([ring(i) + j, ring(i + 1) + j, ring(i + 1) + next, ring(i) + next]);
            }
        }
        Cage::of_slots(points, &faces)
    }

    /// The cage of quadrilaterals given by point places.
    fn of_slots(points: Vec<Point3>, faces: &[[usize; 4]]) -> Result<Cage, CageRefusal> {
        let too_many = CageRefusal::TooManyPoints { count: points.len() };
        let faces = faces
            .iter()
            .map(|f| {
                f.iter()
                    .map(|&slot| VertexIndex::of_slot(slot).ok_or(too_many))
                    .collect::<Result<Vec<VertexIndex>, CageRefusal>>()
                    .map(|corners| CageFace { corners })
            })
            .collect::<Result<Vec<CageFace>, CageRefusal>>()?;
        Cage::new(points, faces)
    }

    /// The points.
    #[must_use]
    pub fn points(&self) -> &[Point3] {
        &self.points
    }

    /// The faces.
    #[must_use]
    pub fn faces(&self) -> &[CageFace] {
        &self.faces
    }

    fn topology(&self) -> Topology {
        let mut edge_faces: BTreeMap<EdgeKey, Vec<usize>> = BTreeMap::new();
        let mut point_edges: Vec<Vec<EdgeKey>> = vec![Vec::new(); self.points.len()];
        let mut point_faces: Vec<Vec<usize>> = vec![Vec::new(); self.points.len()];
        for (place, face) in self.faces.iter().enumerate() {
            for side in face.sides() {
                let key = side.key();
                let at = edge_faces.entry(key).or_default();
                if !at.contains(&place) {
                    at.push(place);
                }
                for end in [side.from, side.to] {
                    if !point_edges[end.slot()].contains(&key) {
                        point_edges[end.slot()].push(key);
                    }
                }
                if !point_faces[side.from.slot()].contains(&place) {
                    point_faces[side.from.slot()].push(place);
                }
            }
        }
        Topology { edge_faces, point_edges, point_faces }
    }

    /// True when every edge has exactly two faces; an open cage is a piece of surface with a border.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.topology().edge_faces.values().all(|faces| faces.len() == 2)
    }

    /// The number of edges at point `v`; zero for a point the cage does not have.
    #[must_use]
    pub fn valence(&self, v: VertexIndex) -> usize {
        self.topology().point_edges.get(v.slot()).map_or(0, Vec::len)
    }

    fn point(&self, v: VertexIndex) -> Point3 {
        self.points[v.slot()]
    }

    fn face_point(&self, face: &CageFace) -> Point3 {
        let sum = face.corners.iter().fold(Vec3::ZERO, |sum, &c| sum + self.point(c).to_vec());
        Point3::from_vec(sum * (1.0 / real(face.corners.len())))
    }

    /// One subdivision step (see the module).
    ///
    /// # Errors
    ///
    /// [`CageRefusal::TooManyPoints`] when the new cage would have more points than a `u32` index reaches.
    pub fn subdivide(&self) -> Result<Cage, CageRefusal> {
        let topology = self.topology();
        let mut points: Vec<Point3> = (0..self.points.len()).map(|v| self.moved_point(&topology, v)).collect();
        let face_at: Vec<usize> = self
            .faces
            .iter()
            .map(|f| {
                points.push(self.face_point(f));
                points.len() - 1
            })
            .collect();
        let mut edge_at: BTreeMap<EdgeKey, usize> = BTreeMap::new();
        for (key, faces) in &topology.edge_faces {
            let middle = self.point(key.low).lerp(self.point(key.high), 0.5);
            let point = match faces[..] {
                [one, two] => {
                    let sides = self.face_point(&self.faces[one]).to_vec() + self.face_point(&self.faces[two]).to_vec();
                    Point3::from_vec((middle.to_vec() * 2.0 + sides) * 0.25)
                }
                _ => middle,
            };
            edge_at.insert(*key, points.len());
            points.push(point);
        }
        let too_many = CageRefusal::TooManyPoints { count: points.len() };
        let index = |slot: usize| VertexIndex::of_slot(slot).ok_or(too_many);
        let mut faces = Vec::with_capacity(self.faces.iter().map(|f| f.corners.len()).sum());
        for (place, face) in self.faces.iter().enumerate() {
            let n = face.corners.len();
            for (k, &v) in face.corners.iter().enumerate() {
                let prev = face.corners[(k + n - 1) % n];
                let next = face.corners[(k + 1) % n];
                // Every side of a face has its edge point: the edges are the faces' sides.
                let before = edge_at[&Side { from: prev, to: v }.key()];
                let after = edge_at[&Side { from: v, to: next }.key()];
                faces.push(CageFace { corners: vec![index(face_at[place])?, index(before)?, v, index(after)?] });
            }
        }
        Cage::new(points, faces)
    }

    /// Where an old point moves in one step.
    fn moved_point(&self, topology: &Topology, v: usize) -> Point3 {
        let p = self.points[v];
        let border = topology.border_at(v);
        if !border.is_empty() {
            // A border point moves as a point of a cubic curve along the border; a corner of the border stays.
            return match border[..] {
                [one, two] => {
                    let ends = self.point(one.other_slot(v)).to_vec() + self.point(two.other_slot(v)).to_vec();
                    Point3::from_vec((ends + p.to_vec() * 6.0) * (1.0 / 8.0))
                }
                _ => p,
            };
        }
        let edges = &topology.point_edges[v];
        let n = real(edges.len());
        if edges.len() < 3 {
            return p;
        }
        let faces = &topology.point_faces[v];
        let face_sum = faces.iter().fold(Vec3::ZERO, |sum, &f| sum + self.face_point(&self.faces[f]).to_vec());
        let face_mean = face_sum * (1.0 / real(faces.len()));
        let edge_sum =
            edges.iter().fold(Vec3::ZERO, |sum, e| sum + self.point(e.low).lerp(self.point(e.high), 0.5).to_vec());
        let edge_mean = edge_sum * (1.0 / n);
        Point3::from_vec((face_mean + edge_mean * 2.0 + p.to_vec() * (n - 3.0)) * (1.0 / n))
    }

    /// `steps` subdivision steps in a row.
    ///
    /// # Errors
    ///
    /// As [`Cage::subdivide`].
    pub fn subdivided(&self, steps: usize) -> Result<Cage, CageRefusal> {
        let mut cage = self.clone();
        for _ in 0..steps {
            cage = cage.subdivide()?;
        }
        Ok(cage)
    }

    /// Where every point of the cage ends up after endless steps: the Halstead mask `(n^2 V + 4 sum E + sum F) /
    /// (n (n + 5))` over the cage stepped once, `E` the neighbours across edges and `F` the corners opposite in the
    /// quadrilaterals around, `n` the valence. At a border, the limit of the cubic curve, `(A + 4 P + B) / 6`.
    ///
    /// The mask takes the neighbouring points and the opposite corners, not the edge middles and face centres: those
    /// gave 0.75 h for a cube corner instead of 0.5 h, 2.17 mm off on a cage of side 10 against seven steps. The one
    /// step first is not for accuracy (the limit does not depend on it, measured 9e-16) but because an opposite
    /// corner exists only in a quadrilateral. A cage node snapped to a face has to lie on the surface exactly, or the
    /// anchor is off by an amount no number of steps reduces.
    ///
    /// # Errors
    ///
    /// As [`Cage::subdivide`].
    pub fn limit_points(&self) -> Result<Vec<Point3>, CageRefusal> {
        // The old points keep their places in the stepped cage, which is what this rests on.
        let stepped = self.subdivide()?;
        let topology = stepped.topology();
        Ok((0..self.points.len()).map(|v| stepped.limit_of(&topology, v)).collect())
    }

    fn limit_of(&self, topology: &Topology, v: usize) -> Point3 {
        let p = self.points[v];
        let border = topology.border_at(v);
        if !border.is_empty() {
            return match border[..] {
                [one, two] => {
                    let ends = self.point(one.other_slot(v)).to_vec() + self.point(two.other_slot(v)).to_vec();
                    Point3::from_vec((ends + p.to_vec() * 4.0) * (1.0 / 6.0))
                }
                _ => p,
            };
        }
        let edges = &topology.point_edges[v];
        if edges.len() < 3 {
            return p;
        }
        let n = real(edges.len());
        let across = edges.iter().fold(Vec3::ZERO, |sum, e| sum + self.point(e.other_slot(v)).to_vec());
        let opposite = topology.point_faces[v].iter().fold(Vec3::ZERO, |sum, &f| {
            let corners = &self.faces[f].corners;
            let k = corners.iter().position(|c| c.slot() == v).unwrap_or(0);
            sum + self.point(corners[(k + 2) % corners.len()]).to_vec()
        });
        Point3::from_vec((p.to_vec() * (n * n) + across * 4.0 + opposite) * (1.0 / (n * (n + 5.0))))
    }

    /// The box of the points.
    #[must_use]
    pub fn bounds(&self) -> Box3 {
        Box3::of_points(self.points.iter().copied())
    }

    /// The volume of a closed cage by the divergence theorem, faces fanned from their first corner: positive for a
    /// cage wound counter-clockwise seen from outside. Meaningless for an open cage, computed as if its holes were
    /// closed.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.faces
            .iter()
            .flat_map(|f| {
                let first = self.point(f.corners[0]).to_vec();
                f.corners.windows(2).skip(1).map(move |pair| {
                    let second = self.point(pair[0]).to_vec();
                    let third = self.point(pair[1]).to_vec();
                    first.dot(second.cross(third)) / 6.0
                })
            })
            .sum()
    }
}

impl EdgeKey {
    /// The end of the edge that is not the point at place `v`.
    fn other_slot(self, v: usize) -> VertexIndex {
        if self.low.slot() == v { self.high } else { self.low }
    }
}
