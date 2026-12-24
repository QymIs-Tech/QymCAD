//! A BLOCK WITH A POCKET AND A ROUND HOLE as a mesh file brings it: 40 x 40 x 20, a pocket of 12 x 20 down to 12, a
//! hole of radius 5 right through, every triangle with corners of its own. Each face is known with its surface, so a
//! check compares what was found with what the mesh was cut from. No triangle meets another halfway along a side.

use std::f64::consts::TAU;

use qymcad_math::{AxisLine, Point2, Point3, Unit3, Vec3};
use qymcad_mesh::{Mesh, Triangle, Triangle3};

/// The height of the block.
pub(crate) const HEIGHT: f64 = 20.0;
/// The radius of the hole.
pub(crate) const RADIUS: f64 = 5.0;
/// The place in [`block`] of the side at x = 0: a rectangle of two triangles.
pub(crate) const PLAIN_SIDE: usize = 2;
/// How many sides the hole is laid in.
const SEGMENTS: usize = 48;
/// The floor of the pocket.
const FLOOR: f64 = 12.0;
/// The middle of the hole.
const MIDDLE: Point2 = Point2 { x: 31.0, y: 20.0 };
/// The part of the top and the bottom beside the hole.
const LEFT: Rect = Rect { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 22.0, y: 40.0 } };
/// The part of the top and the bottom round the hole.
const RIGHT: Rect = Rect { min: Point2 { x: 22.0, y: 0.0 }, max: Point2 { x: 40.0, y: 40.0 } };
/// The pocket.
const POCKET: Rect = Rect { min: Point2 { x: 5.0, y: 10.0 }, max: Point2 { x: 17.0, y: 30.0 } };

const UP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const RIGHTWARD: Vec3 = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
const AWAY: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

/// The surface a face of the block lies on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Wall {
    /// A plane.
    Flat,
    /// A cylinder about this axis.
    Round(AxisLine),
}

/// A face of the block: its surface and its triangles, wound outward.
#[derive(Clone, Debug)]
pub(crate) struct CutFace {
    pub(crate) wall: Wall,
    pub(crate) triangles: Vec<Triangle3>,
}

/// The block as a mesh, and the face of [`block`] each of its triangles lies in.
pub(crate) struct Laid {
    pub(crate) mesh: Mesh,
    pub(crate) face_of: Vec<usize>,
}

/// A rectangle seen from above.
#[derive(Clone, Copy)]
struct Rect {
    min: Point2,
    max: Point2,
}

impl Rect {
    /// Its corners at the height `z`, counter-clockwise from the least.
    fn corners(self, z: f64) -> [Point3; 4] {
        let Rect { min, max } = self;
        [min, Point2 { x: max.x, y: min.y }, max, Point2 { x: min.x, y: max.y }].map(|p| Point3::at(p, z))
    }
}

/// An upright wall: the line it stands on, and its foot and its head.
#[derive(Clone, Copy)]
struct Upright {
    from: Point2,
    to: Point2,
    foot: f64,
    head: f64,
}

/// The corner `k` of the hole at the height `z`.
fn round(k: usize, z: f64) -> Point3 {
    let real = |count: usize| f64::from(u32::try_from(count).expect("a small count"));
    let turn = TAU * real(k % SEGMENTS) / real(SEGMENTS);
    Point3 { x: MIDDLE.x + RADIUS * turn.cos(), y: MIDDLE.y + RADIUS * turn.sin(), z }
}

impl CutFace {
    fn flat() -> CutFace {
        CutFace { wall: Wall::Flat, triangles: Vec::new() }
    }

    /// The triangle `corners`, wound so that it faces `out`.
    fn triangle(&mut self, corners: [Point3; 3], out: Vec3) {
        let [a, b, c] = corners;
        let turned = (b - a).cross(c - a).dot(out) < 0.0;
        self.triangles.push(Triangle3 { corners: if turned { [a, c, b] } else { corners } });
    }

    /// The quad `corners`, in turn round it.
    fn quad(&mut self, corners: [Point3; 4], out: Vec3) {
        let [a, b, c, d] = corners;
        self.triangle([a, b, c], out);
        self.triangle([a, c, d], out);
    }

    fn upright(&mut self, wall: Upright, out: Vec3) {
        let Upright { from, to, foot, head } = wall;
        self.quad([Point3::at(from, foot), Point3::at(to, foot), Point3::at(to, head), Point3::at(from, head)], out);
    }

