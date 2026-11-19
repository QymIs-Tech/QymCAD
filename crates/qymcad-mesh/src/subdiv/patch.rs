//! A cage turned into bicubic Bezier patches, the form the kernel takes a smooth shell in.
//!
//! A regular face of a quadrilateral cage is exactly a bicubic patch: when its four corners are of valence four and
//! none lies on a border, the limit surface over the face coincides with the uniform bicubic B-spline patch of the
//! sixteen points around it. Not approximates, coincides; it is a property of the scheme. The patch is then written
//! in Bezier form, the same sixteen points under other weights.
//!
//! A point of valence other than four stays so however far the cage is subdivided, and the faces at it have no
//! exact patch. Each step keeps their number and quadruples the regular faces, so their share falls fourfold per
//! step; the faces left are counted and returned, not swept aside.

use qymcad_math::{Point3, Relative, Vec3};

use super::{Cage, CageRefusal, Topology};
use crate::mesh::VertexIndex;
use crate::topology::Side;
use qymcad_value::real;

/// A bicubic Bezier patch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BezierPatch {
    /// The control net, `net[row][column]`: a grid of four by four points is the patch's own shape, so it is kept as
    /// the grid it is.
    pub net: [[Point3; 4]; 4],
}

/// A point of a patch's parameter square, both in [0, 1].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatchParameter {
    /// Along the rows of the net.
    pub u: f64,
    /// Along the columns of the net.
    pub v: f64,
}

/// The patches of a cage, and a count of the faces that had none.
#[derive(Clone, Debug, PartialEq)]
pub struct PatchSet {
    /// The patches of the regular faces.
    pub patches: Vec<BezierPatch>,
    /// The faces at an extraordinary point or a border, which have no exact patch.
    pub irregular: usize,
    /// Their share of all faces: the price of what is left out, said aloud.
    pub irregular_share: Relative,
}

/// The cubic Bernstein weights at `t`.
fn bernstein(t: f64) -> [f64; 4] {
    let s = 1.0 - t;
    [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]
}

/// One row of a uniform cubic B-spline as one row of a Bezier: the segment over `p0..p3` is the Bezier curve over
/// `(p0 + 4 p1 + p2) / 6`, `(2 p1 + p2) / 3`, `(p1 + 2 p2) / 3`, `(p1 + 4 p2 + p3) / 6`. An identity, not an
/// approximation.
fn row_to_bezier(row: [Point3; 4]) -> [Point3; 4] {
    let [p0, p1, p2, p3] = row.map(Point3::to_vec);
    [
        Point3::from_vec((p0 + p1 * 4.0 + p2) * (1.0 / 6.0)),
        Point3::from_vec((p1 * 2.0 + p2) * (1.0 / 3.0)),
        Point3::from_vec((p1 + p2 * 2.0) * (1.0 / 3.0)),
        Point3::from_vec((p1 + p2 * 4.0 + p3) * (1.0 / 6.0)),
    ]
}

impl BezierPatch {
    /// The patch of a four by four uniform B-spline net: rows first, then columns.
    #[must_use]
    pub fn from_bspline(net: &[[Point3; 4]; 4]) -> BezierPatch {
        let rows = net.map(row_to_bezier);
        let columns: [[Point3; 4]; 4] = core::array::from_fn(|j| row_to_bezier(rows.map(|row| row[j])));
        BezierPatch { net: core::array::from_fn(|i| core::array::from_fn(|j| columns[j][i])) }
    }

    /// The point of the patch at `at`.
    #[must_use]
    pub fn eval(&self, at: PatchParameter) -> Point3 {
        let along_rows = bernstein(at.u);
        let along_columns = bernstein(at.v);
        let mut sum = Vec3::ZERO;
        for (row, wu) in self.net.iter().zip(along_rows) {
            for (point, wv) in row.iter().zip(along_columns) {
                sum += point.to_vec() * (wu * wv);
            }
        }
        Point3::from_vec(sum)
    }
}

/// The two points beyond one side of a face, in the face across it: part of the next ring of the net.
struct Wing {
    /// The neighbour of the side's first end.
    first: VertexIndex,
    /// The neighbour of the side's second end.
    second: VertexIndex,
}

