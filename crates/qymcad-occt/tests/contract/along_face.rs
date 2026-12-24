//! AN EXTRUSION ALONG A FACE KEEPS THE ONE LAYER OF IT THE SKETCH SEES: of a face that comes round behind itself only
//! the sheet nearest the sketch, on a solid and on a sheet body alike; a region that misses the face refuses the whole;
//! the walls of the layer keep their names when its depth changes.

use std::collections::BTreeSet;

use qymcad_kernel_port::{
    BodyKey, Combine, FaceOn, FaceSet, Intent, LayerWalls, LoftAsk, LoftResult, LoftWalls, NameId, PlacedWire,
    PrismAsk, PrismReach, Profiles, RefusalReason, SurfaceKind, Work,
};
use qymcad_math::{Angle, Frame3, Length, Placement, Point2, Point3, Rotation3, Span2, Unit3, Vec3};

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
    let along =
        PrismReach::AlongFace { face, carry: Placement::IDENTITY, depth: Length::mm(reach.depth), walls: reach.walls };
    let ask = PrismAsk { profiles: reach.profiles, reach: along, combine: Combine::NewBody };
    k.apply(Ask::new_body(OUT, Work::Prism(ask))).map(|_| ()).map_err(|refused| refused.reason)
}

/// The regions of a layer, its depth and which way its walls stand.
struct Layer {
    profiles: Profiles,
    depth: f64,
    walls: LayerWalls,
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
        let told = layer(&mut k, face, Layer { profiles: strip, depth: 1.0, walls: LayerWalls::Straight });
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
    layer(&mut k, wall, Layer { profiles: on_table(over), depth: 0.5, walls: LayerWalls::Straight })
        .expect("the layer");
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
    layer(&mut k, face, Layer { profiles: strip, depth: 1.0, walls: LayerWalls::Straight })
        .expect("the layer along the sheet");
    let expected = under_the_round(3.0);
    let volume = k.volume(OUT);
    assert!(near(volume, Within { expected, tolerance: 1e-2 }), "{volume} mm^3 along the sheet, wanted {expected}");
}

/// Both ways the walls of a layer stand.
const WALLS: [LayerWalls; 2] = [LayerWalls::Straight, LayerWalls::NormalToFace];

#[test]
fn a_region_that_misses_the_face_refuses_the_layer_whole() {
    for walls in WALLS {
        let mut k = Kernel::new();
        k.apply(Ask::new_body(BASE, lying_roll(Placement::IDENTITY))).expect("the lying cylinder");
        let mut two = on_table(strip(2.0));
        two.regions.push(rectangle(Span2 { min: Point2 { x: 20.0, y: -1.0 }, max: Point2 { x: 22.0, y: 1.0 } }));
        let face = round(&k);
        let told = layer(&mut k, face, Layer { profiles: two, depth: 1.0, walls });
        assert_eq!(told, Err(RefusalReason::NothingInCommon), "{walls:?}");
    }
}

/// WALLS NORMAL TO A ROUND DO NOT PASS ITS AXIS: a layer deeper than the radius is refused as a plate not built, and
/// nothing lands.
#[test]
fn walls_normal_to_a_round_deeper_than_its_radius_are_refused() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(BASE, lying_roll(Placement::IDENTITY))).expect("the lying cylinder");
    let face = round(&k);
    let deep = Layer { profiles: on_table(strip(6.0)), depth: RADIUS + 1.0, walls: LayerWalls::NormalToFace };
    let told = layer(&mut k, face, deep);
    assert_eq!(told, Err(RefusalReason::ThickenNotBuilt));
}

/// The names of the faces of the layer `depth` deep under the round of the lying cylinder over a strip 6 wide.
fn names_of(walls: LayerWalls, depth: f64) -> BTreeSet<String> {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(BASE, lying_roll(Placement::IDENTITY))).expect("the lying cylinder");
    let face = round(&k);
    layer(&mut k, face, Layer { profiles: on_table(strip(6.0)), depth, walls }).expect("the layer");
    k.faces(OUT).into_iter().map(|face| format!("{:?}", k.face_name(face.name))).collect()
}

/// THE FACES OF A LAYER ARE NAMED BY ITS PROFILE AND ITS FACE ALONE: at another depth, and with its walls straight or
/// normal to the face, each face keeps its name, so what is built on them stands.
#[test]
fn the_faces_of_a_layer_keep_their_names_when_its_depth_or_its_walls_change() {
    let shallow = names_of(LayerWalls::Straight, 0.5);
    assert_eq!(shallow.len(), 6, "GUARD: a layer of six faces, each named apart: {shallow:#?}");
    for walls in WALLS {
        for depth in [0.5, 1.5] {
            assert_eq!(shallow, names_of(walls, depth), "named otherwise {depth} deep, {walls:?}");
        }
    }
}

