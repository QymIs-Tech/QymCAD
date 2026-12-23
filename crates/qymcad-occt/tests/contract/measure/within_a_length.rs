//! A SHAPE DRAWN WITHIN A LENGTH LIES WITHIN IT: the points of every triangle of a ball, a block rounded at every edge
//! and a rod rounded at its rims, against the surface itself told by a formula and not by the kernel; what the drawing
//! says it strays is no less than what is found; a cylinder asked so keeps its wall within it; the mesh is the same
//! whatever the quality of the session; a stop is heard; a length of nothing is refused.

use proptest::prelude::*;
use qymcad_kernel_port::{
    BodyKey, ChainReach, Drawn, EdgeChoice, FilletAsk, FilletCorner, FilletPartial, FilletRadius, FilletSection,
    Fineness, GeomQuality, Intent, NeverStop, PrimitiveShape, ShapeBytes, Stop, SurfaceKind, Work,
};
use qymcad_math::{Length, Point3};

use crate::contract::fixture::{Ask, Asked, Kernel, Lands, Rod, block_work, rod_at};
use crate::contract::reasons::tag;

/// The parts a side of a triangle is cut into for the points this check looks at: 52 points a triangle, more than four
/// times those the kernel measures at.
const LATTICE: u32 = 9;

/// A body whose surface stands at one distance `round` from a simple core: a point of it is told by a formula.
#[derive(Clone, Copy, Debug)]
enum Body {
    /// A ball on the origin.
    Ball { round: f64 },
    /// A cube with a corner on the origin, every edge rounded.
    Block { side: f64, round: f64 },
    /// A rod standing on the origin, both rims rounded.
    Rod { rod: Rod, round: f64 },
}

impl Body {
    /// How far `p` stands from the surface of the body.
    fn off(self, p: Point3) -> f64 {
        match self {
            Body::Ball { round } => (p.to_vec().length() - round).abs(),
            Body::Block { side, round } => {
                let core = |at: f64| at.clamp(round, side - round);
                (p.distance(Point3 { x: core(p.x), y: core(p.y), z: core(p.z) }) - round).abs()
            }
            Body::Rod { rod, round } => {
                let out = p.x.hypot(p.y);
                let core = out.min(rod.radius - round);
                let up = p.z - p.z.clamp(round, rod.height - round);
                ((out - core).hypot(up) - round).abs()
            }
        }
    }

    /// Its bytes, as a copy of a part keeps them.
    fn saved(self) -> ShapeBytes {
        let mut k = Kernel::new();
        let round = match self {
            Body::Ball { round } => {
                let shape = PrimitiveShape::Sphere { radius: Length::mm(round) };
                let ball = Work::Primitive(qymcad_kernel_port::PrimitiveAsk {
                    shape,
                    placement: qymcad_math::Placement::IDENTITY,
                    combine: qymcad_kernel_port::Combine::NewBody,
                });
                k.apply(Ask::new_body(1, ball)).expect("the ball");
                return saved(&mut k, 1);
            }
            Body::Block { side, round } => {
                let block = block_work(side, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody);
                k.apply(Ask::new_body(1, block)).expect("the block");
                round
            }
            Body::Rod { rod, round } => {
                let rod = rod_at(rod, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody);
                k.apply(Ask::new_body(1, rod)).expect("the rod");
                round
            }
        };
        let fillet = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Every,
            radius: FilletRadius::Constant { radius: Length::mm(round) },
            chain: ChainReach::Tangent,
            corner: FilletCorner::Ball,
            section: FilletSection::Circular,
            turned: Vec::new(),
        });
        k.apply(Ask::on(Lands { body: 2, from: 1 }, fillet, Intent::ChangesFaces)).expect("the rounding");
        saved(&mut k, 2)
    }
}

/// The bytes of the body `body` of `k`.
fn saved(k: &mut Kernel, body: u64) -> ShapeBytes {
    k.session().save_bodies(&[BodyKey::from_bits(body)]).expect("saved").blobs.remove(0).shape
}

/// `shape` drawn within `within` by a session holding nothing.
fn within(shape: &ShapeBytes, within: f64) -> Drawn {
    let fineness = Fineness::Within(Length::mm(within));
    Kernel::new().session().drawn(shape, fineness, &NeverStop).expect("drawn")
}

/// The greatest of `off` over the points of the triangles of `drawn` on faces of a kind `counts` takes.
fn greatest(drawn: &Drawn, counts: impl Fn(SurfaceKind) -> bool, off: impl Fn(Point3) -> f64) -> f64 {
    let mut most: f64 = 0.0;
    for face in drawn.built.faces() {
        if !drawn.faces.surfaces().get(&face.name).copied().is_some_and(&counts) {
            continue;
        }
        let corners: Vec<Point3> = drawn.built.face_corners(&face.name).collect();
        for corner in corners.as_chunks::<3>().0 {
            for a in 0..=LATTICE {
                for b in 0..=LATTICE - a {
                    let share = |part: u32| f64::from(part) / f64::from(LATTICE);
                    let way = (corner[1] - corner[0]) * share(a) + (corner[2] - corner[0]) * share(b);
                    most = most.max(off(corner[0] + way));
                }
            }
        }
    }
    most
}

