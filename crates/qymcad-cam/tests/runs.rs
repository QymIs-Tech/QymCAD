//! THE CAM SECTION OVER ANY RUN OF OPERATIONS: bringing parts in, bringing one in again and taking one out, in any
//! order, on any bodies, keep after every step: one part per body of the CAD, ids never given twice, the side files of
//! the add-on's section exactly the copies of the parts, its main bytes the section read back; a refused operation
//! changes nothing and is refused exactly when its check says so. The bytes of a section read back as written, and
//! bytes of a later version or no section are refused in words.

use std::collections::BTreeSet;
use std::sync::Arc;

use proptest::prelude::*;
use qymcad_cam::{
    Bring, CamOp, CamRefusal, CamSection, CopyHeld, ImportAsk, PartCopyId, PartSource, ReimportAsk, RemoveAsk,
    SECTION_VERSION, apply, check, copy_name, read_section, write_section,
};
use qymcad_doc::{BodyRef, BodySlot, ComponentRec, Id, IdAlloc, Name, Node, Section};
use qymcad_math::Bits128;

/// The bodies of the CAD the runs bring in: four bodies of two parts.
struct World {
    bodies: Vec<PartSource>,
}

impl World {
    fn new() -> World {
        let mut ids = IdAlloc::past(1, None);
        let parts: Vec<Id<ComponentRec>> = (0..2).map(|_| ids.fresh()).collect();
        let nodes: Vec<Id<Node>> = (0..4).map(|_| ids.fresh()).collect();
        let bodies = nodes
            .iter()
            .enumerate()
            .map(|(place, node)| PartSource {
                component: parts[place % 2],
                body: BodyRef { node: *node, slot: BodySlot { index: 0 } },
            })
            .collect();
        World { bodies }
    }

    /// The body of the world `draw` names, brought in with its shape and recipe.
    fn bring(&self, draw: BodyDraw) -> Bring {
        let BodyDraw { which, shape, recipe } = draw;
        let source = self.bodies[which % self.bodies.len()];
        Bring {
            source,
            name: Name::Given(format!("Part {which}")),
            recipe: Bits128::of(u128::from(recipe)),
            copy: CopyHeld::Taken(Arc::from(vec![shape; usize::from(shape % 3)])),
            placed: qymcad_math::Placement::shift(qymcad_math::Vec3 { x: f64::from(recipe), y: 0.0, z: 0.0 }),
        }
    }
}

/// One operation drawn: what it is and the numbers it is made of.
#[derive(Clone, Debug)]
enum OpDraw {
    /// Bodies by their place in the world, each with a shape and a recipe.
    Import(Vec<BodyDraw>),
    /// A part by its place among the parts (or past them), with a shape and a recipe.
    Reimport { id: u64, body: BodyDraw },
    /// A part by its place among the parts (or past them).
    Remove { id: u64 },
}

/// A body drawn.
#[derive(Clone, Copy, Debug)]
struct BodyDraw {
    which: usize,
    shape: u8,
    recipe: u8,
}

fn body_draw() -> impl Strategy<Value = BodyDraw> {
    (0usize..4, 0u8..6, 0u8..3).prop_map(|(which, shape, recipe)| BodyDraw { which, shape, recipe })
}

fn op_draw() -> impl Strategy<Value = OpDraw> {
    prop_oneof![
        prop::collection::vec(body_draw(), 0..3).prop_map(OpDraw::Import),
        (0u64..6, body_draw()).prop_map(|(id, body)| OpDraw::Reimport { id, body }),
        (0u64..6).prop_map(|id| OpDraw::Remove { id }),
    ]
}

/// The operation of a draw.
fn op_of(world: &World, section: &CamSection, draw: &OpDraw) -> CamOp {
    let bring = |b: &BodyDraw| world.bring(*b);
    match draw {
        OpDraw::Import(bodies) => CamOp::Import(ImportAsk { bodies: bodies.iter().map(bring).collect() }),
        OpDraw::Reimport { id, body } => CamOp::Reimport(ReimportAsk { part: pick(section, *id), body: bring(body) }),
        OpDraw::Remove { id } => CamOp::Remove(RemoveAsk { part: pick(section, *id) }),
    }
}

/// A part of the section by the place `place` among its parts, or the id no part holds yet when there is none there.
fn pick(section: &CamSection, place: u64) -> PartCopyId {
    let held: Vec<PartCopyId> = section.parts().map(|entry| entry.id).collect();
    usize::try_from(place).ok().and_then(|place| held.get(place).copied()).unwrap_or_else(|| section.next())
}

