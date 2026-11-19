//! AN EXTRUSION UP TO A FACE OR A PLANE RUNS TO IT TOWARD IT OR THE WAY TURNED, at the crossing asked.
//! Reported behaviour: an extrusion up to a face did not work; a face behind the sketch was refused as not ahead.

use qymcad_kernel_port::{BodyKey, Combine, Crossing, FaceOn, Intent, PrismAsk, PrismReach, UpToWay, Work};
use qymcad_math::{Angle, Length, Placement, Plane, Point2, Point3, Span2, Unit3, Vec3};

use super::fixture::{Ask, Kernel, Lands, Within, near, on_table, rectangle};

/// The block of 10 from the origin.
const BLOCK: u64 = 1;
/// The body the extrusion lands as.
const OUT: u64 = 10;

/// A square 2 x 2 on the table, started 20 above it, extruded up to the bottom of the block of 10 at z = 0, behind its
/// start: the block and the square's column over it from 10 to 20, 1000 + 4 x 10 = 1040 mm^3. Measured before: refused,
/// the face not ahead of the start.
#[test]
fn an_extrusion_up_to_a_face_behind_its_start_runs_back_to_it() {
    let mut k = Kernel::new();
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let bottom = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: -1.0 }, Point3 { x: 5.0, y: 5.0, z: 0.0 });
    let face = FaceOn { body: BodyKey::from_bits(BLOCK), face: bottom };
    let reach =
        PrismReach::UpToFace { start: Length::mm(20.0), face, way: UpToWay::Backward, crossing: Crossing::First };
    let profiles = on_table(rectangle(Span2 { min: Point2 { x: 2.0, y: 2.0 }, max: Point2 { x: 4.0, y: 4.0 } }));
    k.apply(Ask::on(
        Lands { body: OUT, from: BLOCK },
        Work::Prism(PrismAsk { profiles, reach, combine: Combine::Add }),
        Intent::AddsVolume,
    ))
    .unwrap_or_else(|why| panic!("the extrusion up to the face behind refused: {why:?}"));
    let volume = k.volume(OUT);
    assert!(near(volume, Within { expected: 1040.0, tolerance: 1e-3 }), "the block and the column hold {volume:.3}");
}

/// The square 2 x 2 on the table from (2, 2) to (4, 4), as a new body.
fn square() -> qymcad_kernel_port::Profiles {
    on_table(rectangle(Span2 { min: Point2 { x: 2.0, y: 2.0 }, max: Point2 { x: 4.0, y: 4.0 } }))
}

/// A plane an extrusion goes up to and the volume it leaves, mm^3.
struct ToPlane {
    plane: Plane,
    way: UpToWay,
    expected: f64,
}

