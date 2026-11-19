//! THE KEY OF A DOCUMENT COSTS LESS THAN WRITING IT, AND A STEP PAYS ONLY FOR WHAT IT TOUCHED: on a document of a
//! thousand parameters the key taken from scratch is cheaper than the text of the file, since the records are fed to
//! the hash and no text is made; a step that writes the title of the document reuses the key of the parameters and
//! costs less than half of a key from scratch. Both are compared in the same run, the fastest of ten each: noise only
//! ever makes a measurement slower, so the fastest is the nearest to the cost and does not depend on the machine.

use std::time::{Duration, Instant};

use super::fixture::{Plain, start, step};
use qymcad_doc::{History, Producer, ValueInput, add_param, to_file, to_ron};
use qymcad_value::Ident;

/// How many parameters the document holds.
const PARAMS: usize = 1000;

/// How many times each cost is measured; the fastest is kept.
const TRIES: usize = 10;

/// The fastest of [`TRIES`] runs of `work`.
fn fastest(work: &mut dyn FnMut()) -> Duration {
    (0..TRIES)
        .map(|_| {
            let started = Instant::now();
            work();
            started.elapsed()
        })
        .min()
        .unwrap_or(Duration::MAX)
}

/// The fixture with [`PARAMS`] parameters more, added as one step.
fn big() -> History {
    let mut history = start();
    let added = history.run::<()>(step("parameters"), &Plain, &mut |edit| {
        for k in 0..PARAMS {
            let name = Ident::new(&format!("p{k}")).expect("a name");
            let _param = add_param(edit, name, ValueInput::Literal(1.0), &Plain)?;
        }
        Ok(())
    });
    added.expect("the parameters are added");
    history
}

#[test]
fn the_key_costs_less_than_the_text_and_a_step_pays_only_for_the_store_it_wrote() {
    let mut history = big();
    let producer = Producer { build: "probe".to_owned() };
    let key = fastest(&mut || {
        std::hint::black_box(history.head().doc.authored_key());
    });
    let text = fastest(&mut || {
        let file = to_file(&history.head().doc, &producer, history.ids());
        std::hint::black_box(to_ron(&file).expect("the document is written"));
    });
    let mut title = 0;
    let commit = fastest(&mut || {
        title += 1;
        let written = history.run::<()>(step("title"), &Plain, &mut |edit| {
            edit.meta().title = format!("title {title}");
            Ok(())
        });
        written.expect("the title is written");
    });
    assert!(key < text, "the key of {PARAMS} parameters took {key:?}, writing the document {text:?}");
    assert!(commit * 2 < key, "a step writing the title took {commit:?}, a key from scratch {key:?}");
}

/// How many lines the big sketch holds.
const LINES: u32 = 70_000;

/// The fixture with a sketch of [`LINES`] lines more, each on two points of its own, added as one step: the history
/// and the sketch.
struct BigSketch {
    history: History,
    sketch: qymcad_doc::Id<qymcad_doc::SketchRec>,
}

/// One line of the big sketch: its two points, the line, and the height it runs along.
struct Laid {
    start: qymcad_doc::Id<qymcad_doc::SketchPointRec>,
    end: qymcad_doc::Id<qymcad_doc::SketchPointRec>,
    line: qymcad_doc::Id<qymcad_doc::EntityRec>,
    y: f64,
}

fn big_sketch() -> BigSketch {
    let mut history = start();
    let mut sketch = None;
    let added = history.run::<()>(step("sketch"), &Plain, &mut |edit| {
        let id = super::fixture::sketch(edit);
        // a sketch stands in the timeline: held by a node of a part, as every sketch of a document is
        let part = edit
            .view()
            .as_view()
            .components()
            .store()
            .iter()
            .find(|c| c.kind == qymcad_doc::ComponentKind::Part)
            .map(|c| c.id)
            .expect("a part of the fixture");
        super::fixture::node(edit, qymcad_doc::FeatureKind::Sketch(id), part);
        let made: Vec<Laid> = (0..LINES)
            .map(|k| Laid { start: edit.new_id(), end: edit.new_id(), line: edit.new_id(), y: f64::from(k) })
            .collect();
        let mut sketches = edit.sketches();
        let held = sketches.get_mut(id).expect("the sketch");
        for laid in &made {
            let mut points = qymcad_doc::StoreEdit::over(&mut held.points);
            points.insert(qymcad_doc::SketchPointRec::drawn(laid.start, qymcad_math::Point2 { x: 0.0, y: laid.y }))?;
            points.insert(qymcad_doc::SketchPointRec::drawn(laid.end, qymcad_math::Point2 { x: 10.0, y: laid.y }))?;
            qymcad_doc::StoreEdit::over(&mut held.entities).insert(qymcad_doc::EntityRec {
                id: laid.line,
                kind: qymcad_doc::EntityKind::Line(qymcad_doc::LinePoints { start: laid.start, end: laid.end }),
                usage: qymcad_doc::EntityUse::Geometry,
            })?;
        }
        sketch = Some(id);
        Ok(())
    });
    added.expect("the sketch is added");
    BigSketch { history, sketch: sketch.expect("the sketch made") }
}

/// THE KEY OF A SKETCH OF SEVENTY THOUSAND LINES COSTS LESS THAN WRITING IT, AND A POINT MOVED LESS STILL: the key of
/// a document holding one sketch of 70 000 lines, from scratch, is cheaper than the text of its file; a step moving one
/// point of that sketch, as a frame of a drag does, costs less than the text too.
#[test]
fn the_key_of_a_sketch_of_seventy_thousand_lines_costs_less_than_writing_it() {
    let BigSketch { mut history, sketch } = big_sketch();
    let producer = Producer { build: "probe".to_owned() };
    let key = fastest(&mut || {
        std::hint::black_box(history.head().doc.authored_key());
    });
    let text = fastest(&mut || {
        let file = to_file(&history.head().doc, &producer, history.ids());
        std::hint::black_box(to_ron(&file).expect("the document is written"));
    });
    let point = history.head().doc.view().sketch(sketch).and_then(|s| s.points.ids().nth(10)).expect("a point");
    let mut x = 0.0;
    let moved = fastest(&mut || {
        x += 1.0;
        let written = history.run::<()>(step("drag"), &Plain, &mut |edit| {
            if let Some(held) = edit.sketches().get_mut(sketch)
                && let Some(p) = qymcad_doc::StoreEdit::over(&mut held.points).get_mut(point)
            {
                p.at.x = x;
            }
            Ok(())
        });
        written.expect("the point is moved");
    });
    assert!(key < text, "the key of {LINES} lines took {key:?}, writing the document {text:?}");
    assert!(moved < text, "a step moving one point took {moved:?}, writing the document {text:?}");
}
