//! THE NUMBERS OF REAL DOCUMENTS EDITED KEEP THEIR REFERENCES: on every file the released program shipped and every
//! private sample of this tree, the numbers a person would type - the length of every extrusion, every parameter, one
//! dimension of each value of every sketch - made 1.1 or 0.9 of themselves in turn; after each, no node that was built
//! goes red and no reference is found by the place it was picked at, and the edit undone gives back the derived data
//! the document opened with. The first number of each document runs every time; every number runs at the tier
//! `release` (`QYMCAD_TIER`). A number a sketch cannot take is refused at the door and passed over. A part built by
//! hand, edited in the middle, adds no failure.

use std::fs;

use qymcad_doc::{
    DimMode, DimensionValue, FeatureField, FeatureKind, FeatureValue, UndoOutcome, ValueInput, ValueKey, evaluate,
};
use qymcad_ops::Specs;
use qymcad_rebuild::{NodeNote, NodeOutcome};
use qymcad_session::{FileOutcome, FileRequest, OpOutcome};

use crate::bench::Bench;
use crate::opened::released_files;

/// Whether this run edits every number of a document, not only its first.
fn every_number() -> bool {
    std::env::var("QYMCAD_TIER").is_ok_and(|tier| tier == "release")
}

/// The numbers of the document a person would type, each with the value it holds: the lengths of the extrusions,
/// the parameters, and one driving dimension of each value of every sketch.
fn edits(bench: &Bench) -> Vec<Edit> {
    let read = bench.session.read();
    let doc = read.doc();
    let evaluation = evaluate(doc.doc(), &Specs);
    let mut keys = Vec::new();
    for node in doc.timeline().in_order() {
        if matches!(node.kind, FeatureKind::Prism(_)) {
            keys.push(ValueKey::Feature(FeatureValue { node: node.id, field: FeatureField::Distance }));
        }
    }
    keys.extend(doc.params().iter().map(|p| ValueKey::Param(p.id)));
    for sketch in doc.sketches().iter() {
        let mut seen: Vec<f64> = Vec::new();
        for constraint in sketch.constraints.iter() {
            let Some(dimension) = constraint.dimension() else { continue };
            if dimension.mode != DimMode::Driving {
                continue;
            }
            let key = ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: constraint.id });
            let Ok(value) = evaluation.number(&key) else { continue };
            if seen.iter().any(|v| (v - value).abs() < 1e-9) {
                continue;
            }
            seen.push(value);
            keys.push(key);
        }
    }
    keys.into_iter()
        .filter_map(|key| evaluation.number(&key).ok().filter(|v| v.abs() > 1e-9).map(|value| Edit { key, value }))
        .collect()
}

/// A number of a document and the value it holds.
struct Edit {
    key: ValueKey,
    value: f64,
}

/// The nodes built and the references found by place, as derived now.
fn standing(bench: &Bench) -> Standing {
    let derived = bench.derived();
    let mut out = Standing { built: Vec::new(), by_place: Vec::new() };
    for (id, node) in derived.nodes() {
        if node.outcome == NodeOutcome::Built {
            out.built.push(*id);
        }
        if node.notes.iter().any(|note| matches!(note, NodeNote::FoundByPlace { .. })) {
            out.by_place.push(*id);
        }
    }
    out
}

/// What a document stands at: its nodes built and the nodes holding a reference found by place.
struct Standing {
    built: Vec<qymcad_doc::Id<qymcad_doc::Node>>,
    by_place: Vec<qymcad_doc::Id<qymcad_doc::Node>>,
}

/// Why `node` stands red: the refusal of its own, or the input it was left without.
fn red(bench: &Bench, node: qymcad_doc::Id<qymcad_doc::Node>) -> String {
    let outcome = bench.derived().node(node).map(|derived| format!("{:?}", derived.outcome));
    format!("{node:?} {}", outcome.unwrap_or_else(|| String::from("gone")))
}

/// What goes wrong when `edit` of the document opened in `bench` is made `factor` of itself and undone.
fn edited_and_back(bench: &mut Bench, edit: &Edit, factor: f64) -> Vec<String> {
    let before = bench.shot();
    let was = standing(bench);
    let says = format!("{:?} {} -> {}", edit.key, edit.value, edit.value * factor);
    let outcome = bench.set(edit.key.clone(), ValueInput::Literal(edit.value * factor));
    bench.settle();
    let mut faults = Vec::new();
    match outcome {
        OpOutcome::Done { .. } => {}
        OpOutcome::Refused(_) | OpOutcome::Unchanged => return faults,
        other @ (OpOutcome::Pending | OpOutcome::Busy) => {
            faults.push(format!("{says}: {other:?}"));
            return faults;
        }
    }
    let now = standing(bench);
    let gone: Vec<String> = was.built.iter().filter(|id| !now.built.contains(id)).map(|id| red(bench, *id)).collect();
    if !gone.is_empty() {
        faults.push(format!("{says}: built before, red now: {}", gone.join("; ")));
    }
    let placed: Vec<_> = now.by_place.iter().filter(|id| !was.by_place.contains(id)).collect();
    if !placed.is_empty() {
        faults.push(format!("{says}: a reference found by place on {placed:?}"));
    }
    if !matches!(bench.session.undo(), UndoOutcome::Undone { .. }) {
        faults.push(format!("{says}: the edit is not undone"));
        return faults;
    }
    bench.settle();
    faults.extend(before.differences(&bench.shot()).into_iter().map(|d| format!("{says}, undone: {d}")));
    faults
}