proptest! {
    #[test]
    fn any_run_of_operations_keeps_the_section_whole_after_every_step(
        draws in prop::collection::vec(op_draw(), 0..12),
    ) {
        let world = World::new();
        let mut section = CamSection::default();
        let mut files = Section::default();
        let mut given: BTreeSet<PartCopyId> = BTreeSet::new();
        for draw in &draws {
            let op = op_of(&world, &section, draw);
            let checked = check(&section, &op);
            match apply(&section, &op) {
                Ok(applied) => {
                    prop_assert_eq!(checked, None, "applied though its check refused");
                    files = files.changed(&applied.change);
                    section = applied.section;
                    for made in &applied.made {
                        if matches!(op, CamOp::Import(_)) {
                            prop_assert!(given.insert(*made), "the id {made:?} was given twice");
                        }
                    }
                }
                Err(refusal) => prop_assert_eq!(Some(refusal), checked, "refused for another reason than its check"),
            }
            // the invariants after every step
            let bodies: Vec<BodyRef> = section.parts().map(|entry| entry.part.source.body).collect();
            let distinct: BTreeSet<BodyRef> = bodies.iter().copied().collect();
            prop_assert_eq!(bodies.len(), distinct.len(), "two parts of one body");
            prop_assert!(section.whole(), "the section does not hold its invariants");
            let wanted: BTreeSet<String> = section
                .parts()
                .map(|entry| copy_name(entry.id, entry.part.imports).expect("a name").as_str().to_owned())
                .collect();
            let held: BTreeSet<String> = files.sides().map(|side| side.name.as_str().to_owned()).collect();
            prop_assert_eq!(&held, &wanted, "the side files are not the copies of the parts");
            let read = read_section(files.main());
            prop_assert_eq!(read, Ok(section.clone()), "the main bytes do not read back");
        }
    }
}

#[test]
fn bringing_in_again_the_same_shape_and_recipe_is_refused_as_unchanged_and_another_shape_is_taken() {
    let world = World::new();
    let brought = apply(
        &CamSection::default(),
        &CamOp::Import(ImportAsk { bodies: vec![world.bring(BodyDraw { which: 0, shape: 4, recipe: 1 })] }),
    )
    .expect("brought in");
    let part = brought.made[0];
    let same = CamOp::Reimport(ReimportAsk { part, body: world.bring(BodyDraw { which: 0, shape: 4, recipe: 1 }) });
    assert_eq!(check(&brought.section, &same), Some(CamRefusal::Unchanged { part }));
    // another recipe, the same shape: rebuilt only, refused as unchanged
    let rebuilt = CamOp::Reimport(ReimportAsk { part, body: world.bring(BodyDraw { which: 0, shape: 4, recipe: 2 }) });
    assert_eq!(check(&brought.section, &rebuilt), Some(CamRefusal::Unchanged { part }));
    let other = CamOp::Reimport(ReimportAsk { part, body: world.bring(BodyDraw { which: 0, shape: 5, recipe: 2 }) });
    let again = apply(&brought.section, &other).expect("another shape is brought in again");
    assert_eq!(again.section.part(part).map(|held| held.imports), Some(2));
    assert_eq!(again.change.drop, vec![copy_name(part, 1).expect("a name")], "the old copy goes");
    assert_eq!(
        again.change.put.iter().map(|put| put.name.clone()).collect::<Vec<_>>(),
        vec![copy_name(part, 2).expect("a name")]
    );
}

#[test]
fn the_bytes_of_a_section_are_refused_when_they_are_none_or_of_a_later_version() {
    assert_eq!(read_section(b""), Ok(CamSection::default()), "no bytes are the empty section");
    assert_eq!(read_section(b"not a section"), Err(CamRefusal::Unreadable));
    let later = format!("(version: {}, section: (parts: {{}}, next: 0))", SECTION_VERSION + 1);
    assert_eq!(
        read_section(later.as_bytes()),
        Err(CamRefusal::Newer { found: SECTION_VERSION + 1, reads: SECTION_VERSION })
    );
    // a section whose ids, bodies or counts do not hold is refused where it enters: a section of two parts as written,
    // then one field of its text broken
    let world = World::new();
    let two = vec![
        world.bring(BodyDraw { which: 0, shape: 1, recipe: 0 }),
        world.bring(BodyDraw { which: 1, shape: 1, recipe: 0 }),
    ];
    let applied = apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies: two })).expect("two parts");
    let text = String::from_utf8(applied.change.main.to_vec()).expect("text");
    assert_eq!(read_section(text.as_bytes()), Ok(applied.section.clone()), "the whole section reads");
    let nodes: Vec<&str> = text
        .match_indices("node: ")
        .map(|(at, _)| &text[at + 6..])
        .map(|rest| rest.split(|c: char| !c.is_ascii_digit()).next().unwrap_or(""))
        .collect();
    assert_eq!(nodes.len(), 2, "two bodies in {text}");
    let second_node = text.rfind(&format!("node: {}", nodes[1])).expect("the second node");
    let one_body = format!("{}node: {}{}", &text[..second_node], nodes[0], &text[second_node + 6 + nodes[1].len()..]);
    for broken in [text.replacen("next: 2", "next: 1", 1), one_body, text.replacen("imports: 1", "imports: 0", 1)] {
        assert_ne!(broken, text, "the text was broken");
        assert_eq!(read_section(broken.as_bytes()), Err(CamRefusal::Unreadable), "read: {broken}");
    }
    let written = write_section(&CamSection::default()).expect("written");
    assert_eq!(read_section(&written), Ok(CamSection::default()));
}

