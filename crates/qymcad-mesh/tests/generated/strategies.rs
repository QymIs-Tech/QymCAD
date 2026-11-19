//! The generators of the mesh's inputs: closed tubes about Z of any radii, height and number of sides, and rigid
//! placements that put them anywhere within a metre, turned any way.

use core::f64::consts::{PI, TAU};

use proptest::prelude::{Just, Strategy, prop_oneof};
use proptest::test_runner::Config;
use qymcad_math::{Affine3, AxisLine, Placement, Point3, Rotation3, Unit3, Vec3};
use qymcad_mesh::{Mesh, Triangle, TriangleIndex};

/// The configuration of a property: `usual` cases on an ordinary run, or the run's `PROPTEST_CASES`.
pub(crate) fn config(usual: u32) -> Config {
    let cases = std::env::var("PROPTEST_CASES").ok().and_then(|text| text.parse().ok()).unwrap_or(usual);
    Config { cases, ..Config::default() }
}

/// A closed tube about Z from z = 0 to its height, wound outward, with what it is made of.
#[derive(Clone, Debug)]
pub(crate) struct Tube {
    /// The radius of the outer wall's corners.
    pub(crate) outer: f64,
    /// The radius of the inner wall's corners.
    pub(crate) inner: f64,
    /// The height.
    pub(crate) height: f64,
    /// The sides of each wall.
    pub(crate) sides: u32,
}

impl Tube {
    /// The area of the ring of the tube's cross-section: the outer polygon less the inner, each a regular polygon of
    /// [`Tube::sides`] corners on its circle.
    pub(crate) fn ring_area(&self) -> f64 {
        let polygon = |r: f64| 0.5 * f64::from(self.sides) * r * r * (TAU / f64::from(self.sides)).sin();
        polygon(self.outer) - polygon(self.inner)
    }

    /// The mesh: the outer wall's triangles are places `0 .. 2 sides`, the inner wall's the next `2 sides`, then the
    /// two ends'.
    pub(crate) fn mesh(&self) -> Mesh {
        let n = self.sides;
        let mut verts = Vec::new();
        for level in [(self.outer, 0.0), (self.outer, self.height), (self.inner, 0.0), (self.inner, self.height)] {
            for k in 0..n {
                let turn = TAU * f64::from(k) / f64::from(n);
                verts.push(Point3 { x: level.0 * turn.cos(), y: level.0 * turn.sin(), z: level.1 });
            }
        }
        let ring = |level: u32| move |k: u32| level * n + k % n;
        let (ob, ot, ib, it) = (ring(0), ring(1), ring(2), ring(3));
        let mut tris: Vec<[u32; 3]> = Vec::new();
        for k in 0..n {
            tris.push([ob(k), ob(k + 1), ot(k + 1)]);
            tris.push([ob(k), ot(k + 1), ot(k)]);
        }
        for k in 0..n {
            tris.push([ib(k), it(k + 1), ib(k + 1)]);
            tris.push([ib(k), it(k), it(k + 1)]);
        }
        for k in 0..n {
            tris.push([ot(k), ot(k + 1), it(k + 1)]);
            tris.push([ot(k), it(k + 1), it(k)]);
            tris.push([ob(k), ib(k + 1), ob(k + 1)]);
            tris.push([ob(k), ib(k), ib(k + 1)]);
        }
        Mesh::new(verts, tris.into_iter().map(Triangle::from).collect()).expect("a tube")
    }

    /// The triangles of the outer wall.
    pub(crate) fn outer_wall(&self) -> Vec<TriangleIndex> {
        (0..2 * self.sides).map(TriangleIndex::new).collect()
    }

    /// The triangles of the inner wall.
    pub(crate) fn inner_wall(&self) -> Vec<TriangleIndex> {
        (2 * self.sides..4 * self.sides).map(TriangleIndex::new).collect()
    }
}

/// A tube: radii from a tenth of a millimetre to half a metre, the inner a share of the outer, the height a fifth of
/// the outer radius to twenty times it, 8 to 96 sides. The height is bound to the radius because the mesh welds and
/// stitches within a share of its size (a millionth of the diagonal, ten of them for a section): a hole of 0.01 mm
/// in a tube 413 mm tall stands under that reach and is not resolved, as the weld means.
pub(crate) fn tube() -> impl Strategy<Value = Tube> {
    (prop_oneof![0.1..1.0_f64, 1.0..500.0_f64], 0.1..0.9_f64, 0.2..20.0_f64, 8_u32..=96).prop_map(|t| Tube {
        outer: t.0,
        inner: t.0 * t.1,
        height: t.0 * t.2,
        sides: t.3,
    })
}

/// A direction anywhere on the sphere.
pub(crate) fn direction() -> impl Strategy<Value = Unit3> {
    (-1.0..1.0_f64, -1.0..1.0_f64, -1.0..1.0_f64)
        .prop_filter_map("a direction of some length", |c| Vec3 { x: c.0, y: c.1, z: c.2 }.unit())
}

/// A rigid placement: any turn, a shift within a metre; the identity among them.
pub(crate) fn placement() -> impl Strategy<Value = Placement> {
    let any = (direction(), 0.0..PI, -1000.0..1000.0_f64, -1000.0..1000.0_f64, -1000.0..1000.0_f64).prop_map(|p| {
        Placement { rotation: Rotation3::of_vector(p.0.get() * p.1), shift: Vec3 { x: p.2, y: p.3, z: p.4 } }
    });
    prop_oneof![4 => any, 1 => Just(Placement::IDENTITY)]
}

/// The tube's mesh placed.
pub(crate) fn placed(tube: &Tube, at: Placement) -> Mesh {
    tube.mesh().transformed(Affine3::from(at)).expect("a tube placed within a metre")
}

/// The tube's axis placed, its origin at height `z` of the tube.
pub(crate) fn axis_at(at: Placement, z: f64) -> AxisLine {
    AxisLine { origin: at.point(Point3 { x: 0.0, y: 0.0, z }), direction: at.rotation.apply_unit(Unit3::Z) }
}