/// AN EXTRUSION UP TO A PLANE RUNS TO IT, A PLANE PARALLEL TO ITS START EXACTLY AND AN OBLIQUE ONE TRIMMING IT: the
/// square 2 x 2 on the table from (2, 2) to (4, 4) up to the plane z = 7 is a column 4 x 7 = 28 mm^3, up to the plane
/// z = -3 behind it 12 mm^3, and up to the plane through (0, 0, 6) tilted by z = 6 - x / 2 (from 5 over x = 2 to 4
/// over x = 4) 4 x 4.5 = 18 mm^3: the mean height over the square.
#[test]
fn an_extrusion_up_to_a_plane_runs_to_it() {
    let level = |z: f64| Plane { origin: Point3 { x: 0.0, y: 0.0, z }, normal: Unit3::Z };
    let tilted = Vec3 { x: 0.5, y: 0.0, z: 1.0 }.unit().expect("a direction");
    let rows = [
        ToPlane { plane: level(7.0), way: UpToWay::Forward, expected: 28.0 },
        ToPlane { plane: level(-3.0), way: UpToWay::Backward, expected: 12.0 },
        ToPlane { plane: level(-3.0), way: UpToWay::Toward, expected: 12.0 },
        ToPlane {
            plane: Plane { origin: Point3 { x: 0.0, y: 0.0, z: 6.0 }, normal: tilted },
            way: UpToWay::Forward,
            expected: 18.0,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        let reach = PrismReach::UpToPlane { start: Length::mm(0.0), plane: row.plane, way: row.way };
        let work = Work::Prism(PrismAsk { profiles: square(), reach, combine: Combine::NewBody });
        match k.apply(Ask::new_body(OUT, work)) {
            Ok(_) => {
                let volume = k.volume(OUT);
                if !near(volume, Within { expected: row.expected, tolerance: 1e-3 }) {
                    faults.push(format!("{:?}: {volume:.3} mm^3, wanted {}", row.plane, row.expected));
                }
            }
            Err(why) => faults.push(format!("{:?}: refused {why:?}", row.plane)),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN EXTRUSION UP TO A PLANE ALONG ITS TOOL IS REFUSED: the square on the table up to the plane x = 10, which the tool
/// runs along and never reaches, is refused as a face not ahead rather than laid as a column the length of the face.
#[test]
fn an_extrusion_up_to_a_plane_along_its_tool_is_refused() {
    let mut k = Kernel::new();
    let along = Plane { origin: Point3 { x: 10.0, y: 0.0, z: 0.0 }, normal: Unit3::X };
    let reach = PrismReach::UpToPlane { start: Length::mm(0.0), plane: along, way: UpToWay::Forward };
    let work = Work::Prism(PrismAsk { profiles: square(), reach, combine: Combine::NewBody });
    let refused = k.apply(Ask::new_body(OUT, work));
    assert!(
        refused.as_ref().is_err_and(|why| why.reason == qymcad_kernel_port::RefusalReason::FaceNotAhead),
        "the plane along the tool gave {refused:?}"
    );
}

/// A square on the table from (`x`, 2) to (`x` + 2, 4).
fn square_at(x: f64) -> qymcad_kernel_port::Profiles {
    on_table(rectangle(Span2 { min: Point2 { x, y: 2.0 }, max: Point2 { x: x + 2.0, y: 4.0 } }))
}

/// A square extruded back up to a plane: where the square starts along X and the plane.
struct Behind {
    from_x: f64,
    plane: Plane,
}

/// AN EXTRUSION UP TO A PLANE GOES THE WAY ASKED, WHEREVER THE SKETCH'S ORIGIN STANDS: the square from (14, 2) to (16,
/// 4) back up to the plane z = 6 - x / 2, behind it there (from -1 to -2), is 4 x 1.5 = 6 mm^3, and the square from (2,
/// 2) to (4, 4) back up to the plane z = -x / 2 through the sketch's origin is 6 mm^3 too. Measured before: the first
/// refused (the run went forward and the half-space of the origin's side left nothing), the second on a side the origin
/// on the plane did not tell.
#[test]
fn an_extrusion_up_to_a_plane_goes_the_way_asked_wherever_the_sketch_origin_stands() {
    let tilted = Vec3 { x: 0.5, y: 0.0, z: 1.0 }.unit().expect("a direction");
    let rows = [
        Behind { from_x: 14.0, plane: Plane { origin: Point3 { x: 0.0, y: 0.0, z: 6.0 }, normal: tilted } },
        Behind { from_x: 2.0, plane: Plane { origin: Point3::ORIGIN, normal: tilted } },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        let reach = PrismReach::UpToPlane { start: Length::mm(0.0), plane: row.plane, way: UpToWay::Backward };
        let work = Work::Prism(PrismAsk { profiles: square_at(row.from_x), reach, combine: Combine::NewBody });
        match k.apply(Ask::new_body(OUT, work)) {
            Ok(_) if near(k.volume(OUT), Within { expected: 6.0, tolerance: 1e-3 }) => {}
            Ok(_) => faults.push(format!("from x {}: {:.3} mm^3, wanted 6", row.from_x, k.volume(OUT))),
            Err(why) => faults.push(format!("from x {}: refused {why:?}", row.from_x)),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The body of the cylinder of radius 5 lying along Y at the height 10, from y = -10 to 10.
const ROLL: u64 = 2;

/// A crossing asked of a cylinder and the volume it leaves, mm^3.
struct Crossed {
    crossing: Crossing,
    expected: f64,
}

/// AN EXTRUSION UP TO A CURVED FACE CROSSED TWICE STOPS AT THE CROSSING ASKED: the square from (-1, -1) to (1, 1) on
/// the table up to the round of a cylinder of radius 5 lying along Y at the height 10 enters it at z = 10 - sqrt(25 -
/// x^2) and leaves it at 10 + sqrt(25 - x^2); up to the first crossing it is one column of 2 x (20 - 9.933) = 20.134
/// mm^3, up to the last 2 x (20 + 9.933) = 59.866 mm^3, as the integral of the round over the square gives. Measured
/// before: the column less the cylinder, 20.87 mm^3 in two solids. The same, the whole set turned 30 deg about Y.
#[test]
fn an_extrusion_up_to_a_curved_face_crossed_twice_stops_at_the_crossing_asked() {
    // the whole set laid flat, and turned 30 deg about Y: a sketch on a tilted plane measures its caps in its own axes
    let tilted = Placement::about_line(
        qymcad_math::AxisLine { origin: Point3::ORIGIN, direction: Unit3::Y },
        Angle::degrees(30.0),
    );
    let mut faults = Vec::new();
    for turn in [Placement::IDENTITY, tilted] {
        let rows = [
            Crossed { crossing: Crossing::First, expected: 20.134 },
            Crossed { crossing: Crossing::Last, expected: 59.866 },
        ];
        for row in rows {
            let mut k = Kernel::new();
            k.apply(Ask::new_body(ROLL, crate::contract::fixture::lying_roll(turn))).expect("the lying cylinder");
            // the round: the one face of the roll that is not an end
            let ends = turn.rotation.apply(Vec3 { x: 0.0, y: 1.0, z: 0.0 });
            let round = k
                .faces(ROLL)
                .into_iter()
                .find(|f| f.normal.get().dot(ends).abs() < 0.5)
                .map(|f| f.name)
                .expect("the round");
            let face = FaceOn { body: BodyKey::from_bits(ROLL), face: round };
            let reach =
                PrismReach::UpToFace { start: Length::mm(0.0), face, way: UpToWay::Toward, crossing: row.crossing };
            let wire = rectangle(Span2 { min: Point2 { x: -1.0, y: -1.0 }, max: Point2 { x: 1.0, y: 1.0 } });
            let profiles =
                qymcad_kernel_port::Profiles { plane: qymcad_math::Frame3::WORLD.moved(turn), regions: vec![wire] };
            let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody });
            let at = if turn == Placement::IDENTITY { "flat" } else { "tilted" };
            match k.apply(Ask::new_body(OUT, work)) {
                Ok(_) if near(k.volume(OUT), Within { expected: row.expected, tolerance: 1e-3 }) => {}
                Ok(_) => {
                    faults.push(format!("{at} {:?}: {:.3} mm^3, wanted {}", row.crossing, k.volume(OUT), row.expected));
                }
                Err(why) => faults.push(format!("{at} {:?}: refused {why:?}", row.crossing)),
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
