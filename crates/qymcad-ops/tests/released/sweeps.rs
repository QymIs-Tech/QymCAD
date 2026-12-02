//! A sweep and a loft hold the volume their sections give: a circle of 3 swept along a line of 40 is a rod of
//! pi 9 40, and its path deleted and drawn again 50 long it is a rod of pi 9 50; a square of 20 lofted to a square of 10 standing 10 above it is the frustum of a pyramid, 2333.3; the same
//! sections lofted as a surface make a sheet, no solid.

use std::f64::consts::PI;

use qymcad_doc::{
    BasePlane, Combine, ContourRec, FeatureKind, Id, LoftFeature, LoftResult, LoftWalls, OffsetBase, SketchRec,
    SweepFeature, SweepPath,
};
use qymcad_math::Point2;
use qymcad_ops::{LineBy, Shape, SketchSeat, Spot};
use qymcad_rebuild::Sheetness;

use crate::bench::{Bench, Circle, Want};
use crate::bench::{datum, plane_from, plane_made};
use crate::kit::{Came, WITHIN, make};

/// The one contour of `sketch`.
fn contour_of(bench: &Bench, sketch: Id<SketchRec>) -> Id<ContourRec> {
    bench.sketch_held(sketch).contours.ids().next().expect("a contour")
}

/// A SWEEP OF A CIRCLE ALONG A LINE IS A ROD: a circle of 3 about the origin of the XY plane swept along a line of 40
/// drawn up the XZ plane from the origin holds pi 9 40.
#[test]
fn a_circle_swept_along_a_line_is_a_rod_of_its_length() {
    let mut bench = Bench::new("ported-sweep-rod");
    let profile = bench.sketch();
    bench.circle(profile, Circle { centre: Point2::ORIGIN, radius: 3.0 });
    let path = bench.sketch_on(SketchSeat::World(BasePlane::Xz));
    let _line = bench
        .draw(path, Shape::Line(LineBy { from: Spot::At(Point2::ORIGIN), to: Spot::At(Point2 { x: 0.0, y: 40.0 }) }));
    let spec = FeatureKind::Sweep(SweepFeature {
        faces: Vec::new(),
        profiles: vec![contour_of(&bench, profile)],
        path: SweepPath::Contour(contour_of(&bench, path)),
        combine: Combine::NewBody,
    });
    let rod = PI * 9.0 * 40.0;
    let came = make(&mut bench, spec);
    assert!(matches!(&came, Came::Built(held) if (Want { mm3: rod, within: WITHIN }).met_by(held.volume)), "{came:?}");
    // the rod runs up the path from the profile: its middle at 20 up, over the origin
    let middle = bench.part_body(bench.part()).and_then(|body| body.built.mesh().bounds().centre());
    let on_path = middle.is_some_and(|m| m.distance(qymcad_math::Point3 { x: 0.0, y: 0.0, z: 20.0 }) < 1e-6);
    assert!(on_path, "the rod stands about {middle:?}, not (0, 0, 20)");
}

/// A PATH DRAWN AGAIN IN ITS PLACE IS THE PATH OF ITS SWEEP: the rod above, the line of its path deleted - the sweep
/// waits, red - and a line of 50 drawn up the same plane: the sweep runs along it, a rod of pi 9 50. An open chain a
/// sweep reads waits for its chain as a closed profile waits for its region; it was kept and never matched again.
#[test]
fn a_path_drawn_again_in_its_place_is_the_path_of_its_sweep() {
    let mut bench = Bench::new("ported-sweep-path-redrawn");
    let profile = bench.sketch();
    bench.circle(profile, Circle { centre: Point2::ORIGIN, radius: 3.0 });
    let path = bench.sketch_on(SketchSeat::World(BasePlane::Xz));
    let up = |y: f64| Shape::Line(LineBy { from: Spot::At(Point2::ORIGIN), to: Spot::At(Point2 { x: 0.0, y }) });
    let _line = bench.draw(path, up(40.0));
    let spec = FeatureKind::Sweep(SweepFeature {
        faces: Vec::new(),
        profiles: vec![contour_of(&bench, profile)],
        path: SweepPath::Contour(contour_of(&bench, path)),
        combine: Combine::NewBody,
    });
    let came = make(&mut bench, spec);
    assert!(matches!(came, Came::Built(_)), "GUARD: the rod is built: {came:?}");
    // the path's line deleted in its sketch, as the delete of a sketch takes it
    let entities = bench.sketch_held(path).entities.ids().collect();
    let _deleted = bench.run(&crate::kit::delete(path, qymcad_ops::SketchItems { entities, ..Default::default() }));
    let _line = bench.draw(path, up(50.0));
    bench.settle();
    let rod = PI * 9.0 * 50.0;
    let volume = bench.part_volume(bench.part());
    assert!(
        (Want { mm3: rod, within: WITHIN }).met_by(volume),
        "the sweep holds {volume} mm^3, not the rod of 50, {rod}"
    );
}