impl Cage {
    /// The patches of the cage after `refine` subdivision steps (at least one: patches exist only on
    /// quadrilaterals). Two or three steps make sense: each cuts fourfold the share of faces with no patch.
    ///
    /// # Errors
    ///
    /// As [`Cage::subdivide`].
    pub fn to_bezier_patches(&self, refine: usize) -> Result<PatchSet, CageRefusal> {
        let cage = self.subdivided(refine.max(1))?;
        let topology = cage.topology();
        let mut patches = Vec::new();
        let mut irregular = 0;
        for face in 0..cage.faces.len() {
            match cage.patch_of_face(&topology, face) {
                Some(patch) => patches.push(patch),
                None => irregular += 1,
            }
        }
        let total = cage.faces.len();
        let share = if total == 0 { 0.0 } else { real(irregular) / real(total) };
        Ok(PatchSet { patches, irregular, irregular_share: Relative::of(share) })
    }

    /// The face other than `except` at the side, when it is a quadrilateral.
    fn face_across(&self, t: &Topology, side: Side, except: usize) -> Option<usize> {
        t.edge_faces.get(&side.key())?.iter().copied().find(|&f| f != except && self.faces[f].corners.len() == 4)
    }

    /// The corner of quadrilateral `f` opposite point `v`.
    fn opposite_in(&self, f: usize, v: VertexIndex) -> Option<VertexIndex> {
        let corners = &self.faces[f].corners;
        let k = corners.iter().position(|&c| c == v)?;
        (corners.len() == 4).then(|| corners[(k + 2) % 4])
    }

    /// The wing of quadrilateral `f` across `side`: the corners next to the side's two ends within that face, the
    /// next ring of the net. Taking the opposite corners instead built a net whose patch corners drifted 0.1 mm
    /// from the limit: too little to see, enough for the kernel to fail to stitch neighbouring patches.
    fn wing(&self, f: usize, side: Side) -> Option<Wing> {
        let corners = &self.faces[f].corners;
        if corners.len() != 4 {
            return None;
        }
        let beside = |v: VertexIndex, not: VertexIndex| {
            let k = corners.iter().position(|&c| c == v)?;
            [corners[(k + 1) % 4], corners[(k + 3) % 4]].into_iter().find(|&c| c != not)
        };
        Some(Wing { first: beside(side.from, side.to)?, second: beside(side.to, side.from)? })
    }

    /// The corner of the net beyond point `v`: the corner opposite `v` in its one face not yet met.
    fn diagonal(&self, t: &Topology, v: VertexIndex, known: &[usize]) -> Option<VertexIndex> {
        let f = t.point_faces[v.slot()]
            .iter()
            .copied()
            .find(|f| !known.contains(f) && self.faces[*f].corners.len() == 4)?;
        self.opposite_in(f, v)
    }

    /// The patch over `face`, when it is regular. The face sits in the middle of the net, the ring around it comes
    /// from the faces across its sides, and the net's four corners from the faces touching its corners only.
    fn patch_of_face(&self, topology: &Topology, face: usize) -> Option<BezierPatch> {
        let corners = <[VertexIndex; 4]>::try_from(self.faces.get(face)?.corners.as_slice()).ok()?;
        if corners.iter().any(|v| topology.point_edges[v.slot()].len() != 4) {
            return None;
        }
        let [first, second, third, fourth] = corners;
        let first_side = Side { from: first, to: second };
        let second_side = Side { from: second, to: third };
        let third_side = Side { from: third, to: fourth };
        let fourth_side = Side { from: fourth, to: first };
        let over_first = self.face_across(topology, first_side, face)?;
        let over_second = self.face_across(topology, second_side, face)?;
        let over_third = self.face_across(topology, third_side, face)?;
        let over_fourth = self.face_across(topology, fourth_side, face)?;
        let up = self.wing(over_first, first_side)?;
        let right = self.wing(over_second, second_side)?;
        let down = self.wing(over_third, third_side)?;
        let left = self.wing(over_fourth, fourth_side)?;
        let beyond_first = self.diagonal(topology, first, &[face, over_first, over_fourth])?;
        let beyond_second = self.diagonal(topology, second, &[face, over_first, over_second])?;
        let beyond_third = self.diagonal(topology, third, &[face, over_second, over_third])?;
        let beyond_fourth = self.diagonal(topology, fourth, &[face, over_third, over_fourth])?;
        let net = [
            [beyond_first, left.second, left.first, beyond_fourth],
            [up.first, first, fourth, down.second],
            [up.second, second, third, down.first],
            [beyond_second, right.first, right.second, beyond_third],
        ]
        .map(|row| row.map(|v| self.point(v)));
        Some(BezierPatch::from_bspline(&net))
    }
}
