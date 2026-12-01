//! A ROW OF A LINEAR PATTERN OF SCHEMA 2 KEEPS ITS STEP: schema 2 kept a step per axis, schema 3 a spacing, an angle
//! from an axis and a way; brought up and opened by the session, every row lays its copies where the step put them,
//! and the formula of a row along one axis stays its spacing.

use std::fs;

use qymcad_compat::upgrade;
use qymcad_doc::{
    EntityKind, PatternField, PatternKind, PatternNumber, PatternRow, RowFrom, RowWay, SketchItem, SketchItemValue,
    SketchRec, ValueInput, ValueKey,
};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{OpRequest, SetValue, ValueOp};
use qymcad_session::{FileOutcome, FileRequest};

use crate::examples::{Bench, Jobs, folder};
use crate::reported::{Entry, bundle_with};
use crate::table::{EVERY_KIND, formula, id};

/// The row of the pattern 80 of the fixture as the fixture writes it.
const ROW: &str = "kind: Linear(dx: 5.0, dy: 0.0, count: 2)";

/// The formulas of the pattern 80 as the fixture writes them.
const FORMULAS: &str = "80: {\"count\": \"2\"}";

/// The mesh the fixture imports, as an STL of one triangle.
const MESH: &[u8] = b"solid m\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid m\n";

/// How near a copy stands to where the step stored puts it.
const NEAR: f64 = 1e-6;

/// The fixture with the row of pattern 80 stepping `step`, and its formulas `formulas` (`"count": "2"` and more).
fn with_row(step: Vec2, formulas: &str) -> String {
    let row = format!("kind: Linear(dx: {:?}, dy: {:?}, count: 2)", step.x, step.y);
    EVERY_KIND.replace(ROW, &row).replace(FORMULAS, &format!("80: {{{formulas}}}"))
}

/// The first row of pattern 80 once brought up.
fn first_row(document: &str) -> PatternRow {
    let file = upgrade(document.as_bytes(), 2).expect("the fixture brought up").file;
    let sketch: &SketchRec = file.sketches.values().find(|s| s.patterns.get(id(80)).is_some()).expect("its sketch");
    match &sketch.patterns.get(id(80)).expect("the pattern").kind {
        PatternKind::Linear(linear) => linear.first.clone(),
        PatternKind::Circular(_) | PatternKind::Path(_) | PatternKind::Mirror(_) => {
            panic!("pattern 80 is no longer linear")
        }
    }
}

/// Where the source line of pattern 80 and its copies start once the document is opened and the count made 3, so
/// the copies are laid again from the row brought up: the source first.
fn laid_starts(document: &str) -> Vec<Point2> {
    let home = folder("home-pattern-row");
    let path = home.join("row.qcad");
    // the originals the fixture imported: the bundle keeps every original a document names; what they hold is no
    // part of a sketch
    let originals = [Entry { name: "sources/500.stl", bytes: MESH }, Entry { name: "sources/501.step", bytes: b"" }];
    fs::write(&path, bundle_with(document, &originals)).expect("the bundle written");
    let mut bench = Bench::with_jobs(&home, Jobs::InPlace);
    let opened = bench.session.file(FileRequest::Open(path));
    assert!(matches!(opened, FileOutcome::Started(_)), "the document does not open: {opened:?}");
    bench.settle();
    let sketch = {
        let read = bench.session.read();
        let found = read.doc().sketches().iter().find(|s| s.patterns.get(id(80)).is_some()).map(|s| s.id);
        found.unwrap_or_else(|| panic!("no sketch opened: {:?}", read.board()))
    };
    let count = ValueKey::SketchItem(SketchItemValue {
        sketch,
        item: SketchItem::Pattern(PatternNumber { pattern: id(80), field: PatternField::Count }),
    });
    let _made = bench
        .session
        .run(&OpRequest::Value(ValueOp::SetValue(SetValue { key: count, input: ValueInput::Literal(3.0) })));
    bench.settle();
    let read = bench.session.read();
    let held = read.doc().sketch(sketch).expect("the sketch");
    let pattern = held.patterns.get(id(80)).expect("the pattern");
    let start = |curve| match held.entities.get(curve).map(|e| &e.kind) {
        Some(EntityKind::Line(line)) => held.point_at(line.start),
        Some(
            EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. },
        )
        | None => None,
    };
    pattern.source.iter().chain(pattern.copies.iter()).filter_map(|c| start(*c)).collect()
}

/// EVERY STEP OF SCHEMA 2 IS LAID WHERE IT WAS: a table over both axes, each step negative, zero and positive, the
/// document opened by the session and its copies laid again - each copy stands one step further than the one before.
/// Red before: schema 3 held the two numbers; a step taken for the wrong axis or sign lands elsewhere.
#[test]
fn every_step_of_an_old_row_is_laid_where_it_was() {
    let mut faults = Vec::new();
    for x in [-7.0, 0.0, 5.0] {
        for y in [-4.0, 0.0, 3.0] {
            let stored = Vec2 { x, y };
            let starts = laid_starts(&with_row(stored, "\"count\": \"2\""));
            let &[source, first, second] = starts.as_slice() else {
                faults.push(format!("{stored:?}: the lines laid start at {starts:?}, not three"));
                continue;
            };
            let due = [source + stored, source + stored * 2.0];
            let found = [first, second];
            if !due.iter().all(|d| found.iter().any(|f| f.distance(*d) < NEAR)) {
                faults.push(format!("{stored:?}: copies start at {found:?}, due at {due:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE FORMULA OF A ROW ALONG ONE AXIS STAYS ITS SPACING: a step of `h` along X keeps `h` as the spacing; a step of
/// `-h` (the row ran back along X) is that formula turned the other way, run against X, a length again.
#[test]
fn the_formula_of_a_row_along_one_axis_stays_its_spacing() {
    let ahead = first_row(&with_row(Vec2 { x: 10.0, y: 0.0 }, "\"count\": \"2\", \"dx\": \"h\""));
    assert_eq!(formula(&ahead.spacing), Some("h"), "{ahead:?}");
    assert_eq!((ahead.direction.from, ahead.direction.way), (RowFrom::AxisX, RowWay::Along));
    let back = first_row(&with_row(Vec2 { x: -10.0, y: 0.0 }, "\"count\": \"2\", \"dx\": \"-h\""));
    assert!(formula(&back.spacing).is_some_and(|text| text.contains('h')), "{back:?}");
    assert_eq!((back.direction.from, back.direction.way), (RowFrom::AxisX, RowWay::Against));
}