    /// What is left of [`LEFT`] round the pocket, at the top.
    fn round_the_pocket(&mut self) {
        let outer = LEFT.corners(HEIGHT);
        let inner = POCKET.corners(HEIGHT);
        for k in 0..4 {
            let next = (k + 1) % 4;
            self.quad([outer[k], outer[next], inner[next], inner[k]], UP);
        }
    }

    /// What is left of [`RIGHT`] round the hole at the height `z`: a fan from each corner to the quarter of the hole
    /// nearest it, and a triangle from each side to the corner of the hole between two quarters.
    fn round_the_hole(&mut self, z: f64, out: Vec3) {
        let corners = RIGHT.corners(z);
        let quarter = SEGMENTS / 4;
        for q in 0..4 {
            let corner = corners[(q + 2) % 4];
            self.triangle([corners[(q + 1) % 4], corner, round(q * quarter, z)], out);
            for k in q * quarter..(q + 1) * quarter {
                self.triangle([corner, round(k, z), round(k + 1, z)], out);
            }
        }
    }
}

/// THE FACES OF THE BLOCK: eleven flat ones and the wall of the hole, 232 triangles.
pub(crate) fn block() -> Vec<CutFace> {
    let mut top = CutFace::flat();
    top.round_the_pocket();
    top.round_the_hole(HEIGHT, UP);
    let mut bottom = CutFace::flat();
    bottom.quad(LEFT.corners(0.0), -UP);
    bottom.round_the_hole(0.0, -UP);
    let mut faces = vec![top, bottom];
    for (x, out) in [(0.0, -RIGHTWARD), (40.0, RIGHTWARD)] {
        let mut side = CutFace::flat();
        side.upright(Upright { from: Point2 { x, y: 0.0 }, to: Point2 { x, y: 40.0 }, foot: 0.0, head: HEIGHT }, out);
        faces.push(side);
    }
    for (y, out) in [(0.0, -AWAY), (40.0, AWAY)] {
        let mut side = CutFace::flat();
        for rect in [LEFT, RIGHT] {
            let from = Point2 { x: rect.min.x, y };
            side.upright(Upright { from, to: Point2 { x: rect.max.x, y }, foot: 0.0, head: HEIGHT }, out);
        }
        faces.push(side);
    }
    let rim = POCKET.corners(FLOOR).map(Point3::flat);
    for (k, out) in [AWAY, -RIGHTWARD, -AWAY, RIGHTWARD].into_iter().enumerate() {
        let mut wall = CutFace::flat();
        wall.upright(Upright { from: rim[k], to: rim[(k + 1) % 4], foot: FLOOR, head: HEIGHT }, out);
        faces.push(wall);
    }
    let mut floor = CutFace::flat();
    floor.quad(POCKET.corners(FLOOR), UP);
    faces.push(floor);
    let axis = AxisLine { origin: Point3::at(MIDDLE, 0.0), direction: Unit3::Z };
    let mut hole = CutFace { wall: Wall::Round(axis), triangles: Vec::new() };
    for k in 0..SEGMENTS {
        let sides = Upright { from: round(k, 0.0).flat(), to: round(k + 1, 0.0).flat(), foot: 0.0, head: HEIGHT };
        hole.upright(sides, Point3::at(MIDDLE, 0.0) - round(k, 0.0));
    }
    faces.push(hole);
    faces
}

/// The block laid as a mesh, every `step`-th triangle in turn: 1 lays it face by face, a step with no divisor in common
/// with 232 scatters every face over the whole list.
pub(crate) fn laid(step: usize) -> Laid {
    let faces = block();
    let all: Vec<_> = faces.iter().enumerate().flat_map(|(k, f)| f.triangles.iter().map(move |t| (k, *t))).collect();
    let mut points = Vec::new();
    let mut triangles = Vec::new();
    let mut face_of = Vec::new();
    for place in 0..all.len() {
        let (face, triangle) = all[place * step % all.len()];
        let base = u32::try_from(points.len()).expect("a small count");
        points.extend(triangle.corners);
        triangles.push(Triangle::from([base, base + 1, base + 2]));
        face_of.push(face);
    }
    Laid { mesh: Mesh::new(points, triangles).expect("the mesh of the block"), face_of }
}
