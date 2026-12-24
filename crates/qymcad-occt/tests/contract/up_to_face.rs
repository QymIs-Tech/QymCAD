//! AN EXTRUSION UP TO A FACE OR A PLANE RUNS TO IT TOWARD IT OR THE WAY TURNED, at the crossing asked.
//! Reported behaviour: an extrusion up to a face did not work; a face behind the sketch was refused as not ahead.

use qymcad_kernel_port::{
    BodyKey, Combine, Crossing, FaceOn, FacesOn, Intent, LayerWalls, PrismAsk, PrismReach, UpToWay, Work,
};
use qymcad_math::{Angle, Length, Placement, Plane, Point2, Point3, Span2, Unit3, Vec3};

use super::fixture::{Ask, Kernel, Lands, Within, block_at, near, on_table, rectangle};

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
    let reach = PrismReach::UpToFace {
        start: Length::mm(20.0),
        faces: FacesOn { body: face.body, faces: vec![face.face] },
        carry: Placement::IDENTITY,
        way: UpToWay::Backward,
        crossing: Crossing::First,
    };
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
            let reach = PrismReach::UpToFace {
                start: Length::mm(0.0),
                faces: FacesOn { body: face.body, faces: vec![face.face] },
                carry: Placement::IDENTITY,
                way: UpToWay::Toward,
                crossing: row.crossing,
            };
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

/// The ball an extrusion runs up to.
const BALL: u64 = 3;

/// How an extrusion up to the ball meets it, the crossing asked and what it leaves: a volume, mm^3, or a refusal.
struct ToBall {
    combine: Combine,
    crossing: Crossing,
    expected: Option<f64>,
}

