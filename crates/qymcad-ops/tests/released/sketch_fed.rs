//! Features fed by sketches and datums: holes drilled at the lone points of a sketch, not at the ends of its curves,
//! take a bore each, and a parameter their diameter reads rebuilds them; a ring of copies turned about a datum axis
//! holds its copies and keeps its axis through a save and an open; a square swept along an open chain of two lines is
//! a solid of its two runs, no face closing the chain, and along a closed path a ring; a draft tilts the walls of a
//! block about its foot, in or out as its pull says.

use qymcad_doc::{
    AnyId, ArrayAxis, AxisDef, BasePlane, CircularArrayFeature, Combine, DraftFeature, FeatureKind, HoleFeature,
    HolePlace, HoleShape, OffsetBase, Pull, SweepFeature, SweepPath, Value,
};
use qymcad_math::{Point2, Point3, Vec3};
use qymcad_ops::{DatumShape, Shape, SketchSeat, Spot};
use qymcad_session::{FileOutcome, FileRequest, UnsavedAnswer};

use crate::bench::{Bench, DOWN, datum, plane_from, plane_made};
use crate::features::{Round, bore};
use crate::kit::{Came, Leg, WITHIN, cube, face_facing, face_picked, lines, make, part_holds, written, xyz};

#[test]
fn holes_at_the_lone_points_of_a_sketch_take_a_bore_each_and_follow_their_diameter() {
    let mut bench = Bench::new("ported-holes-at-points");
    bench.param("hd", 4.0);
    let block = cube(&mut bench);
    let made = bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 20.0)));
    let marks = bench.sketch_on(SketchSeat::Datum(plane_made(&made).expect("a plane")));
    for at in [Point2 { x: -5.0, y: -5.0 }, Point2 { x: 5.0, y: -5.0 }, Point2 { x: 0.0, y: 5.0 }] {
        let _mark = bench.draw(marks, Shape::Point(Spot::At(at)));
    }
    // a line whose ends are no marks
    let _line = lines(&mut bench, marks, &[Leg { from: Point2 { x: -8.0, y: -8.0 }, to: Point2 { x: 8.0, y: -8.0 } }]);
    let spec = FeatureKind::Hole(HoleFeature {
        source: Bench::body_ref(block),
        place: HolePlace::SketchPoints { sketch: marks, pull: Pull::AgainstNormal },
        diameter: written("hd"),
        depth: Value::literal(8.0),
        shape: HoleShape::Simple,
    });
    let came = make(&mut bench, spec);
    let left = |d: f64| 8_000.0 - 3.0 * bore(Round { diameter: d, depth: 8.0 });
    assert!(
        matches!(&came, Came::Built(held) if (held.volume - left(4.0)).abs() < WITHIN.share * 8_000.0),
        "three holes of 4: {came:?}, not {}",
        left(4.0)
    );
    bench.set_param("hd", 6.0);
    let after = part_holds(&bench).volume;
    assert!((after - left(6.0)).abs() < WITHIN.share * 8_000.0, "hd set to 6: {after}, not {}", left(6.0));
}

