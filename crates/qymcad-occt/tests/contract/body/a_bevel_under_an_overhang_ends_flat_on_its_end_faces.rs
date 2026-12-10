//! A BEVEL UNDER AN OVERHANG ENDS FLAT ON ITS END FACES: a plate 34 x 2 x 10 (x -17..17, y -1..1, z 0..10) with a box
//! 9 x 2 x 2 on its top (x -10..-1, y 0..2, z 10..12) overhanging its side y = 1 by 1; the concave edge under the
//! overhang (y 1, z 10, x -10..-1) bevelled by two legs, one on the underside of the box, one down the side of the
//! plate. Whatever rounds the upright edges of that side of the plate, the bevel is the triangle of its legs swept the
//! 9 of the edge: the body gains 9 x d1 x d2 / 2 exactly, and no face of a free surface stands at its ends - they lie
//! in the end faces of the box. Reported behaviour: once the upright edges of the plate were rounded, the chamfer of
//! that edge rounded its ends, and failed at most sizes.

use qymcad_kernel_port::{
    BlendOverflow, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, Combine, EdgeChoice, FilletAsk, FilletCorner,
    FilletPartial, FilletRadius, FilletSection, Intent, NameId, ReferenceFace, SurfaceKind, Work,
};
use qymcad_math::{Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The plate.
const PLATE: u64 = 1;
/// The plate with the box.
const RIDGE: u64 = 2;
/// The ridge with the upright edges of the side y = 1 rounded.
const ROUNDED: u64 = 3;
/// The bevel.
const OUT: u64 = 4;
/// The middle of the edge under the overhang.
const UNDER: Point3 = Point3 { x: -5.5, y: 1.0, z: 10.0 };
/// The middles of the upright edges of the side y = 1 of the plate.
const UPRIGHT: [Point3; 2] = [Point3 { x: 17.0, y: 1.0, z: 5.0 }, Point3 { x: -17.0, y: 1.0, z: 5.0 }];
/// The length of the edge under the overhang.
const SPAN: f64 = 9.0;
/// How near the volume gained stands to the triangle swept, mm^3.
const WITHIN: f64 = 1e-6;

/// Which upright edges of the side y = 1 are rounded first.
#[derive(Clone, Copy, Debug)]
enum Rounded {
    /// None.
    Neither,
    /// The one at x = 17, far from the overhang.
    One,
    /// Both.
    Both,
}

/// A rounding of the side y = 1 before the bevel.
#[derive(Clone, Copy, Debug)]
struct Rounding {
    which: Rounded,
    radius: f64,
}

/// The legs of a bevel: on the first face of the edge and on the second.
#[derive(Clone, Copy, Debug)]
struct Legs {
    first: f64,
    second: f64,
}

/// Which way the first leg lies.
#[derive(Clone, Copy, Debug)]
enum Turn {
    /// As the side asked names it.
    AsAsked,
    /// On the other face.
    Turned,
}

/// The ridge, its upright edges of the side y = 1 rounded by `radius` as `rounded` says; the body it lands as.
fn ridge(k: &mut Kernel, rounding: Rounding) -> u64 {
    let plate = block_at(Vec3 { x: 34.0, y: 2.0, z: 10.0 }, Point3 { x: -17.0, y: -1.0, z: 0.0 }, Combine::NewBody);
    k.apply(Ask::new_body(PLATE, plate)).expect("the plate");
    let block = block_at(Vec3 { x: 9.0, y: 2.0, z: 2.0 }, Point3 { x: -10.0, y: 0.0, z: 10.0 }, Combine::Add);
    k.apply(Ask::on(Lands { body: RIDGE, from: PLATE }, block, Intent::AddsVolume)).expect("the box");
    let upright: &[Point3] = match rounding.which {
        Rounded::Neither => return RIDGE,
        Rounded::One => &UPRIGHT[..1],
        Rounded::Both => &UPRIGHT,
    };
    let edges: Vec<NameId> = upright.iter().map(|at| k.edge(RIDGE, *at)).collect();
    let fillet = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: FilletPartial::Whole,
        overflow: BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges },
        radius: FilletRadius::Constant { radius: Length::mm(rounding.radius) },
        chain: ChainReach::Tangent,
        corner: FilletCorner::Ball,
        section: FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: ROUNDED, from: RIDGE }, fillet, Intent::ChangesFaces)).expect("the rounding");
    ROUNDED
}

/// THE BEVEL OF THE EDGE UNDER THE OVERHANG IS THE TRIANGLE OF ITS LEGS, ENDED FLAT: a table over the roundings of the
/// side y = 1 (none, the far upright edge, both; R 0.5 and 1.5), legs of every slope that fit both faces (0.4 / 0.9,
/// 0.6 / 0.4, 0.2 / 0.95, 0.9 / 0.3) and both ways the first leg lies. Each bevel is built, gains 9 x d1 x d2 / 2, and
/// leaves no face of a free surface.
#[test]
fn a_bevel_under_an_overhang_is_the_triangle_of_its_legs_ended_flat_whatever_rounds_the_plate() {
    let round = |which, radius| Rounding { which, radius };
    let roundings =
        [round(Rounded::Neither, 0.0), round(Rounded::One, 0.5), round(Rounded::Both, 0.5), round(Rounded::Both, 1.5)];
    let leg = |first, second| Legs { first, second };
    let legs = [leg(0.4, 0.9), leg(0.6, 0.4), leg(0.2, 0.95), leg(0.9, 0.3)];
    let mut faults = Vec::new();
    let mut ran = 0_usize;
    for rounding in roundings {
        for Legs { first, second } in legs {
            for turn in [Turn::AsAsked, Turn::Turned] {
                let mut k = Kernel::new();
                let from = ridge(&mut k, rounding);
                let before = k.volume(from);
                let edge = k.edge(from, UNDER);
                let work = Work::Chamfer(ChamferAsk {
                    overflow: BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    size: ChamferSize::TwoLegs {
                        first: Length::mm(first),
                        second: Length::mm(second),
                        from: ReferenceFace::FirstSide,
                    },
                    sets: Vec::new(),
                    turned: match turn {
                        Turn::AsAsked => Vec::new(),
                        Turn::Turned => vec![edge],
                    },
                    chain: ChainReach::Asked,
                    corner: ChamferCorner::Flat,
                    partial: FilletPartial::Whole,
                    spans: Vec::new(),
                });
                ran += 1;
                let case = format!("{rounding:?}, legs {first} / {second}, {turn:?}");
                if let Err(refused) = k.apply(Ask::on(Lands { body: OUT, from }, work, Intent::ChangesFaces)) {
                    faults.push(format!("{case}: refused {:?}", refused.reason));
                    continue;
                }
                let gained = k.volume(OUT) - before;
                let want = SPAN * first * second / 2.0;
                if (gained - want).abs() > WITHIN {
                    faults.push(format!("{case}: gained {gained}, not {want}"));
                }
                let free = k.faces(OUT).iter().filter(|f| f.kind == SurfaceKind::Free).count();
                if free != 0 {
                    faults.push(format!("{case}: {free} faces of a free surface"));
                }
            }
        }
    }
    assert_eq!(ran, 32, "GUARD: every case ran");
    assert!(faults.is_empty(), "{faults:#?}");
}