/// The two sections of a loft and the bench that holds them.
struct Sections {
    bench: Bench,
    sections: Vec<Id<ContourRec>>,
}

/// A square section of a loft: how high above the XY plane it stands and half its side.
#[derive(Clone, Copy)]
struct Level {
    height: f64,
    half: f64,
}

/// A bench of its own under `name` holding a square of 20 on the XY plane and one of 10 on a plane 10 above it.
fn sections(name: &str) -> Sections {
    levels(name, &[Level { height: 0.0, half: 10.0 }, Level { height: 10.0, half: 5.0 }])
}

/// A bench of its own under `name` holding a square about Z at every one of `levels`, the one at 0 on the XY plane,
/// the others on planes made that high above it.
fn levels(name: &str, levels: &[Level]) -> Sections {
    let mut bench = Bench::new(name);
    let mut sections = Vec::new();
    for level in levels {
        let sketch = if level.height == 0.0 {
            bench.sketch()
        } else {
            let made = bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), level.height)));
            bench.sketch_on(SketchSeat::Datum(plane_made(&made).expect("a plane")))
        };
        bench.square(sketch, level.half);
        sections.push(contour_of(&bench, sketch));
    }
    Sections { bench, sections }
}

/// A TAPERED LOFT IS A FRUSTUM: a square of 20 lofted by straight walls to a square of 10, 10 above, holds
/// 10 / 3 (400 + 100 + 200) = 2333.3.
#[test]
fn a_loft_of_a_square_to_a_smaller_one_above_is_the_frustum_of_a_pyramid() {
    let Sections { mut bench, sections } = sections("ported-loft-frustum");
    let spec = FeatureKind::Loft(LoftFeature {
        sections,
        face_sections: Vec::new(),
        walls: LoftWalls::Ruled,
        result: LoftResult::Solid(Combine::NewBody),
        path: None,
    });
    let frustum = 10.0 / 3.0 * (400.0 + 100.0 + 200.0);
    let came = make(&mut bench, spec);
    let built = matches!(&came, Came::Built(held) if (Want { mm3: frustum, within: WITHIN }).met_by(held.volume));
    assert!(built, "{came:?}, not {frustum}");
}

/// A SURFACE LOFT STAYS A SHEET: the same sections lofted as a surface leave the part a sheet and no solid.
#[test]
fn a_loft_of_the_same_sections_as_a_surface_is_a_sheet() {
    let Sections { mut bench, sections } = sections("ported-loft-surface");
    let spec = FeatureKind::Loft(LoftFeature {
        sections,
        face_sections: Vec::new(),
        walls: LoftWalls::Ruled,
        result: LoftResult::Surface,
        path: None,
    });
    let came = make(&mut bench, spec);
    assert!(matches!(&came, Came::Built(held) if held.bodies == 0), "the surface loft made a solid: {came:?}");
    let part = bench.part();
    let read = bench.session.read();
    let live: Vec<Sheetness> = read
        .derived()
        .bodies()
        .values()
        .filter(|b| b.owner == part && b.consumed_by.is_none())
        .map(|b| b.sheet)
        .collect();
    assert_eq!(live, vec![Sheetness::Sheet], "the bodies of the part after a surface loft");
}

/// A loft of straight walls holds what its sections give: a square of 20 lofted to the same square 10 above is a prism
/// of 4000; one of 20 to 10 at 10 and back to 20 at 20 is two frustums, 2 x 2333.3.
struct Lofted {
    name: &'static str,
    levels: Vec<Level>,
    volume: f64,
}

