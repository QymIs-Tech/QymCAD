//! NAMES THROUGH AN EDIT OF AN EXAMPLE: a dimension of a sketch of a shipped example changed, the rebuild follows.
//!
//! - A blend is named after the edge it was picked on: on the case a width by +10% renamed eight faces of the chamfer
//!   5341 that did not move; on the filter a dimension by -10% merges walls of one cut into another, and the faces of
//!   the rounding 269 that did not move keep their names; the window of the filter widened by +10% keeps the names of
//!   the halves of its walls; on the private sample of
//!   the vacuum cleaner the piece of a split wall that did not move keeps its name.
//! - A sketch on a face follows it by its name: on the case a dimension by -10% merges the wall a sketch stands on into
//!   the next, and by +10% returns a piece of a face to its whole; no reference is found by place.
//!
//! Reported behaviour: the faces of a chamfer that did not move were renamed, and everything standing on them with
//! them; a sketch on a wall merged into the next was taken over to it by place.

use std::collections::BTreeSet;

use qymcad_doc::{DimensionValue, Id, NameId, Node, PlaceHint, ValueInput, ValueKey, evaluate};
use qymcad_kernel_port::NodeKey;
use qymcad_ops::Specs;
use qymcad_rebuild::{BodyKey, NodeNote};
use qymcad_session::OpOutcome;

use crate::bench::Bench;

/// An edit of a dimension of an example: the file, the sketch by its number, the numbers of the points and curves the
/// dimension reads in the released file and the sketch those numbers stand in there, and the factor its value is made.
/// A sketch copied from another kept the numbers of its points in the released file; the conversion gives them fresh
/// ones, so its points are found where the points of the sketch it was copied from stand.
struct Edit {
    file: &'static str,
    kept: Kept,
    sketch: u64,
    reads: &'static [u64],
    numbered_in: u64,
    factor: f64,
}

/// Where the file of an edit is kept.
#[derive(Clone, Copy)]
enum Kept {
    /// Among the examples the program ships.
    Shipped,
    /// Among the private samples, which a tree may not have.
    Private,
}

/// The file of `edit` opened in a bench of its own and built once by the operations of this build; `None` for a private
/// sample this tree has not. The opening shows the bodies the released kernel kept, in its names; an edit runs this
/// build's operations, and the names it keeps are this build's.
fn opened(edit: &Edit) -> Option<Bench> {
    let mut bench = Bench::new(&format!("ported-names-{}", edit.file));
    match edit.kept {
        Kept::Shipped => bench.example_opened(edit.file),
        Kept::Private => {
            if !bench.sample_opened(edit.file) {
                return None;
            }
        }
    }
    bench.built_anew();
    Some(bench)
}

/// The dimension of `edit`: of its sketch, the one whose points meet every record it reads - a point by its number, a
/// curve by its points. Numbered in the sketch itself, a point is its own number: four points of the filter stand at
/// the origin, and found by place two diameters read them. Numbered in another sketch, a point is every point of the
/// sketch standing where it stands.
fn dimension(bench: &Bench, edit: &Edit) -> ValueKey {
    let found = bench.doc(|doc| {
        let sketch = doc.sketches().iter().find(|s| s.id.raw() == edit.sketch)?;
        let numbered = doc.sketches().iter().find(|s| s.id.raw() == edit.numbered_in)?;
        let own = edit.numbered_in == edit.sketch;
        let reads: Vec<BTreeSet<u64>> = edit
            .reads
            .iter()
            .map(|raw| {
                let curve = numbered.entities.iter().find(|e| e.id.raw() == *raw);
                let ids: Vec<u64> =
                    curve.map_or_else(|| vec![*raw], |e| e.kind.points().iter().map(|p| p.raw()).collect());
                if own {
                    return ids.into_iter().collect();
                }
                ids.iter()
                    .filter_map(|id| numbered.points.iter().find(|p| p.id.raw() == *id).map(|p| p.at))
                    .flat_map(|at| sketch.points.iter().filter(move |p| p.at.distance(at) < 1e-9).map(|p| p.id.raw()))
                    .collect()
            })
            .collect();
        let matching: Vec<_> = sketch
            .constraints
            .iter()
            .filter(|c| c.dimension().is_some())
            .filter(|c| {
                let mut points = BTreeSet::new();
                c.kind.each_point(&mut |p| {
                    let _new = points.insert(p.raw());
                });
                reads.iter().all(|read| !read.is_disjoint(&points))
            })
            .map(|c| ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: c.id }))
            .collect();
        match matching.as_slice() {
            [one] => Some(one.clone()),
            _ => None,
        }
    });
    found.unwrap_or_else(|| panic!("{}: no one dimension of sketch {} reads {:?}", edit.file, edit.sketch, edit.reads))
}