/// THE NUMBERS OF EVERY REAL DOCUMENT OF ONE SHARE EDITED: every `SHARES`-th document from the `share`-th. All of them
/// in a row, every number of each, took 552 s alone and stood stopped at 1200 s in a full pool.
fn the_documents_of_the_share_keep_their_references(share: usize) {
    let mut faults = Vec::new();
    for file in released_files().into_iter().skip(share).step_by(SHARES) {
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut bench = Bench::new(&format!("real-edits-{name}"));
        let copy = bench.folder().join(&name);
        fs::copy(&file, &copy).expect("a copy of the file");
        assert!(matches!(bench.session.file(FileRequest::Open(copy)), FileOutcome::Started(_)), "{name}");
        bench.settle();
        // built once by the operations of this build: the opening shows the bodies the released kernel kept, in its
        // names, and an undo gives back what the operations build
        bench.built_anew();
        let list = edits(&bench);
        let taken = if every_number() { list.len() } else { list.len().min(1) };
        if taken == 0 {
            faults.push(format!("{name}: GUARD: no number to edit"));
        }
        for (place, edit) in list.iter().take(taken).enumerate() {
            let factor = if place % 2 == 0 { 1.1 } else { 0.9 };
            faults.extend(edited_and_back(&mut bench, edit, factor).into_iter().map(|f| format!("{name}: {f}")));
        }
    }
    assert!(faults.is_empty(), "{} faults:\n  {}", faults.len(), faults.join("\n  "));
}

/// The checks of the shares, one a share, from one list: [`SHARES`] is the length of the list.
macro_rules! shares {
    ($($name:ident = $share:expr),* $(,)?) => {
        /// How many checks the documents are dealt into.
        const SHARES: usize = [$($share),*].len();
        $(
            #[test]
            fn $name() {
                the_documents_of_the_share_keep_their_references($share);
            }
        )*
    };
}

shares! {
    the_numbers_of_every_real_document_edited_keep_their_references_and_undo_gives_it_back_share_0 = 0,
    the_numbers_of_every_real_document_edited_keep_their_references_and_undo_gives_it_back_share_1 = 1,
    the_numbers_of_every_real_document_edited_keep_their_references_and_undo_gives_it_back_share_2 = 2,
    the_numbers_of_every_real_document_edited_keep_their_references_and_undo_gives_it_back_share_3 = 3,
    the_numbers_of_every_real_document_edited_keep_their_references_and_undo_gives_it_back_share_4 = 4,
    the_numbers_of_every_real_document_edited_keep_their_references_and_undo_gives_it_back_share_5 = 5,
}

/// AN EDIT IN THE MIDDLE OF A BUILT PART ADDS NO FAILURE: a plate 60 x 40 pushed up 14, its four upright edges rounded
/// R3, a hole of 8 drilled 5 into the middle of its top; a corner of its sketch dragged 1.5 along X. No node fails that
/// did not fail before.
#[test]
fn an_edit_in_the_middle_of_a_built_part_adds_no_failure() {
    let mut bench = Bench::new("edit-in-the-middle");
    let sketch = bench.sketch();
    bench.rect(
        sketch,
        crate::bench::Rect { centre: qymcad_math::Point2::ORIGIN, half: qymcad_math::Vec2 { x: 30.0, y: 20.0 } },
    );
    let plate = bench.extrude(sketch, 14.0);
    let upright = bench.upright_edges(plate);
    let rounded = bench.feature(FeatureKind::Fillet(qymcad_doc::FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
        source: Bench::body_ref(plate),
        edges: qymcad_doc::TopoRef::picks(upright),
        radius: qymcad_doc::Value::literal(3.0),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: qymcad_doc::Value::literal(1.0),
    }));
    let top = bench.face_towards(rounded, crate::bench::UP);
    let _hole = bench.feature(FeatureKind::Hole(qymcad_doc::HoleFeature {
        source: Bench::body_ref(rounded),
        place: qymcad_doc::HolePlace::Face {
            face: qymcad_doc::TopoRef::one(bench.pick(rounded, top)),
            shift: qymcad_doc::HoleShift { u: qymcad_doc::Value::literal(0.0), v: qymcad_doc::Value::literal(0.0) },
        },
        diameter: qymcad_doc::Value::literal(8.0),
        depth: qymcad_doc::Value::literal(5.0),
        shape: qymcad_doc::HoleShape::Simple,
    }));
    bench.settle();
    let before = bench.failed_nodes();
    let corner = bench
        .sketch_held(sketch)
        .points
        .iter()
        .find(|p| p.at.distance(qymcad_math::Point2 { x: 30.0, y: 20.0 }) < 1e-9)
        .map(|p| p.id)
        .expect("a corner of the plate");
    bench.run(&qymcad_ops::OpRequest::Sketch(qymcad_ops::SketchOp::DragPoints(qymcad_ops::DragPoints {
        sketch,
        grip: vec![corner],
        to: qymcad_math::Point2 { x: 31.5, y: 20.0 },
    })));
    bench.settle();
    let after = bench.newly_failed(&before);
    assert!(after.is_empty(), "the corner dragged 1.5 failed {after:#?}, which stood built before");
}
