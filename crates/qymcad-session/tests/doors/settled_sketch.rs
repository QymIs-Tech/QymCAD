//! A SKETCH IS BUILT AS ITS CONSTRAINTS PLACE IT, AND THE DOCUMENT IS LEFT AS IT WAS SAVED: a block 40 x 40 x 20 with
//! a notch 5 x 10 cut through it at its left wall, the left side of the notch collinear with a construction line held
//! at x = -20. The file is written with the two points of that side 0.9 um off the line, as the file of the report
//! held them; opened in a later run, clean, and the depth of the cut made 30 as a person sets it, the notch is open
//! through the wall - the block holds 32 000 - 1 000 mm^3, not 0.18 mm^3 more of a film - while the points in the
//! document stand where the file put them.
//!
//! Reported behaviour: a cut placed right along a face left no gap where one was expected, a film a fraction of a
//! micron thick standing in the wall; the sketch had been saved with its points 0.3 um off its constraints.

use std::fmt::Write as _;

use qymcad_doc::{ConstraintKind, EntityKind, EntityUse, Extent, SketchRec, Target, Value};
use qymcad_math::{Point2, Vec2, Vec3};
use qymcad_ops::{AddConstraint, HeldTie, LineBy, OpRequest, Shape, SketchOp, Spot};
use qymcad_session::{Dirty, FileOutcome, FileRequest};

use crate::bench::{Bench, Rect, curves, points};
use crate::opened::{BundleCopy, Entry, rewritten};

/// How far the points of the side are put off their line in the file, mm.
const OFF: f64 = 0.0009;

/// The block with the notch saved: its file, the sketch of the notch, its cut and the part.
struct Saved {
    path: std::path::PathBuf,
    sketch: qymcad_doc::Id<SketchRec>,
    notch: qymcad_doc::Id<qymcad_doc::Node>,
    part: qymcad_doc::Id<qymcad_doc::ComponentRec>,
}

/// The block with the notch, saved.
fn saved(bench: &mut Bench) -> Saved {
    let part = bench.part();
    let _block = bench.block(Vec3 { x: 40.0, y: 40.0, z: 20.0 });
    let sketch = bench.sketch();
    let aux = Shape::Line(LineBy {
        from: Spot::At(Point2 { x: -20.0, y: -15.0 }),
        to: Spot::At(Point2 { x: -20.0, y: 15.0 }),
    });
    let made = bench.draw_as(sketch, aux, EntityUse::Construction);
    let line = curves(&made)[0];
    for point in points(&made) {
        let fixed = ConstraintKind::Fixed { point };
        let _held = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
            sketch,
            kind: fixed,
            if_held: HeldTie::Refused,
        })));
    }
    bench.rect(sketch, Rect { centre: Point2 { x: -17.5, y: 0.0 }, half: Vec2 { x: 2.5, y: 5.0 } });
    let held = bench.sketch_held(sketch);
    let aux = held
        .entities
        .get(line)
        .and_then(|e| if let EntityKind::Line(ends) = e.kind { Some(ends) } else { None })
        .expect("the construction line");
    let side = held
        .entities
        .iter()
        .filter(|e| e.id != line)
        .find_map(|e| {
            let EntityKind::Line(ends) = e.kind else { return None };
            let at = |p| held.point_at(p);
            let both = [at(ends.start), at(ends.end)];
            both.iter().all(|p| p.is_some_and(|p| (p.x + 20.0).abs() < 1e-9)).then_some(ends)
        })
        .expect("the left side of the notch");
    let collinear = ConstraintKind::Collinear { first: aux, second: side };
    let _held = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
        sketch,
        kind: collinear,
        if_held: HeldTie::Refused,
    })));
    let held = bench.sketch_held(sketch);
    let fixed = held.constraints.iter().filter(|c| matches!(c.kind, ConstraintKind::Fixed { .. })).count();
    let collinear = held.constraints.iter().filter(|c| matches!(c.kind, ConstraintKind::Collinear { .. })).count();
    assert!(
        fixed == 2 && collinear == 1,
        "GUARD: the line is fixed and the side collinear with it: {fixed}, {collinear}"
    );
    let notch =
        bench.prism(sketch, Extent::Length { value: Value::literal(25.0) }, qymcad_doc::Combine::Cut(Target::PartBody));
    bench.settle();
    let path = bench.folder().join("notch.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)));
    bench.settle();
    Saved { path, sketch, notch, part }
}

/// The text of a document with every point standing at x -20 and y -5 or 5 - the two points of the side of the notch,
/// no other point of the block stands there - put [`OFF`] along X; and how many were. Only the place of a point
/// (`at: (`) moves: the box a contour keeps of its place has a corner there too and stays as saved.
fn knocked_off(text: &str) -> Knocked {
    let mut out = String::with_capacity(text.len());
    let mut count = 0;
    let mut rest = text;
    while let Some(at) = rest.find("x: -20.0,") {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let after = &from["x: -20.0,".len()..];
        let next = after.trim_start();
        let of_a_point = before.trim_end().ends_with("at: (");
        if of_a_point && (next.starts_with("y: -5.0,") || next.starts_with("y: 5.0,")) {
            let _written = write!(out, "x: {},", -20.0 + OFF);
            count += 1;
        } else {
            out.push_str("x: -20.0,");
        }
        rest = after;
    }
    out.push_str(rest);
    Knocked { text: out, count }
}

/// The text of a document with points put off, and how many were.
struct Knocked {
    text: String,
    count: usize,
}

#[test]
fn a_sketch_saved_off_its_constraints_is_built_solved_and_the_document_left_as_saved() {
    let mut first = Bench::new("ported-settled-sketch");
    let Saved { path, sketch, notch, part } = saved(&mut first);
    let knocked = first.folder().join("notch-knocked.qcad");
    rewritten(&BundleCopy { from: path, to: knocked.clone() }, &|entry: &Entry| {
        let knocked = knocked_off(&entry.document()?);
        assert_eq!(knocked.count, 2, "GUARD: the file holds the two points of the side at x -20, y -5 and 5");
        Some(knocked.text.into_bytes())
    });
    let mut bench = first.opened_next_run(knocked);
    let opened_clean = bench.session.read().dirty() == Dirty::Clean;
    // the cut made 30 deep as a person sets it: the block is built again below the sketch of the notch
    bench.height(notch, 30.0);
    bench.settle();
    let off: Vec<f64> =
        bench.sketch_held(sketch).points.iter().map(|p| p.at.x + 20.0).filter(|dx| (dx - OFF).abs() < 1e-12).collect();
    let volume = bench.part_volume(part);
    assert_eq!(off.len(), 2, "GUARD: the two points of the side stand {OFF} off in the document as the file has them");
    assert!(opened_clean, "the document opened was edited before anything was done to it");
    assert!((volume - 31_000.0).abs() < 0.05, "the block holds {volume} mm^3: a film stands in the wall");
}