/// EVERY RULED LOFT HOLDS ITS PIECES: two equal sections a prism, three sections two frustums back to back.
#[test]
fn a_ruled_loft_of_equal_or_three_sections_holds_its_pieces() {
    let frustum = 10.0 / 3.0 * (400.0 + 100.0 + 200.0);
    let rows = [
        Lofted {
            name: "equal",
            levels: vec![Level { height: 0.0, half: 10.0 }, Level { height: 10.0, half: 10.0 }],
            volume: 4000.0,
        },
        Lofted {
            name: "three",
            levels: vec![
                Level { height: 0.0, half: 10.0 },
                Level { height: 10.0, half: 5.0 },
                Level { height: 20.0, half: 10.0 },
            ],
            volume: 2.0 * frustum,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let Sections { mut bench, sections } = levels(&format!("ported-loft-{}", row.name), &row.levels);
        let spec = FeatureKind::Loft(LoftFeature {
            sections,
            face_sections: Vec::new(),
            walls: LoftWalls::Ruled,
            result: LoftResult::Solid(Combine::NewBody),
            path: None,
        });
        let came = make(&mut bench, spec);
        if !matches!(&came, Came::Built(held) if (Want { mm3: row.volume, within: WITHIN }).met_by(held.volume)) {
            faults.push(format!("{}: {came:?}, not {}", row.name, row.volume));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A LOFT THAT CUTS TAKES ITS SHAPE OUT OF THE BODY AND USES IT UP: a block 20 x 20 x 20 standing on the XY plane, a
/// square of 20 on it lofted by straight walls to a square of 10 standing 15 above, cutting: the part is one body of
/// 8 000 less the frustum of 15 / 3 (400 + 100 + 200) = 3 500.
#[test]
fn a_loft_that_cuts_takes_its_shape_out_of_the_body_and_uses_it_up() {
    let Sections { mut bench, sections } =
        levels("ported-loft-cut", &[Level { height: 0.0, half: 10.0 }, Level { height: 15.0, half: 5.0 }]);
    let _block = bench.block(qymcad_math::Vec3 { x: 20.0, y: 20.0, z: 20.0 });
    let spec = FeatureKind::Loft(LoftFeature {
        sections,
        face_sections: Vec::new(),
        walls: LoftWalls::Ruled,
        result: LoftResult::Solid(Combine::Cut(qymcad_doc::Target::PartBody)),
        path: None,
    });
    let left = 8_000.0 - 15.0 / 3.0 * (400.0 + 100.0 + 200.0);
    let came = make(&mut bench, spec);
    let one = matches!(&came, Came::Built(held) if held.bodies == 1 && (Want { mm3: left, within: WITHIN }).met_by(held.volume));
    assert!(one, "the cut loft left {came:?}, not one body of {left}");
}

/// A SWEEP CARRIES ITS PROFILE SQUARE TO THE START OF ITS PATH: a square of 4 on the XY plane swept along a line of 30
/// drawn along X on the same plane - the profile not set square to the path by hand - is a bar 30 x 4 x 4.
#[test]
fn a_sweep_carries_its_profile_square_to_the_start_of_its_path() {
    let mut bench = Bench::new("ported-sweep-transported");
    let profile = bench.sketch();
    bench.square(profile, 2.0);
    let path = bench.sketch();
    let _line = bench
        .draw(path, Shape::Line(LineBy { from: Spot::At(Point2::ORIGIN), to: Spot::At(Point2 { x: 30.0, y: 0.0 }) }));
    let spec = FeatureKind::Sweep(SweepFeature {
        faces: Vec::new(),
        profiles: vec![contour_of(&bench, profile)],
        path: SweepPath::Contour(contour_of(&bench, path)),
        combine: Combine::NewBody,
    });
    let came = make(&mut bench, spec);
    assert!(matches!(came, Came::Built(_)), "the sweep: {came:?}");
    let size = bench.part_body(bench.part()).map(|body| body.built.mesh().bounds());
    let sides = match size {
        Some(qymcad_math::Box3::Spanned(span)) => Some(span.max - span.min),
        Some(qymcad_math::Box3::Empty) | None => None,
    };
    let bar = sides.is_some_and(|s| (s.x - 30.0).abs() < 0.1 && (s.y - 4.0).abs() < 0.1 && (s.z - 4.0).abs() < 0.1);
    assert!(bar, "the sweep is {sides:?}, not a bar 30 x 4 x 4 along its path");
}