#[test]
fn a_copy_not_taken_yet_is_judged_by_its_sources_and_not_applied() {
    let world = World::new();
    let pending =
        |which: usize| Bring { copy: CopyHeld::Pending, ..world.bring(BodyDraw { which, shape: 1, recipe: 0 }) };
    let brought = apply(
        &CamSection::default(),
        &CamOp::Import(ImportAsk { bodies: vec![world.bring(BodyDraw { which: 0, shape: 1, recipe: 0 })] }),
    )
    .expect("brought in");
    let part = brought.made[0];
    // the sources alone: a body not brought in passes, one brought in is refused, one named twice is refused
    let fresh = CamOp::Import(ImportAsk { bodies: vec![pending(1)] });
    assert_eq!(check(&brought.section, &fresh), None);
    assert_eq!(apply(&brought.section, &fresh), Err(CamRefusal::NoShape), "applied with no copy taken");
    let held = CamOp::Import(ImportAsk { bodies: vec![pending(0)] });
    assert_eq!(check(&brought.section, &held), Some(CamRefusal::AlreadyImported { part }));
    let twice = CamOp::Import(ImportAsk { bodies: vec![pending(1), pending(1)] });
    assert_eq!(check(&brought.section, &twice), Some(CamRefusal::Twice));
    // bringing in again with no copy: whether it changed is told when the copy is taken
    let again = CamOp::Reimport(ReimportAsk { part, body: pending(0) });
    assert_eq!(check(&brought.section, &again), None);
    assert_eq!(apply(&brought.section, &again), Err(CamRefusal::NoShape));
}

/// The text of a section written now, as version 1 wrote it: every part's `placed` taken out, the version 1.
fn as_version_one(text: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut skipping: Option<usize> = None;
    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        if let Some(depth) = skipping {
            if indent == depth && line.trim_start().starts_with(')') {
                skipping = None;
            }
            continue;
        }
        if line.trim_start().starts_with("placed: (") && !line.trim_end().ends_with("),") {
            skipping = Some(indent);
            continue;
        }
        if line.trim_start().starts_with("placed:") {
            continue;
        }
        out.push(line);
    }
    out.join("\n").replacen(&format!("version: {SECTION_VERSION}"), "version: 1", 1)
}

proptest! {
    /// A SECTION OF VERSION 1 READS AS ITS PARTS LAID IN THE FRAME OF THEIR BODIES: any parts brought in, written now,
    /// then written as version 1 wrote them (no place kept), read back as the same parts, every one placed at the
    /// origin, the ids and counts as they were.
    #[test]
    fn a_section_of_version_one_reads_with_every_part_laid_in_the_frame_of_its_body(
        draws in prop::collection::vec(body_draw(), 1..4),
    ) {
        let world = World::new();
        let mut bodies: Vec<Bring> = Vec::new();
        for draw in draws {
            // a shape of one byte at least: a copy of no bytes is no shape, refused as such, and the step is read over
            // parts that came in
            let bring = world.bring(BodyDraw { shape: draw.shape * 3 + 1, ..draw });
            if !bodies.iter().any(|held| held.source.body == bring.source.body) {
                bodies.push(bring);
            }
        }
        let applied = apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies })).expect("brought in");
        let text = String::from_utf8(applied.change.main.to_vec()).expect("text");
        let old = as_version_one(&text);
        prop_assert!(!old.contains("placed"), "the place was not taken out: {old}");
        let read = read_section(old.as_bytes()).expect("a section of version 1 reads");
        prop_assert_eq!(read.parts().count(), applied.section.parts().count());
        for (was, now) in applied.section.parts().zip(read.parts()) {
            prop_assert_eq!(was.id, now.id);
            prop_assert_eq!(was.part.source, now.part.source);
            prop_assert_eq!(was.part.imports, now.part.imports);
            prop_assert_eq!(now.part.placed, qymcad_math::Placement::IDENTITY, "a part of version 1 placed elsewhere");
        }
        prop_assert_eq!(read.next(), applied.section.next(), "the next id moved");
    }
}
