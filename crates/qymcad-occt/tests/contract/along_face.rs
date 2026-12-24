//! AN EXTRUSION ALONG A FACE KEEPS THE ONE LAYER OF IT THE SKETCH SEES: of a face that comes round behind itself only
//! the sheet nearest the sketch, on a solid and on a sheet body alike; a region that misses the face refuses the whole;
//! the walls of the layer keep their names when its depth changes.

use std::collections::BTreeSet;

use qymcad_kernel_port::{
    BodyKey, Combine, FaceOn, FaceSet, Intent, LoftAsk, LoftResult, LoftWalls, NameId, PlacedWire, PrismAsk,
    PrismReach, Profiles, RefusalReason, SurfaceKind, Work,
};
use qymcad_math::{Angle, Frame3, Length, Placement, Point2, Point3, Span2, Vec3};

use super::fixture::{Ask, Kernel, Lands, Within, block_at, lying_roll, near, on_table, rectangle};

/// The body the face is read on.
const BASE: u64 = 1;
/// The body it is cut from before.
const WHOLE: u64 = 2;
/// The body the layer lands as.
const OUT: u64 = 10;
/// The radius of the lying cylinder of [`lying_roll`], its axis at the height 10.
const RADIUS: f64 = 5.0;

/// The layer `depth` deep along the face `face` of the body held as [`BASE`], within `profiles`, landed as [`OUT`].
fn layer(k: &mut Kernel, face: NameId, reach: Layer) -> Result<(), RefusalReason> {
    let face = FaceOn { body: BodyKey::from_bits(BASE), face };
    let along = PrismReach::AlongFace { face, carry: Placement::IDENTITY, depth: Length::mm(reach.depth) };
    let ask = PrismAsk { profiles: reach.profiles, reach: along, combine: Combine::NewBody };
    k.apply(Ask::new_body(OUT, Work::Prism(ask))).map(|_| ()).map_err(|refused| refused.reason)
}

/// The regions of a layer and its depth.
struct Layer {
    profiles: Profiles,
    depth: f64,
}

/// The name of the round of the body held as [`BASE`].
fn round(k: &Kernel) -> NameId {
    let found = k.faces(BASE).into_iter().find(|face| face.kind == SurfaceKind::Cylinder);
    found.map(|face| face.name).expect("the round")
}

/// The volume of the layer 1 deep under a round of [`RADIUS`] over a strip 2 long and `half` to each side of its axis.
fn under_the_round(half: f64) -> f64 {
    // the integral of sqrt(r^2 - x^2) from 0 to `half`
    let area = |r: f64| f64::midpoint(half * (r * r - half * half).sqrt(), r * r * (half / r).asin());
    4.0 * (area(RADIUS) - area(RADIUS - 1.0))
}

