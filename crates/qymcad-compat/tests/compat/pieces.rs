//! The contours of a schema-2 sketch cut from one set of curves - the two pieces of a circle cut by a chord - open as
//! the pieces the released program kept: schema 2 stored the loop of each, and each contour of schema 3 reads its own
//! piece off the curves again, never its neighbour's.

use core::f64::consts::{PI, TAU};

use qymcad_compat::upgrade;
use qymcad_doc::{LaidCurves, SketchRec};
use qymcad_math::Point2;

use crate::table::id;

/// The radius of the circle, in mm.
const RADIUS: f64 = 10.0;

/// How far the chord stands right of the centre of the circle, in mm.
const CHORD: f64 = 4.0;

/// How many straight pieces the released program laid the arc of a stored loop in: any number does, the loop is read
/// for which piece it is, not for its exact area.
const STEPS: u32 = 48;

/// The angles a piece of the circle runs between, counter-clockwise, in radians.
#[derive(Clone, Copy)]
struct Run {
    from: f64,
    to: f64,
}

/// The loop of the piece of the circle along `run`, closed by the chord, as a polyline of schema 2.
fn piece_loop(run: Run) -> String {
    let Run { from, to } = run;
    let points: Vec<String> = (0..=STEPS)
        .map(|k| {
            let angle = from + (to - from) * f64::from(k) / f64::from(STEPS);
            format!("(x: {:?}, y: {:?})", RADIUS * angle.cos(), RADIUS * angle.sin())
        })
        .collect();
    format!("(points: [{}], closed: true)", points.join(", "))
}

/// A document of schema 2 with a circle of radius 10 mm about the origin and a chord at x = 4 mm, the two pieces they
/// cut as contours 100 (the small one, right of the chord) and 101 (the large one), both cut from the circle and the
/// chord.
fn chord_document() -> String {
    let half = (CHORD / RADIUS).acos();
    format!(
        r#"(
    components: [(id: 1, name: "name-assembly", kind: Assembly, parent: None)],
    root: 1,
    contours: [{small}, {large}],
    contour_ids: [100, 101],
    contour_ents: {{100: [40, 41], 101: [40, 41]}},
    sketches: [
        (
            id: 30,
            name: "Sketch",
            contour_ids: [100, 101],
            points: [(id: 21, x: 0.0, y: 0.0), (id: 22, x: 4.0, y: -15.0), (id: 23, x: 4.0, y: 15.0)],
            entities: [(id: 40, kind: Circle(center: 21, r: 10.0)), (id: 41, kind: Line(a: 22, b: 23))],
        ),
    ],
)"#,
        small = piece_loop(Run { from: -half, to: half }),
        large = piece_loop(Run { from: half, to: TAU - half }),
    )
}

/// One contour and the piece it must read.
struct Row {
    contour: u64,
    what: &'static str,
    area: f64,
    right_of_chord: bool,
}

#[test]
fn each_contour_of_a_circle_cut_by_a_chord_opens_as_the_piece_schema_two_kept() {
    let upgraded = upgrade(chord_document().as_bytes(), 2).expect("the file is brought up");
    let sketch: &SketchRec = upgraded.file.sketches.get(&id(30)).expect("the sketch");
    let small = RADIUS * RADIUS * (CHORD / RADIUS).acos() - CHORD * (RADIUS * RADIUS - CHORD * CHORD).sqrt();
    let rows = [
        Row { contour: 100, what: "the small piece", area: small, right_of_chord: true },
        Row { contour: 101, what: "the large piece", area: PI * RADIUS * RADIUS - small, right_of_chord: false },
    ];
    let mut wrong = Vec::new();
    for row in &rows {
        let contour = sketch.contours.get(id(row.contour)).expect("the contour is kept");
        let Some(outline) = sketch.contour_outline(contour, LaidCurves::Nothing) else {
            wrong.push(format!("{}: no region", row.what));
            continue;
        };
        let area = outline.signed_area().abs();
        let centre = outline.centroid().unwrap_or(Point2 { x: f64::NAN, y: f64::NAN });
        let right = centre.x > CHORD;
        if (area - row.area).abs() > 1e-6 * row.area || right != row.right_of_chord {
            wrong.push(format!(
                "{}: read as a region of {area:.3} mm^2 about {centre:?}, not {:.3} mm^2 {} the chord",
                row.what,
                row.area,
                if row.right_of_chord { "right of" } else { "left of" }
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