/// The dimension of `edit` made its factor of what it is.
fn edited(bench: &mut Bench, edit: &Edit) {
    let key = dimension(bench, edit);
    let was = evaluate(bench.session.read().doc().doc(), &Specs).number(&key).expect("the dimension reads");
    let set = bench.set(key, ValueInput::Literal(was * edit.factor));
    assert!(matches!(set, OpOutcome::Done { .. }), "{}: the dimension made {}: {set:?}", edit.file, was * edit.factor);
    bench.settle();
}

/// A face a node made, by its name and where it stands.
struct Stand {
    name: NameId,
    at: PlaceHint,
}

/// Which faces are looked at: those the node numbered `maker` made, on the body of the node numbered `body`.
#[derive(Clone, Copy)]
struct FacesOf {
    body: u64,
    maker: u64,
}

impl FacesOf {
    /// The faces the node numbered `raw` made on its own body.
    fn own(raw: u64) -> FacesOf {
        FacesOf { body: raw, maker: raw }
    }
}

/// The faces `of` names, by where they stand.
fn faces_made(bench: &Bench, of: FacesOf) -> Vec<Stand> {
    let node = bench.node_numbered(of.body);
    let derived = bench.derived();
    let key = BodyKey::own(node);
    bench
        .body(node)
        .built
        .faces()
        .iter()
        .filter(|face| derived.names().face_name(face.name).is_some_and(|n| n.node == NodeKey::from_bits(of.maker)))
        .filter_map(|face| derived.seen_place(key, face.name).map(|at| Stand { name: face.name, at }))
        .collect()
}

/// Where a face stood before an edit and where one stands after it.
struct Places {
    before: PlaceHint,
    after: PlaceHint,
}

/// Whether the two places are one: the same centre and the same normal.
fn stands_still(places: &Places) -> bool {
    places.before.at.distance(places.after.at) < 1e-6
        && match (places.before.way, places.after.way) {
            (Some(p), Some(q)) => p.get().dot(q.get()) > 1.0 - 1e-9,
            (None, None) => true,
            (_, _) => false,
        }
}

/// The faces of the node numbered `raw` that stand where they stood and are named otherwise after `edit`; `None`
/// where the file is a private sample this tree has not.
fn renamed_by(edit: &Edit, raw: u64) -> Option<Vec<String>> {
    still_after(edit, FacesOf::own(raw)).map(|seen| seen.renamed)
}

/// What an edit did to the faces of a node: those renamed though they stood still, and where every face that stood
/// still stands.
struct Still {
    renamed: Vec<String>,
    places: Vec<qymcad_math::Point3>,
}

/// The faces `of` names after `edit`, among those that stood still ([`Still`]).
fn still_after(edit: &Edit, of: FacesOf) -> Option<Still> {
    let raw = of.maker;
    let mut bench = opened(edit)?;
    let before = faces_made(&bench, of);
    assert!(!before.is_empty(), "GUARD: the node {raw} of {} has faces of its own", edit.file);
    let red = bench.failed_nodes();
    edited(&mut bench, edit);
    let newly = bench.newly_failed(&red);
    assert!(newly.is_empty(), "GUARD: the edit of {} leaves red no node that built: {newly:#?}", edit.file);
    let after = faces_made(&bench, of);
    let mut renamed = Vec::new();
    let mut places = Vec::new();
    for a in &after {
        let Some(b) = before.iter().find(|b| stands_still(&Places { before: b.at, after: a.at })) else { continue };
        places.push(a.at.at);
        if b.name != a.name {
            renamed.push(format!("{:?} -> {:?} at {:?}", b.name, a.name, a.at.at));
        }
    }
    assert!(!places.is_empty(), "GUARD: a face of the node {raw} of {} stands where it stood", edit.file);
    Some(Still { renamed, places })
}

/// The references the rebuild after `edit` found by the place they were picked at, on every node.
fn found_by_place(edit: &Edit) -> Vec<String> {
    let mut bench = opened(edit).expect("a shipped example opens");
    let red = bench.failed_nodes();
    edited(&mut bench, edit);
    let newly = bench.newly_failed(&red);
    assert!(newly.is_empty(), "GUARD: the edit of {} leaves red no node that built: {newly:#?}", edit.file);
    let nodes: Vec<Id<Node>> = bench.doc(|doc| doc.timeline().in_order().map(|n| n.id).collect());
    let derived = bench.derived();
    let mut found = Vec::new();
    for node in nodes {
        let Some(d) = derived.node(node) else { continue };
        for note in d.notes.iter().filter(|note| matches!(note, NodeNote::FoundByPlace { .. })) {
            found.push(format!("node {}: {note:?}", node.raw()));
        }
    }
    found
}

