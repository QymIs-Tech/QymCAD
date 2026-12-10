//! A BEVEL BY A LEG AND AN ANGLE REACHES THE OTHER FACE BY THE ANGLE BETWEEN THE FACES: the second leg of a leg d at
//! angle a across an edge whose faces stand phi apart is d sin a / sin(phi - a), d tan a only on a right-angled edge.
//! At the width of the faces the bevel is built by the exact construction of its limit; past phi it is refused in
//! words. Reported behaviour: a bevel by a leg and an angle at the width of its face was built a hair short (1499.99994
//! of 1500 mm^3 taken off), and the second leg on an edge of 135 deg was taken as d tan a (0.7279 for 1.6186).

use qymcad_kernel_port::{ChainReach, ChamferAsk, ChamferSize, Combine, EdgeChoice, Intent, ReferenceFace, Work};
use qymcad_math::{Angle, Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The block 30 long, 10 deep and 10 high.
const BLOCK: u64 = 1;
/// The block with its top front edge bevelled 3, two edges of 135 deg beside the bevel.
const OBTUSE: u64 = 2;
/// The body bevelled.
const OUT: u64 = 3;
/// The length of the block along X.
const LENGTH: f64 = 30.0;
/// The middle of the top front edge of the block.
const TOP_FRONT: Point3 = Point3 { x: 15.0, y: 0.0, z: 10.0 };
/// The middle of the edge between the top and the first bevel of 3.
const TOP_OBTUSE: Point3 = Point3 { x: 15.0, y: 3.0, z: 10.0 };

/// The volume the bevel of `leg` at `angle` takes off the edge nearest `at` of `body`, in a kernel holding the block
/// ([`BLOCK`]) and the block with its top front edge bevelled 3 ([`OBTUSE`]); the refusal said, where refused.
fn taken(body: u64, at: Point3, bevel: Bevel) -> Result<f64, String> {
    let Bevel { leg, angle } = bevel;
    let mut k = Kernel::new();
    let block = block_at(Vec3 { x: LENGTH, y: 10.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(BLOCK, block)).expect("the block");
    let edge = k.edge(BLOCK, TOP_FRONT);
    let first = Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        size: ChamferSize::Equal { leg: Length::mm(3.0) },
        sets: Vec::new(),
        turned: Vec::new(),
        chain: ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: OBTUSE, from: BLOCK }, first, Intent::ChangesFaces)).expect("the first bevel");
    let edge = k.edge(body, at);
    let bevel = Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        size: ChamferSize::LegAndAngle {
            leg: Length::mm(leg),
            angle: Angle::degrees(angle),
            from: ReferenceFace::FirstSide,
        },
        sets: Vec::new(),
        turned: Vec::new(),
        chain: ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    });
    match k.apply(Ask::on(Lands { body: OUT, from: body }, bevel, Intent::ChangesFaces)) {
        Ok(_) => Ok(k.volume(body) - k.volume(OUT)),
        Err(refusal) => Err(format!("{:?}", refusal.reason)),
    }
}

/// The two legs of a bevel, mm: on the reference face and on the other.
#[derive(Clone, Copy, Debug)]
struct Legs {
    first: f64,
    second: f64,
}

/// The volume a bevel of `legs` takes off a straight edge of `LENGTH` whose faces meet at the interior angle `theta`
/// (degrees): the triangle of the two legs and the angle between them, along the edge.
fn prism(legs: Legs, theta: f64) -> f64 {
    LENGTH * 0.5 * legs.first * legs.second * theta.to_radians().sin()
}

/// The legs of `bevel` across faces whose normals stand `phi` apart (degrees): its leg, and the second leg
/// d sin a / sin(phi - a).
fn legs_of(bevel: Bevel, phi: f64) -> Legs {
    let Bevel { leg, angle } = bevel;
    Legs { first: leg, second: leg * angle.to_radians().sin() / (phi - angle).to_radians().sin() }
}

/// A leg and an angle, mm and degrees.
#[derive(Clone, Copy, Debug)]
struct Bevel {
    leg: f64,
    angle: f64,
}

/// ON A RIGHT-ANGLED EDGE, AT THE WIDTH OF ITS FACES: each bevel reaches the bottom of the front face or the back of
/// the top exactly, and the exact construction of the limit takes the triangle off whole, to a millionth.
#[test]
fn a_bevel_by_a_leg_and_an_angle_at_the_width_of_its_faces_takes_the_whole_triangle() {
    // the second leg d tan a: 10, 10, 5.773503, 10
    let rows = [
        Bevel { leg: 10.0, angle: 45.0 },
        Bevel { leg: 5.0, angle: 63.434_948_822_922 },
        Bevel { leg: 10.0, angle: 30.0 },
        Bevel { leg: 8.0, angle: 51.340_191_745_909_9 },
    ];
    for bevel in rows {
        let Bevel { leg, angle } = bevel;
        let want = prism(legs_of(bevel, 90.0), 90.0);
        let got = taken(BLOCK, TOP_FRONT, bevel);
        assert!(
            got.as_ref().is_ok_and(|v| (v - want).abs() < 1e-6),
            "{leg} at {angle} deg took {got:?} mm^3 off, not {want}"
        );
    }
}

/// ON AN EDGE OF 135 DEG the faces stand 45 deg apart: a leg of 2 at 20 and at 30 deg reaches 1.618577 and 3.863703 on
/// the other face, the volume of that triangle taken off to a millionth of its size; at 45 deg and past, refused.
#[test]
fn a_bevel_by_a_leg_and_an_angle_on_an_obtuse_edge_reaches_by_the_angle_between_its_faces() {
    for angle in [20.0, 30.0] {
        let bevel = Bevel { leg: 2.0, angle };
        let want = prism(legs_of(bevel, 45.0), 135.0);
        let got = taken(OBTUSE, TOP_OBTUSE, bevel);
        assert!(
            got.as_ref().is_ok_and(|v| (v - want).abs() < 1e-6 * want),
            "2 at {angle} deg on the edge of 135 deg took {got:?} mm^3 off, not {want}"
        );
    }
    for angle in [45.0, 60.0] {
        let got = taken(OBTUSE, TOP_OBTUSE, Bevel { leg: 2.0, angle });
        assert!(
            got.as_ref().is_err_and(|reason| reason.starts_with("ChamferAngleOpen")),
            "2 at {angle} deg on the edge of 135 deg came to {got:?}, not refused open"
        );
    }
}