#[test]
fn of_three_quarters_of_a_round_one_layer_is_kept_whichever_quarter_is_gone() {
    let mut faults = Vec::new();
    for corner in [
        Point3 { x: 0.0, y: -20.0, z: 10.0 },
        Point3 { x: -10.0, y: -20.0, z: 10.0 },
        Point3 { x: 0.0, y: -20.0, z: 0.0 },
        Point3 { x: -10.0, y: -20.0, z: 0.0 },
    ] {
        let mut k = Kernel::new();
        k.apply(Ask::new_body(WHOLE, lying_roll(Placement::IDENTITY))).expect("the lying cylinder");
        let quarter = block_at(Vec3 { x: 10.0, y: 40.0, z: 10.0 }, corner, Combine::Cut);
        k.apply(Ask::on(Lands { body: BASE, from: WHOLE }, quarter, Intent::RemovesVolumeInside)).expect("a quarter");
        let strip = on_table(rectangle(Span2 { min: Point2 { x: -3.0, y: -1.0 }, max: Point2 { x: 3.0, y: 1.0 } }));
        let face = round(&k);
        let told = layer(&mut k, face, Layer { profiles: strip, depth: 1.0 });
        let expected = under_the_round(3.0);
        if told.is_err() || !near(k.volume(OUT), Within { expected, tolerance: 1e-2 }) {
            let made = told.is_ok().then(|| k.volume(OUT));
            faults.push(format!("the quarter at {corner:?} gone: {told:?}, {made:?} mm^3, wanted {expected:.3}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The solid with one smooth wall drawn in at its middle: circles of 10 at z = 0, 6 at z = 10 and 10 at z = 20.
fn waisted() -> Work {
    let section = |height: f64, radius: f64| PlacedWire {
        plane: Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: height }, ..Frame3::WORLD },
        wire: qymcad_curve2::wire::encode_curves(&[qymcad_curve2::Curve::Round(qymcad_curve2::Arc2 {
            centre: Point2 { x: 0.0, y: 0.0 },
            radius,
            start: Angle::ZERO,
            sweep: qymcad_curve2::Sweep::Whole,
        })]),
    };
    Work::Loft(LoftAsk {
        sections: vec![section(0.0, 10.0), section(10.0, 6.0), section(20.0, 10.0)],
        walls: LoftWalls::Smooth,
        result: LoftResult::Solid { combine: Combine::NewBody },
        path: None,
    })
}

#[test]
fn of_a_wall_that_hangs_over_itself_the_part_nearest_the_sketch_is_kept() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(BASE, waisted())).expect("the loft");
    let wall = k.faces(BASE).into_iter().find(|f| f.normal.get().z.abs() < 0.9).map(|f| f.name).expect("the wall");
    let over = rectangle(Span2 { min: Point2 { x: 7.5, y: -0.5 }, max: Point2 { x: 8.5, y: 0.5 } });
    layer(&mut k, wall, Layer { profiles: on_table(over), depth: 0.5 }).expect("the layer");
    let highest = k.faces(OUT).iter().map(|face| face.at.z).fold(f64::NEG_INFINITY, f64::max);
    let volume = k.volume(OUT);
    assert!(volume > 0.4, "nothing of the wall is kept: {volume} mm^3");
    assert!(highest < 10.0, "the part hanging over is taken with the one under it: a face at the height {highest}");
}

#[test]
fn along_a_sheet_the_layer_of_its_near_side_alone_is_kept() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(WHOLE, lying_roll(Placement::IDENTITY))).expect("the lying cylinder");
    let side = k.faces(WHOLE).into_iter().find(|face| face.kind == SurfaceKind::Cylinder).expect("the round").name;
    let copied = Work::CopyFaces(FaceSet { faces: vec![side] });
    k.apply(Ask::on(Lands { body: BASE, from: WHOLE }, copied, Intent::ChangesFaces)).expect("the sheet");
    let strip = on_table(rectangle(Span2 { min: Point2 { x: -3.0, y: -1.0 }, max: Point2 { x: 3.0, y: 1.0 } }));
    let face = round(&k);
    layer(&mut k, face, Layer { profiles: strip, depth: 1.0 }).expect("the layer along the sheet");
    let expected = under_the_round(3.0);
    let volume = k.volume(OUT);
    assert!(near(volume, Within { expected, tolerance: 1e-2 }), "{volume} mm^3 along the sheet, wanted {expected}");
}

#[test]
fn a_region_that_misses_the_face_refuses_the_layer_whole() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(BASE, lying_roll(Placement::IDENTITY))).expect("the lying cylinder");
    let mut two = on_table(rectangle(Span2 { min: Point2 { x: -1.0, y: -1.0 }, max: Point2 { x: 1.0, y: 1.0 } }));
    two.regions.push(rectangle(Span2 { min: Point2 { x: 20.0, y: -1.0 }, max: Point2 { x: 22.0, y: 1.0 } }));
    let face = round(&k);
    let told = layer(&mut k, face, Layer { profiles: two, depth: 1.0 });
    assert_eq!(told, Err(RefusalReason::NothingInCommon));
}

#[test]
fn the_faces_of_a_layer_keep_their_names_when_its_depth_changes() {
    let named = |depth: f64| {
        let mut k = Kernel::new();
        k.apply(Ask::new_body(BASE, lying_roll(Placement::IDENTITY))).expect("the lying cylinder");
        let strip = on_table(rectangle(Span2 { min: Point2 { x: -3.0, y: -1.0 }, max: Point2 { x: 3.0, y: 1.0 } }));
        let face = round(&k);
        layer(&mut k, face, Layer { profiles: strip, depth }).expect("the layer");
        let names = k.faces(OUT).into_iter().map(|face| format!("{:?}", k.face_name(face.name)));
        names.collect::<BTreeSet<_>>()
    };
    let shallow = named(0.5);
    assert_eq!(shallow.len(), 6, "GUARD: a layer of six faces, each named apart: {shallow:#?}");
    assert_eq!(shallow, named(1.5), "the faces are named otherwise at another depth");
}