/// AN EXTRUSION UP TO A SPHERE STOPS ON IT, AS A NEW BODY, ADDED OR CUT: the square from (-5, -5) to (5, 5) on the
/// plane z = 30 over a ball of radius 20 at the origin, toward it. The integral over the square of the ball's half
/// height sqrt(400 - x^2 - y^2) is 1957.704 mm^3 (a midpoint sum of 2000 x 2000). Up to the first crossing the column
/// from the ball's top to 30 is 3000 - 1957.704 = 1042.296; up to the last, to its bottom, 3000 + 1957.704 = 4957.704.
/// Added, both crossings leave the ball and the column over it, 33510.322 + 1042.296 = 34552.618. Cut up to the last
/// crossing, the ball less the column through it, 33510.322 - 2 x 1957.704 = 29594.914; cut up to the first, which
/// ends where the ball begins, takes nothing away and is refused in words rather than leaving a layer.
#[test]
fn an_extrusion_up_to_a_sphere_stops_on_it_as_a_new_body_added_or_cut() {
    let rows = [
        ToBall { combine: Combine::NewBody, crossing: Crossing::First, expected: Some(1042.296) },
        ToBall { combine: Combine::NewBody, crossing: Crossing::Last, expected: Some(4957.704) },
        ToBall { combine: Combine::Add, crossing: Crossing::First, expected: Some(34552.618) },
        ToBall { combine: Combine::Add, crossing: Crossing::Last, expected: Some(34552.618) },
        ToBall { combine: Combine::Cut, crossing: Crossing::Last, expected: Some(29594.914) },
        ToBall { combine: Combine::Cut, crossing: Crossing::First, expected: None },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        let ball = qymcad_kernel_port::PrimitiveShape::Sphere { radius: Length::mm(20.0) };
        let made = Work::Primitive(qymcad_kernel_port::PrimitiveAsk {
            shape: ball,
            placement: Placement::IDENTITY,
            combine: Combine::NewBody,
        });
        k.apply(Ask::new_body(BALL, made)).expect("the ball");
        let round = k.faces(BALL).first().map(|f| f.name).expect("the round of the ball");
        let face = FaceOn { body: BodyKey::from_bits(BALL), face: round };
        let reach = PrismReach::UpToFace {
            start: Length::mm(30.0),
            faces: FacesOn { body: face.body, faces: vec![face.face] },
            carry: Placement::IDENTITY,
            way: UpToWay::Toward,
            crossing: row.crossing,
        };
        let profiles = on_table(rectangle(Span2 { min: Point2 { x: -5.0, y: -5.0 }, max: Point2 { x: 5.0, y: 5.0 } }));
        let work = Work::Prism(PrismAsk { profiles, reach, combine: row.combine });
        let ask = match row.combine {
            Combine::NewBody => Ask::new_body(OUT, work),
            Combine::Add => Ask::on(Lands { body: OUT, from: BALL }, work, Intent::AddsVolume),
            Combine::Cut | Combine::Intersect => {
                Ask::on(Lands { body: OUT, from: BALL }, work, Intent::RemovesVolumeInside)
            }
        };
        let at = format!("{:?} {:?}", row.combine, row.crossing);
        let built = k.apply(ask);
        // added onto the ball, the boss and the ball are one solid: the face it stops on is the ball's own
        let one = |k: &Kernel| {
            matches!(
                k.ask(&qymcad_kernel_port::Question::SolidCount { body: BodyKey::from_bits(OUT) }),
                qymcad_kernel_port::Answer::SolidCount(1)
            )
        };
        if built.is_ok() && row.combine == Combine::Add && !one(&k) {
            faults.push(format!("{at}: the boss lands apart from the ball, not one solid"));
        }
        match (built, row.expected) {
            (Ok(_), Some(expected)) if near(k.volume(OUT), Within { expected, tolerance: 1e-3 }) => {}
            (Ok(_), Some(expected)) => faults.push(format!("{at}: {:.3} mm^3, wanted {expected}", k.volume(OUT))),
            (Ok(_), None) => faults.push(format!("{at}: built {:.3} mm^3, wanted a refusal", k.volume(OUT))),
            (Err(why), Some(_)) => faults.push(format!("{at}: refused {why:?}")),
            (Err(_), None) => {}
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The waisted loft an extrusion runs up to, and the block its reference is cut from.
const WAIST: u64 = 4;
/// The block of the reference volume.
const SPAN: u64 = 5;

/// AN EXTRUSION UP TO A FREE-FORM FACE ENDS ON THAT FACE, AT EITHER CROSSING: a smooth loft through circles of radius
/// 10 at z = 0, 6 at z = 10 and 10 at z = 20 has one free-form wall, its waist under the column. The square from y -1
/// to 1 and z 9 to 11 on the plane x = -30, pushed along +X up to the wall: up to the first crossing it is the column
/// from -30 to 0 (120 mm^3) less what of the loft stands in it; up to the last, the column from -30 to 30 (240 mm^3)
/// less what of it stands beyond the far side of the wall. The reference is the same column cut by the loft in the
/// kernel, so the check holds whatever shape the smooth wall takes between its sections.
#[test]
fn an_extrusion_up_to_a_free_form_face_ends_on_it_at_either_crossing() {
    let section = |height: f64, radius: f64| qymcad_kernel_port::PlacedWire {
        plane: qymcad_math::Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: height }, ..qymcad_math::Frame3::WORLD },
        wire: qymcad_curve2::wire::encode_curves(&[qymcad_curve2::Curve::Round(qymcad_curve2::Arc2 {
            centre: Point2 { x: 0.0, y: 0.0 },
            radius,
            start: Angle::ZERO,
            sweep: qymcad_curve2::Sweep::Whole,
        })]),
    };
    let loft = || {
        Work::Loft(qymcad_kernel_port::LoftAsk {
            sections: vec![section(0.0, 10.0), section(10.0, 6.0), section(20.0, 10.0)],
            walls: qymcad_kernel_port::LoftWalls::Smooth,
            result: qymcad_kernel_port::LoftResult::Solid { combine: Combine::NewBody },
            path: None,
        })
    };
    // what of the loft stands in the column from x = -30 to `to`, measured by the kernel
    let inside = |to: f64| {
        let mut k = Kernel::new();
        k.apply(Ask::new_body(WAIST, loft())).expect("the loft");
        let column =
            block_at(Vec3 { x: to + 30.0, y: 2.0, z: 2.0 }, Point3 { x: -30.0, y: -1.0, z: 9.0 }, Combine::Intersect);
        k.apply(Ask::on(Lands { body: SPAN, from: WAIST }, column, Intent::KeepsVolumeInside)).expect("the reference");
        k.volume(SPAN)
    };
    let half = inside(0.0);
    let whole = inside(30.0);
    let rows = [
        Crossed { crossing: Crossing::First, expected: 120.0 - half },
        // up to the far crossing: the column from -30 to 0, and on from 0 to the far wall, all of it in the loft
        Crossed { crossing: Crossing::Last, expected: 120.0 + whole - half },
    ];
    let plane = qymcad_math::Frame3 { origin: Point3 { x: -30.0, y: 0.0, z: 0.0 }, x: Unit3::Y, y: Unit3::Z };
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        k.apply(Ask::new_body(WAIST, loft())).expect("the loft");
        let wall = k.faces(WAIST).into_iter().find(|f| f.normal.get().z.abs() < 0.9).map(|f| f.name).expect("the wall");
        let face = FaceOn { body: BodyKey::from_bits(WAIST), face: wall };
        let reach = PrismReach::UpToFace {
            start: Length::mm(0.0),
            faces: FacesOn { body: face.body, faces: vec![face.face] },
            carry: Placement::IDENTITY,
            way: UpToWay::Toward,
            crossing: row.crossing,
        };
        let wire = rectangle(Span2 { min: Point2 { x: -1.0, y: 9.0 }, max: Point2 { x: 1.0, y: 11.0 } });
        let profiles = qymcad_kernel_port::Profiles { plane, regions: vec![wire] };
        let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody });
        match k.apply(Ask::new_body(OUT, work)) {
            Ok(_) if near(k.volume(OUT), Within { expected: row.expected, tolerance: 1e-2 }) => {}
            Ok(_) => faults.push(format!("{:?}: {:.3} mm^3, wanted {:.3}", row.crossing, k.volume(OUT), row.expected)),
            Err(why) => faults.push(format!("{:?}: refused {why:?}", row.crossing)),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A depth under the ball's round, how the layer meets the ball and what it leaves, mm^3.
struct Layer {
    depth: f64,
    combine: Combine,
    expected: f64,
}

/// AN EXTRUSION ALONG A SPHERE KEEPS THE LAYER UNDER ITS ROUND ON THE SIDE OF THE SKETCH: the square from (-5, -5) to
/// (5, 5) on the plane z = 30 over a ball of radius 20 at the origin. The layer 2 deep under the round over the square
/// is the integral of sqrt(400 - x^2 - y^2) - sqrt(324 - x^2 - y^2), 204.871 mm^3 (a midpoint sum of 2000 x 2000);
/// cut, the ball keeps 33510.322 - 204.871 = 33305.450 - its bottom, crossed by the same square, untouched. A depth of
/// -2 lays the layer outside, sqrt(484 - ...) - sqrt(400 - ...), 203.947; added, 33714.269.
#[test]
fn an_extrusion_along_a_sphere_keeps_the_layer_under_its_round_on_the_side_of_the_sketch() {
    let rows = [
        Layer { depth: 2.0, combine: Combine::NewBody, expected: 204.871 },
        Layer { depth: 2.0, combine: Combine::Cut, expected: 33305.450 },
        Layer { depth: -2.0, combine: Combine::NewBody, expected: 203.947 },
        Layer { depth: -2.0, combine: Combine::Add, expected: 33714.269 },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        let ball = Work::Primitive(qymcad_kernel_port::PrimitiveAsk {
            shape: qymcad_kernel_port::PrimitiveShape::Sphere { radius: Length::mm(20.0) },
            placement: Placement::IDENTITY,
            combine: Combine::NewBody,
        });
        k.apply(Ask::new_body(BALL, ball)).expect("the ball");
        let round = k.faces(BALL).first().map(|f| f.name).expect("the round of the ball");
        let face = FaceOn { body: BodyKey::from_bits(BALL), face: round };
        let reach = PrismReach::AlongFace {
            face,
            carry: Placement::IDENTITY,
            depth: Length::mm(row.depth),
            walls: LayerWalls::Straight,
        };
        let mut profiles =
            on_table(rectangle(Span2 { min: Point2 { x: -5.0, y: -5.0 }, max: Point2 { x: 5.0, y: 5.0 } }));
        profiles.plane.origin = Point3 { x: 0.0, y: 0.0, z: 30.0 };
        let work = Work::Prism(PrismAsk { profiles, reach, combine: row.combine });
        let ask = match row.combine {
            Combine::NewBody => Ask::new_body(OUT, work),
            Combine::Add => Ask::on(Lands { body: OUT, from: BALL }, work, Intent::AddsVolume),
            Combine::Cut | Combine::Intersect => {
                Ask::on(Lands { body: OUT, from: BALL }, work, Intent::RemovesVolumeInside)
            }
        };
        let at = format!("{:?} {}", row.combine, row.depth);
        match k.apply(ask) {
            Ok(_) if near(k.volume(OUT), Within { expected: row.expected, tolerance: 1e-2 }) => {}
            Ok(_) => faults.push(format!("{at}: {:.3} mm^3, wanted {}", k.volume(OUT), row.expected)),
            Err(why) => faults.push(format!("{at}: refused {why:?}")),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The faces an extrusion of three squares goes up to, and the volume it leaves, mm^3.
struct UpToSeveral {
    name: &'static str,
    /// Up to the lower top as well as the higher one.
    both: bool,
    expected: f64,
}

/// AN EXTRUSION UP TO SEVERAL FACES ENDS EACH CONTOUR ON THE FACE ITS RUN MEETS: a step, the top z = 10 over x 0..10
/// and the top z = 5 over x 10..20, y 0..10; four squares 2 x 2 on a plane 20 up, run down - over the high top (x
/// 2..4), over it flush with the wall of the step (x 8..10, the edge of the low top on its side), over the low top
/// (x 12..14) and half off the step's end (x 19..21) - up to both tops: 4 x 10 + 4 x 10 + 4 x 15 + 4 x 15 = 200 mm^3,
/// each column on the top under it. Up to the high top alone each runs to its plane, 4 x 4 x 10 = 160, as one face
/// always did. Reported behaviour: some bosses of a sketch extruded up to a face stopped, others did not, and no
/// second face could be added.
#[test]
fn an_extrusion_up_to_several_faces_ends_each_contour_on_the_face_its_run_meets() {
    let rows = [
        UpToSeveral { name: "both tops", both: true, expected: 200.0 },
        UpToSeveral { name: "the high top alone", both: false, expected: 160.0 },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        k.block(BLOCK, 10.0, Point3::ORIGIN);
        let low = block_at(Vec3 { x: 10.0, y: 10.0, z: 5.0 }, Point3 { x: 10.0, y: 0.0, z: 0.0 }, Combine::Add);
        k.apply(Ask::on(Lands { body: BLOCK, from: BLOCK }, low, Intent::AddsVolume)).expect("the step");
        let high = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 });
        let lower = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 15.0, y: 5.0, z: 5.0 });
        let faces = if row.both { vec![high, lower] } else { vec![high] };
        let square = |x: f64| rectangle(Span2 { min: Point2 { x, y: 4.0 }, max: Point2 { x: x + 2.0, y: 6.0 } });
        let profiles = qymcad_kernel_port::Profiles {
            plane: qymcad_math::Frame3::WORLD,
            regions: vec![square(2.0), square(8.0), square(12.0), square(19.0)],
        };
        let reach = PrismReach::UpToFace {
            start: Length::mm(20.0),
            faces: FacesOn { body: BodyKey::from_bits(BLOCK), faces },
            carry: Placement::IDENTITY,
            way: UpToWay::Backward,
            crossing: Crossing::First,
        };
        let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody });
        match k.apply(Ask::new_body(OUT, work)) {
            Ok(_) => {
                let volume = k.volume(OUT);
                if !near(volume, Within { expected: row.expected, tolerance: 1e-3 }) {
                    faults.push(format!("{}: {volume:.3} mm^3, wanted {}", row.name, row.expected));
                }
            }
            Err(why) => faults.push(format!("{}: refused {why:?}", row.name)),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The body of the trough with a V along Y.
const TROUGH: u64 = 6;

/// The two faces of the V of the trough.
struct Keel {
    steep: qymcad_kernel_port::NameId,
    gentle: qymcad_kernel_port::NameId,
}

/// A block 40 x 10 x 20 with a V cut along Y: the steep face z = 20 - 1.5 x down to the keel at x = 10, z = 5, the
/// gentle face z = 5 + 0.5 (x - 10) up from it.
fn keel_trough(k: &mut Kernel) -> Keel {
    k.apply(Ask::new_body(TROUGH, block_at(Vec3 { x: 40.0, y: 10.0, z: 20.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the block");
    // the V on the plane XZ at y = 10, its normal -Y, run 10 through the block
    let side = |from: Point2, to: Point2| qymcad_curve2::Curve::Line(qymcad_curve2::Segment2 { from, to });
    let a = Point2 { x: -1.0, y: 21.5 };
    let b = Point2 { x: 41.0, y: 20.5 };
    let keel = Point2 { x: 10.0, y: 5.0 };
    let vee = qymcad_curve2::wire::encode_curves(&[side(a, b), side(b, keel), side(keel, a)]);
    let on_xz = qymcad_math::Frame3 { origin: Point3 { x: 0.0, y: 10.0, z: 0.0 }, x: Unit3::X, y: Unit3::Z };
    let cut = Work::Prism(PrismAsk {
        profiles: qymcad_kernel_port::Profiles { plane: on_xz, regions: vec![vee] },
        reach: PrismReach::Span(qymcad_kernel_port::ToolSpan {
            start: Length::mm(0.0),
            length: Length::mm(10.0),
            ends: qymcad_kernel_port::ToolEnds::Kept,
        }),
        combine: Combine::Cut,
    });
    k.apply(Ask::on(Lands { body: TROUGH, from: TROUGH }, cut, Intent::RemovesVolumeInside)).expect("the V");
    let steep_way = Vec3 { x: 1.5, y: 0.0, z: 1.0 } * (1.0 / 3.25_f64.sqrt());
    let gentle_way = Vec3 { x: -0.5, y: 0.0, z: 1.0 } * (1.0 / 1.25_f64.sqrt());
    let steep = k.face(TROUGH, steep_way, Point3 { x: 5.0, y: 5.0, z: 12.5 });
    let gentle = k.face(TROUGH, gentle_way, Point3 { x: 25.0, y: 5.0, z: 12.5 });
    Keel { steep, gentle }
}

/// A RING ACROSS THE KEEL ENDS ON BOTH FACES, ITS BORE KEPT: a ring of radii 2 and 0.5 about (10, 5) on a plane 30 up,
/// run down to both faces of the V, added to the trough: the ring's column reaches the V on both sides of the keel -
/// its height there between 22.0 and 25.0 - so the trough grows by the ring's area (11.78 mm^2) times as much, within
/// those heights. Reported behaviour: the rings of a tray over its keel built but a millimetre deep.
#[test]
fn a_ring_across_the_keel_ends_on_both_faces_of_the_v() {
    let mut k = Kernel::new();
    let Keel { steep, gentle } = keel_trough(&mut k);
    let bare = k.volume(TROUGH);
    let centre = Point2 { x: 10.0, y: 5.0 };
    let ring = super::kit::wire(&[super::kit::circle(centre, 2.0)], &[vec![super::kit::circle(centre, 0.5)]]);
    let profiles = qymcad_kernel_port::Profiles { plane: qymcad_math::Frame3::WORLD, regions: vec![ring] };
    let reach = PrismReach::UpToFace {
        start: Length::mm(30.0),
        faces: FacesOn { body: BodyKey::from_bits(TROUGH), faces: vec![steep, gentle] },
        carry: Placement::IDENTITY,
        way: UpToWay::Backward,
        crossing: Crossing::First,
    };
    let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::Add });
    k.apply(Ask::on(Lands { body: TROUGH, from: TROUGH }, work, Intent::AddsVolume)).expect("the ring added");
    let grown = k.volume(TROUGH) - bare;
    let area = std::f64::consts::PI * (4.0 - 0.25);
    assert!(grown > area * 22.0 && grown < area * 25.0, "the trough grew {grown:.2} mm^3, the ring {area:.2} mm^2");
}

/// The faces of the trough an extrusion of three squares goes up to, and the volume it leaves, mm^3; `None`: refused.
struct ToKeel {
    name: &'static str,
    /// Up to the steep face as well as the gentle one.
    both: bool,
    expected: Option<f64>,
}

/// AN EXTRUSION UP TO TWO FACES MEETING AT A KEEL ENDS A CONTOUR ACROSS THE KEEL ON BOTH: a block 40 x 10 x 20 with a
/// V cut along Y - a steep face z = 20 - 1.5 x down to the keel at x = 10, z = 5, a gentle face z = 5 + 0.5 (x - 10)
/// up from it; three squares 2 x 2 (y 4..6) on a plane 30 up, run down - over the steep face (x 2..4: 2 x 14.5 x 2 =
/// 58), across the keel (x 9..11: 2 x (24.25 + 24.75) = 98) and over the gentle face (x 20..22: 2 x 19.5 x 2 = 78) - up
/// to both faces: 234 mm^3, the square across the keel on both. Up to the steep face alone every column runs to its
/// plane, out through the gentle face as the face extended ends it: 58 + 2 x 50 + 2 x 83 = 324. Reported behaviour:
/// rings of a sketch over the keel of a trough built nothing up to one face of its bottom or both, and the whole
/// extrusion said it built nothing.
#[test]
fn an_extrusion_up_to_two_faces_meeting_at_a_keel_ends_a_contour_across_the_keel_on_both() {
    let rows = [
        ToKeel { name: "both faces", both: true, expected: Some(234.0) },
        ToKeel { name: "the steep face alone", both: false, expected: Some(324.0) },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        let Keel { steep, gentle } = keel_trough(&mut k);
        let faces = if row.both { vec![steep, gentle] } else { vec![steep] };
        let square = |x: f64| rectangle(Span2 { min: Point2 { x, y: 4.0 }, max: Point2 { x: x + 2.0, y: 6.0 } });
        let profiles = qymcad_kernel_port::Profiles {
            plane: qymcad_math::Frame3::WORLD,
            regions: vec![square(2.0), square(9.0), square(20.0)],
        };
        let reach = PrismReach::UpToFace {
            start: Length::mm(30.0),
            faces: FacesOn { body: BodyKey::from_bits(TROUGH), faces },
            carry: Placement::IDENTITY,
            way: UpToWay::Backward,
            crossing: Crossing::First,
        };
        let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody });
        let built = k.apply(Ask::new_body(OUT, work)).map(|_| k.volume(OUT));
        let held = match row.expected {
            Some(expected) => built.as_ref().is_ok_and(|volume| near(*volume, Within { expected, tolerance: 1e-3 })),
            None => built.is_err(),
        };
        if !held {
            faults.push(format!("{}: {built:?}, wanted {:?}", row.name, row.expected));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN EXTRUSION TOWARD A FACE BEHIND ITS START GOES BACK TO IT, WHEREVER ITS PLANE STANDS UNDER A REGION OFF IT: a
/// square 2 x 2 (x -10..-8, y 4..6) on a plane 21 up, off the steep face of the trough to its left, where the face's
/// plane z = 20 - 1.5 x stands 32..35 up, above the start - run toward the steep face, a new body: the face as bounded
/// lies wholly below the start, so the run goes down, meets the face's plane on no run and is refused; it is never
/// turned up to the plane over the square. The plane under a region off the face widens the run on the side
/// the face chose; it never turns the way.
#[test]
fn an_extrusion_toward_a_face_behind_its_start_goes_back_to_it_wherever_its_plane_stands_under_a_region_off_it() {
    let mut k = Kernel::new();
    let Keel { steep, gentle: _ } = keel_trough(&mut k);
    let square = |x: f64| rectangle(Span2 { min: Point2 { x, y: 4.0 }, max: Point2 { x: x + 2.0, y: 6.0 } });
    let profiles = qymcad_kernel_port::Profiles { plane: qymcad_math::Frame3::WORLD, regions: vec![square(-10.0)] };
    let reach = PrismReach::UpToFace {
        start: Length::mm(21.0),
        faces: FacesOn { body: BodyKey::from_bits(TROUGH), faces: vec![steep] },
        carry: Placement::IDENTITY,
        way: UpToWay::Toward,
        crossing: Crossing::First,
    };
    let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody });
    // the square off the face meets the face's plane on no run down: refused, as a profile the face does not end is
    let landed = k.apply(Ask::new_body(OUT, work));
    // the direction taken from the widened reach (the plane at 32..35 over the square) turns the run up and builds a
    // body above the start; taken from the face as bounded, the run goes down and is refused, nothing built
    let held = k.session().save_bodies(&[BodyKey::from_bits(OUT)]).is_ok();
    assert!(landed.is_err() && !held, "the run turned up: {landed:?}, a body held: {held}");
}

/// AN EXTRUSION ALONG A ROUND STAYS ON THE SIDE OF THE SKETCH HOWEVER WIDE ITS CONTOUR: a contour 2 long and from 0.3
/// to 1.3 of the radius to each side across the cylinder of radius 5 lying along Y at the height 10, sketched on the
/// table, 1 deep into it and out of it, the whole set laid flat and turned 30 deg about Y. The layer is the integral
/// over the contour of the half of the round that looks at the table: sqrt(R^2 - x^2) - sqrt(r^2 - x^2), nothing past a
/// radius. Reported behaviour: a contour past the inner radius of the layer took the far side with the near one, twice
/// the volume, and cut a tube through.
#[test]
fn an_extrusion_along_a_round_stays_on_the_side_of_the_sketch_however_wide_its_contour() {
    let tilted = Placement::about_line(
        qymcad_math::AxisLine { origin: Point3::ORIGIN, direction: Unit3::Y },
        Angle::degrees(30.0),
    );
    let mut faults = Vec::new();
    for turn in [Placement::IDENTITY, tilted] {
        for half_width in [1.5, 3.0, 3.9, 4.1, 4.5, 6.5] {
            for depth in [1.0, -1.0] {
                let (inner, outer) = if depth > 0.0 { (5.0 - depth, 5.0) } else { (5.0, 5.0 - depth) };
                let half = |radius: f64, x: f64| (radius * radius - x * x).max(0.0).sqrt();
                let steps = 200_000_u32;
                let step = 2.0 * half_width / f64::from(steps);
                let area: f64 = (0..steps)
                    .map(|k| step.mul_add(f64::from(k) + 0.5, -half_width))
                    .map(|x| (half(outer, x) - half(inner, x)) * step)
                    .sum();
                let mut k = Kernel::new();
                k.apply(Ask::new_body(ROLL, crate::contract::fixture::lying_roll(turn))).expect("the lying cylinder");
                let ends = turn.rotation.apply(Vec3 { x: 0.0, y: 1.0, z: 0.0 });
                let round = k.faces(ROLL).into_iter().find(|f| f.normal.get().dot(ends).abs() < 0.5);
                let face = FaceOn { body: BodyKey::from_bits(ROLL), face: round.expect("the round").name };
                let reach = PrismReach::AlongFace {
                    face,
                    carry: Placement::IDENTITY,
                    depth: Length::mm(depth),
                    walls: LayerWalls::Straight,
                };
                let wire =
                    rectangle(Span2 { min: Point2 { x: -half_width, y: -1.0 }, max: Point2 { x: half_width, y: 1.0 } });
                let plane = qymcad_math::Frame3::WORLD.moved(turn);
                let profiles = qymcad_kernel_port::Profiles { plane, regions: vec![wire] };
                let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody });
                let at = format!("{half_width} to each side, {depth} deep, turned {turn:?}");
                match k.apply(Ask::new_body(OUT, work)) {
                    Ok(_) if near(k.volume(OUT), Within { expected: 2.0 * area, tolerance: 1e-2 }) => {}
                    Ok(_) => faults.push(format!("{at}: {:.3} mm^3, wanted {:.3}", k.volume(OUT), 2.0 * area)),
                    Err(why) => faults.push(format!("{at}: refused {why:?}")),
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
