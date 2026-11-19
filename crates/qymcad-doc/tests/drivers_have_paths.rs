//! A DRIVER SAYS WHERE IT COMES FROM AND IS FOUND BY WHAT IT IS CALLED OR WHERE IT STANDS.
//!
//! In the sound document of `tests/audit/fixture.rs`, with an assembly `Unit` holding a part `Cover` whose sketch is
//! `Outline`: a sketch dimension's path is its part then its sketch, a node's number is its part then its node, a
//! datum's number its part then its datum, and a value deep in a subassembly carries the whole chain from below the
//! top assembly down. A query finds a value by a name on its path, and a name starting with the query ranks above a
//! path holding it.

use qymcad_doc::*;
use qymcad_kernel_port::{NameSource, NewName};
use qymcad_math::{Placement, Point2, Rgb, Unit3, Vec3};
use qymcad_phrase::{Phrase, key};
use qymcad_value::Ident;

#[path = "common/wide.rs"]
mod wide;

use wide::Wide;

#[expect(dead_code, reason = "the fixture is shared with the document check; these probes read part of its ids")]
#[path = "audit/fixture.rs"]
mod fixture;

use fixture::{Calm, Ids, component, sound, step_name};

fn ident(text: &str) -> Ident {
    Ident::new(text).expect("a name")
}

/// The records of the nested branch.
#[derive(Clone, Copy)]
struct Nested {
    unit: Id<ComponentRec>,
    cover: Id<ComponentRec>,
    outline: Id<SketchRec>,
}

/// The first dimension of `sketch`.
fn dimension_of(view: DocView<'_>, sketch: Id<SketchRec>) -> ValueKey {
    value_keys(&view)
        .map(|keyed| keyed.key)
        .find(|key| matches!(key, ValueKey::Dimension(at) if at.sketch == sketch))
        .expect("a dimension of the sketch")
}

/// Grows the sound document by the nested branch and names a value of each kind of holder.
fn named(edit: &mut Edit<'_>, ids: &Ids) -> Result<Nested, Refusal> {
    let root = edit.view().root();
    let unit = component(edit, root, ComponentKind::Assembly);
    edit.components().set_name(unit, Name::Given("Unit".to_owned()))?;
    let cover = component(edit, unit, ComponentKind::Part);
    edit.components().set_name(cover, Name::Given("Cover".to_owned()))?;
    let outline = fixture::sketch(edit, cover, SketchPlane::World(BasePlane::Xz)).sketch;
    if let Some(sketch) = edit.sketches().get_mut(outline) {
        sketch.name = Name::Given("Outline".to_owned());
    }
    let len = dimension_of(*edit.view(), ids.sketch.sketch);
    let _len = name_value(edit, len, ident("len"))?;
    let depth = ValueKey::Feature(FeatureValue { node: ids.prism, field: FeatureField::Distance });
    let _depth = name_value(edit, depth, ident("depth"))?;
    let off = ValueKey::Datum(DatumValue::Plane { datum: ids.plane, field: DatumNumber::Offset });
    let _off = name_value(edit, off, ident("off"))?;
    let gap = dimension_of(*edit.view(), outline);
    let _gap = name_value(edit, gap, ident("gap"))?;
    let _cover_gap = add_param(edit, ident("cover_gap"), ValueInput::Literal(1.0), &Wide)?;
    Ok(Nested { unit, cover, outline })
}

/// A step of a path.
fn step(item: AnyId, name: &str) -> DriverStep {
    DriverStep { item, name: Name::Given(name.to_owned()) }
}

/// A named value and the path it must carry.
struct PathRow {
    name: &'static str,
    path: Vec<DriverStep>,
}

#[test]
fn every_named_value_carries_the_path_from_below_the_top_assembly_to_its_record() {
    let mut sound = sound();
    let ids = &sound.ids;
    let ran = sound.history.run(step_name(), &Calm, &mut |edit| named(edit, ids));
    let nested = ran.expect("the nested branch is sound").applied;
    let part = step(AnyId::Component(ids.part_a), "component");
    let rows = [
        PathRow { name: "len", path: vec![part.clone(), step(AnyId::Sketch(ids.sketch.sketch), "sketch")] },
        PathRow { name: "depth", path: vec![part.clone(), step(AnyId::Node(ids.prism), "node")] },
        PathRow { name: "off", path: vec![part, step(AnyId::Plane(ids.plane), "plane")] },
        PathRow {
            name: "gap",
            path: vec![
                step(AnyId::Component(nested.unit), "Unit"),
                step(AnyId::Component(nested.cover), "Cover"),
                step(AnyId::Sketch(nested.outline), "Outline"),
            ],
        },
        PathRow { name: "cover_gap", path: Vec::new() },
    ];
    let view = sound.history.head().view();
    let drivers = drivers(&view, &evaluate(view.doc(), &Wide), &Wide);
    let mut faults = Vec::new();
    for row in rows {
        match drivers.iter().find(|driver| driver.name == ident(row.name)) {
            Some(driver) if driver.path.steps == row.path => {}
            Some(driver) => faults.push(format!("{}: {:?} where {:?} was wanted", row.name, driver.path, row.path)),
            None => faults.push(format!("{}: not among the drivers", row.name)),
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A query and the names it must list, best first.
struct QueryRow {
    query: &'static str,
    want: &'static [&'static str],
}

const QUERIES: [QueryRow; 6] = [
    // the name of an assembly on the path finds the value deep in it
    QueryRow { query: "unit", want: &["gap"] },
    // the name of the sketch it stands in
    QueryRow { query: "outline", want: &["gap"] },
    // a name starting with the query ranks above a path holding it, whatever the order of the list
    QueryRow { query: "cover", want: &["cover_gap", "gap"] },
    // a name holding the query ranks above a path holding it
    QueryRow { query: "gap", want: &["gap", "cover_gap"] },
    // the start of a name finds that name alone
    QueryRow { query: "dep", want: &["depth"] },
    QueryRow { query: "nothing like it", want: &[] },
];

#[test]
fn a_driver_is_found_by_its_name_and_by_the_names_on_its_path() {
    let mut sound = sound();
    let ids = &sound.ids;
    sound.history.run(step_name(), &Calm, &mut |edit| named(edit, ids)).expect("the nested branch is sound");
    let view = sound.history.head().view();
    let rows = drivers(&view, &evaluate(view.doc(), &Wide), &Wide);
    let mut faults = Vec::new();
    for row in QUERIES {
        let found = drivers_matching(&rows, row.query);
        let got: Vec<&str> = found.into_iter().map(|driver| driver.name.as_str()).collect();
        if got != row.want {
            faults.push(format!("{:?}: {got:?} where {:?} was wanted", row.query, row.want));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