#[test]
fn a_ring_of_copies_about_a_datum_axis_holds_its_copies_and_keeps_its_axis_through_a_save() {
    let mut bench = Bench::new("ported-ring-datum-axis");
    let plate = bench.box_primitive(crate::bench::Block {
        size: Vec3 { x: 10.0, y: 10.0, z: 5.0 },
        at: Vec3 { x: 0.0, y: 5.0, z: 0.0 },
        combine: Combine::NewBody,
    });
    let along_x = AxisDef::Manual {
        origin: Box::new(xyz(Point3::ORIGIN)),
        direction: Box::new(xyz(Point3 { x: 1.0, y: 0.0, z: 0.0 })),
    };
    let made = bench.run(&datum(&bench, DatumShape::Axis(along_x)));
    let axis = made.iter().find_map(|id| if let AnyId::Axis(a) = id { Some(*a) } else { None }).expect("an axis");
    let spec = FeatureKind::CircularArray(CircularArrayFeature {
        keeps: qymcad_doc::ArrayKeeps::United,
        features: Vec::new(),
        source: Bench::body_ref(plate),
        count: Value::literal(4.0),
        angle: Value::literal(360.0),
        axis: ArrayAxis::Datum(axis),
    });
    let came = make(&mut bench, spec);
    assert!(
        matches!(&came, Came::Built(held) if (held.volume - 4.0 * 500.0).abs() < WITHIN.share * 2_000.0),
        "four copies about the X axis: {came:?}, not 2 000"
    );
    let path = bench.folder().join("ring.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)));
    bench.settle();
    let mut again = bench.next_run();
    let _opened = again.session.file(FileRequest::Open(path));
    let _answered = again.session.unsaved(UnsavedAnswer::Discard);
    again.settle();
    let kept = again.doc(|doc| {
        doc.timeline()
            .in_order()
            .find_map(|n| if let FeatureKind::CircularArray(ring) = &n.kind { Some(ring.axis.clone()) } else { None })
    });
    assert_eq!(kept, Some(ArrayAxis::Datum(axis)), "the ring's axis after a save and an open");
}

/// A square of 2 swept along the contour of `path`; what it built.
fn swept(bench: &mut Bench, path: qymcad_doc::Id<qymcad_doc::SketchRec>) -> Came {
    let profile = bench.sketch_on(SketchSeat::World(BasePlane::Xz));
    bench.square(profile, 1.0);
    let contour = |bench: &Bench, s| bench.sketch_held(s).contours.ids().next().expect("a contour");
    let spec = FeatureKind::Sweep(SweepFeature {
        faces: Vec::new(),
        profiles: vec![contour(bench, profile)],
        path: SweepPath::Contour(contour(bench, path)),
        combine: Combine::NewBody,
    });
    make(bench, spec)
}

#[test]
fn a_square_swept_along_an_open_chain_is_a_solid_of_its_runs_and_along_a_closed_path_a_ring() {
    let mut bench = Bench::new("ported-sweep-chain");
    let path = bench.sketch();
    let corner = Point2 { x: 0.0, y: 10.0 };
    let _chain = lines(
        &mut bench,
        path,
        &[Leg { from: Point2::ORIGIN, to: corner }, Leg { from: corner, to: Point2 { x: 5.0, y: 10.0 } }],
    );
    let came = swept(&mut bench, path);
    // four sides along each of the two runs and the two ends: no face closes the chain from its end to its start
    assert!(
        matches!(&came, Came::Built(held) if held.faces == 10 && held.bodies == 1),
        "the square swept along two lines: {came:?}, not one solid of 10 faces"
    );
    let mut bench = Bench::new("ported-sweep-closed");
    let ring = bench.sketch();
    bench.square(ring, 10.0);
    let came = swept(&mut bench, ring);
    // four sides along each of the four runs of the square path and no end: a closed path leaves nothing to cap
    assert!(
        matches!(&came, Came::Built(held) if held.bodies == 1 && held.faces == 16 && held.volume > 0.0),
        "along a closed square: {came:?}, not one ring of 16 faces"
    );
}

/// A cube of side 20 drafted by 5 deg on its four walls about its foot, pulled as `pull` says; its volume.
fn drafted(pull: Pull) -> Came {
    let mut bench = Bench::new(&format!("ported-draft-{pull:?}"));
    let block = cube(&mut bench);
    let walls: Vec<qymcad_doc::Picked> = [
        Vec3 { x: 1.0, y: 0.0, z: 0.0 },
        Vec3 { x: -1.0, y: 0.0, z: 0.0 },
        Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        Vec3 { x: 0.0, y: -1.0, z: 0.0 },
    ]
    .into_iter()
    .map(|way| face_picked(&bench, way))
    .collect();
    let faces = qymcad_doc::TopoRef::picks(walls);
    let spec = FeatureKind::Draft(DraftFeature {
        source: Bench::body_ref(block),
        faces,
        neutral: face_facing(&bench, DOWN),
        angle: Value::literal(5.0),
        pull,
    });
    make(&mut bench, spec)
}

#[test]
fn a_draft_tilts_the_walls_about_the_foot_in_or_out_as_its_pull_says() {
    let along = drafted(Pull::AlongNormal);
    let against = drafted(Pull::AgainstNormal);
    let volume = |came: &Came| if let Came::Built(held) = came { Some(held.volume) } else { None };
    let Some(one) = volume(&along) else { panic!("the draft along the normal refused: {along:?}") };
    let Some(other) = volume(&against) else { panic!("the draft against the normal refused: {against:?}") };
    // tilted 5 deg about the foot, every wall leans its top 20 tan 5 deg = 1.75 in one way and out the other: the
    // cube becomes the frustum of a square pyramid, its foot of 20 and its top of 20 -+ 3.5, h/3 (A + a + sqrt(Aa))
    let reach = 20.0 * 5.0_f64.to_radians().tan();
    let frustum = |top: f64| 20.0 / 3.0 * (400.0 + top * top + 20.0 * top);
    let narrower = frustum(20.0 - 2.0 * reach);
    let wider = frustum(20.0 + 2.0 * reach);
    let fewer = one.min(other);
    let more = one.max(other);
    assert!(
        (fewer - narrower).abs() < 1e-3 * narrower && (more - wider).abs() < 1e-3 * wider,
        "the drafts hold {one} and {other}, not the frustums of {narrower:.1} and {wider:.1}"
    );
}