/// What is wrong with `body` drawn within `asked`.
fn wrong(body: Body, asked: f64) -> Option<String> {
    let drawn = within(&body.saved(), asked);
    let found = greatest(&drawn, |_| true, |p| body.off(p));
    let triangles = drawn.built.mesh().triangles().len();
    let said = drawn.strays.mm;
    if found > asked || said > asked || said < found {
        return Some(format!("{body:?} asked {asked}: found {found}, said {said}, {triangles} triangles"));
    }
    None
}

#[test]
fn every_point_of_a_ball_a_rounded_block_and_a_rounded_rod_lies_within_the_length_asked() {
    let mut faults = Vec::new();
    for asked in [0.02, 0.01, 0.005] {
        for body in [
            Body::Ball { round: 2.0 },
            Body::Ball { round: 20.0 },
            Body::Block { side: 40.0, round: 0.5 },
            Body::Block { side: 40.0, round: 5.0 },
            Body::Rod { rod: Rod { radius: 30.0, height: 20.0 }, round: 4.0 },
        ] {
            faults.extend(wrong(body, asked));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The view draws the same ball farther off than the length: were the length passed over, the checks here would see it.
#[test]
fn the_drawing_of_the_view_strays_past_the_length_a_finishing_asks() {
    let ball = Body::Ball { round: 20.0 };
    let drawn = Kernel::new().session().drawn(&ball.saved(), Fineness::View, &NeverStop).expect("drawn");
    let found = greatest(&drawn, |_| true, |p| ball.off(p));
    assert!(found > 0.02, "the ball of the view strays {found} mm only");
}

#[test]
fn the_wall_of_a_cylinder_lies_within_the_length_asked() {
    let mut k = Kernel::new();
    k.cylinder(1);
    let shape = saved(&mut k, 1);
    for asked in [0.02, 0.005, 0.001] {
        let drawn = within(&shape, asked);
        let found = greatest(&drawn, |kind| kind == SurfaceKind::Cylinder, |p| (p.x.hypot(p.y) - 5.0).abs());
        assert!(found > 0.0 && found <= drawn.strays.mm && drawn.strays.mm <= asked, "{asked}: {found}, {drawn:?}");
    }
}

/// A shape of flat faces strays nowhere at any length, and is laid no finer than the view lays it.
#[test]
fn a_block_asked_within_a_length_is_the_block_of_the_view() {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3::ORIGIN);
    let shape = saved(&mut k, 1);
    let view = Kernel::new().session().drawn(&shape, Fineness::View, &NeverStop).expect("drawn");
    assert_eq!(within(&shape, 0.001), view);
    assert_eq!(view.strays, Length::mm(0.0));
}

#[test]
fn one_shape_at_one_length_is_one_mesh_whatever_the_quality_of_the_session() {
    let shape = Body::Block { side: 40.0, round: 5.0 }.saved();
    let of = |quality: GeomQuality| {
        let mut k = Kernel::with_quality(quality);
        k.session().drawn(&shape, Fineness::Within(Length::mm(0.01)), &NeverStop).expect("drawn")
    };
    let draft = of(GeomQuality::Draft);
    assert_eq!(draft, of(GeomQuality::Normal));
    assert_eq!(draft, of(GeomQuality::Fine));
}

#[test]
fn a_drawing_stopped_or_asked_within_nothing_is_refused_by_its_reason() {
    let shape = Body::Ball { round: 20.0 }.saved();
    let refused = |mm: f64, stop: &dyn Stop| {
        let fineness = Fineness::Within(Length::mm(mm));
        tag(&Kernel::new().session().drawn(&shape, fineness, stop).expect_err("refused").reason)
    };
    assert_eq!(refused(0.01, &Asked), "Stopped");
    for wrong in [0.0, -0.01, f64::NAN] {
        assert_eq!(refused(wrong, &NeverStop), "NotAboveZero", "{wrong}");
    }
}

/// A body of any size a finishing meets and a length it is asked within.
fn any_body() -> impl Strategy<Value = Body> {
    prop_oneof![
        (1.0..40.0).prop_map(|round| Body::Ball { round }),
        (10.0..100.0, 0.02..0.45).prop_map(|(side, share)| Body::Block { side, round: side * share }),
        (5.0..50.0, 0.05..0.8, 4.0..60.0).prop_map(|(radius, share, height)| {
            let round = share * f64::min(radius, height / 2.0);
            Body::Rod { rod: Rod { radius, height }, round }
        }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    #[test]
    fn any_rounded_body_is_drawn_within_the_length_asked(body in any_body(), asked in 0.005..0.05) {
        let wrong = wrong(body, asked);
        prop_assert!(wrong.is_none(), "{}", wrong.unwrap_or_default());
    }
}