#[test]
fn the_faces_of_a_chamfer_of_the_case_that_did_not_move_keep_their_names() {
    let edit = Edit {
        file: "QymBoxPc-Case.qcad",
        kept: Kept::Shipped,
        sketch: 5182,
        reads: &[5328, 5329],
        numbered_in: 5182,
        // the inner height 62 made 64.5: past 65.0 the wall of 3 above it is gone
        factor: 1.04,
    };
    let renamed = renamed_by(&edit, 5341).expect("a shipped example opens");
    assert!(renamed.is_empty(), "faces of the chamfer that did not move were renamed:\n  {}", renamed.join("\n  "));
}

#[test]
fn the_faces_of_a_rounding_of_the_filter_with_two_picks_on_one_edge_keep_their_names() {
    let edit =
        // the bore of 34 made 32.98: under 32.8, the minor diameter of the inner thread of 40 it holds, the thread is
        // refused
        Edit { file: "Filter-v2.qcad", kept: Kept::Shipped, sketch: 28, reads: &[32], numbered_in: 28, factor: 0.97 };
    let renamed = renamed_by(&edit, 269).expect("a shipped example opens");
    assert!(renamed.is_empty(), "faces of the rounding that did not move were renamed:\n  {}", renamed.join("\n  "));
}

#[test]
fn the_halves_of_the_walls_of_the_window_of_the_filter_keep_their_names_when_it_widens() {
    // the window through the tube widened from 22 to 24.2: the history told only the upper half of a wall, and the
    // lower half, the one keeping the name of the whole, came with none; the halves lie on one surface, the half with
    // no history is a piece of the face whose surface it lies on
    let edit = Edit {
        file: "Filter-v2.qcad",
        kept: Kept::Shipped,
        sketch: 53,
        reads: &[163, 164],
        numbered_in: 53,
        factor: 1.1,
    };
    let renamed = renamed_by(&edit, 206).expect("a shipped example opens");
    assert!(renamed.is_empty(), "walls of the window that did not move were renamed:\n  {}", renamed.join("\n  "));
}

#[test]
fn the_piece_of_a_wall_of_the_vacuum_cleaner_that_did_not_move_keeps_its_name() {
    // the cut 250 splits the wall of 176 from line 158 in two; the dimension from point 154 to 151 of sketch 3 made
    // 54.945 of 55 moves the larger piece and not the smaller, which keeps its name (past 1.038 or under 0.998 the top
    // edge leaves the small circles at y 62 and their regions are gone). Reported behaviour: an edit above
    // took a rounding of an older node away from one of two pieces of a wall, and the piece that did not move gave its
    // name to the other
    let edit = Edit {
        file: "vacuumCleaner.qcad",
        kept: Kept::Private,
        sketch: 3,
        reads: &[154, 151],
        numbered_in: 3,
        factor: 0.999,
    };
    // the pieces of the wall are faces of 176, on the body the cut 250 leaves
    let Some(still) = still_after(&edit, FacesOf { body: 250, maker: 176 }) else {
        return;
    };
    // the small piece of the wall, at y 17.317, is among the faces that stood still and were compared
    let small = still.places.iter().any(|p| (p.y - 17.317).abs() < 1e-3);
    assert!(small, "GUARD: the small piece of the wall at y 17.317 is not among the faces that stood still");
    let renamed = still.renamed;
    assert!(renamed.is_empty(), "faces of the cut that did not move were renamed:\n  {}", renamed.join("\n  "));
}

#[test]
fn a_sketch_follows_its_wall_merged_into_the_next() {
    let edit = Edit {
        file: "QymBoxPc-Case.qcad",
        kept: Kept::Shipped,
        sketch: 5497,
        reads: &[5256, 5257],
        numbered_in: 5182,
        // the outer height 68 made 65.28: under 65, the top of the inner rectangle, the shell opens
        factor: 0.96,
    };
    let placed = found_by_place(&edit);
    assert!(placed.is_empty(), "references on a wall merged into the next were found by place: {placed:?}");
}

#[test]
fn a_sketch_follows_its_piece_of_a_face_returned_to_the_whole() {
    let edit = Edit {
        file: "QymBoxPc-Case.qcad",
        kept: Kept::Shipped,
        sketch: 5182,
        reads: &[5330, 11996, 5336],
        numbered_in: 5182,
        factor: 1.1,
    };
    let placed = found_by_place(&edit);
    assert!(placed.is_empty(), "references on a piece of a face returned to its whole were found by place: {placed:?}");
}