/// THE WALLS ON THE OUTLINE OF THE FACE are named the same whichever way the walls of the contour stand: of a strip past
/// the round on one side, and past it on both, where the two are named apart.
#[test]
fn the_walls_on_the_outline_are_named_apart_and_the_same_with_straight_walls_and_normal_ones() {
    let past = |from: f64, to: f64| Span2 { min: Point2 { x: from, y: -1.0 }, max: Point2 { x: to, y: 1.0 } };
    let mut faults = Vec::new();
    for (what, strip, sides) in [
        ("past the left", past(-6.0, 0.0), vec![-1.0]),
        ("past the right", past(0.0, 6.0), vec![1.0]),
        ("past both", past(-6.0, 6.0), vec![-1.0, 1.0]),
    ] {
        let named = |walls| sides.iter().map(|side| outline_wall(walls, strip, *side)).collect::<Option<BTreeSet<_>>>();
        let [straight, normal] = WALLS.map(named);
        if straight.as_ref().map(BTreeSet::len) != Some(sides.len()) || straight != normal {
            faults.push(format!("{what}: straight {straight:?}, normal {normal:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The lying cylinder spun about its axis: its seam, an edge with a name, stands away from its outline.
fn spun_roll() -> Work {
    let mut roll = lying_roll(Placement::IDENTITY);
    if let Work::Primitive(ask) = &mut roll {
        ask.placement.rotation = ask.placement.rotation.after(Rotation3::about(Unit3::Z, Angle::degrees(60.0)));
    }
    roll
}

/// The name of the wall of the layer 1 deep over `strip` that stands on the outline of the round at `side` of its axis.
fn outline_wall(walls: LayerWalls, strip: Span2, side: f64) -> Option<String> {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(BASE, spun_roll())).expect("the lying cylinder");
    let face = round(&k);
    layer(&mut k, face, Layer { profiles: on_table(rectangle(strip)), depth: 1.0, walls }).expect("the layer");
    // the wall lies in the level plane through the axis, between the round and the layer under it
    let at_side = |at: Point3| (at.x - side * (RADIUS - 0.5)).abs() < 0.1 && (at.z - 10.0).abs() < 0.1;
    let found = k.faces(OUT).into_iter().find(|face| at_side(face.at));
    found.map(|face| format!("{:?}", k.face_name(face.name)))
}

/// A strip `wide` across the axis of the lying cylinder and 2 along it.
fn strip(wide: f64) -> qymcad_curve2::wire::ProfileWire {
    rectangle(Span2 { min: Point2 { x: -wide / 2.0, y: -1.0 }, max: Point2 { x: wide / 2.0, y: 1.0 } })
}

/// A layer under a round of [`RADIUS`] with its walls normal to it, over strips across the axis.
struct Normal {
    what: &'static str,
    strips: Vec<Span2>,
    depth: f64,
    /// The angle of the round the strips take, rad.
    taken: f64,
}

/// WALLS NORMAL TO A ROUND RUN TO ITS AXIS: the layer over a strip is the sector of the ring it takes, by its angle
/// alone - a strip about the middle, one at the edge of the round, two side by side as one of them both, a strip past
/// the round on both sides as the half of it the sketch sees - under the round and, by a negative depth, over it.
#[test]
fn walls_normal_to_a_round_run_to_its_axis() {
    let span = |from: f64, to: f64| Span2 { min: Point2 { x: from, y: -1.0 }, max: Point2 { x: to, y: 1.0 } };
    let angle = |from: f64, to: f64| (to / RADIUS).asin() - (from / RADIUS).asin();
    let mut rows = Vec::new();
    for depth in [0.5, 1.0, 3.0, -1.0] {
        rows.extend([
            Normal { what: "the middle", strips: vec![span(-3.0, 3.0)], depth, taken: angle(-3.0, 3.0) },
            Normal { what: "the edge", strips: vec![span(3.0, 4.8)], depth, taken: angle(3.0, 4.8) },
            Normal {
                what: "two side by side",
                strips: vec![span(-3.0, 1.0), span(1.0, 4.0)],
                depth,
                taken: angle(-3.0, 4.0),
            },
            Normal { what: "past the round", strips: vec![span(-6.0, 6.0)], depth, taken: std::f64::consts::PI },
        ]);
    }
    let mut faults = Vec::new();
    for Normal { what, strips, depth, taken } in rows {
        let mut k = Kernel::new();
        k.apply(Ask::new_body(BASE, lying_roll(Placement::IDENTITY))).expect("the lying cylinder");
        let profiles = Profiles { plane: Frame3::WORLD, regions: strips.into_iter().map(rectangle).collect() };
        let face = round(&k);
        let told = layer(&mut k, face, Layer { profiles, depth, walls: LayerWalls::NormalToFace });
        let inner = RADIUS - depth;
        // 2 along the axis, half of r^2 over the angle across it
        let expected = taken * (RADIUS * RADIUS - inner * inner).abs();
        let made = told.is_ok().then(|| k.volume(OUT));
        if !made.is_some_and(|made| near(made, Within { expected, tolerance: 1e-2 })) {
            faults.push(format!("{what}, {depth} deep: {told:?}, {made:?} mm^3, wanted {expected:.3}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
