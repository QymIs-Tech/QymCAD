//! THE EDGES ARE NAMED BY WHERE THEY COME FROM AND WHERE THEY STAND, NEVER BY THE ORDER THE KERNEL GIVES THEM: a seam
//! takes the number of the seam where its face closes along U, the edge of another pair wearing that name through the
//! history yields it and is named by its own pair; two pieces of one seam are numbered by where each stands along it,
//! whatever order they come in; the upper and the lower edge of one pair are told by the faces at their ends, the
//! numbers the kernel gave them swapped or not; twins of one pair with the same ends are numbered by where they stand;
//! an edge named beside a face gone from the body is named by the pair it runs between and the old name is recorded as
//! yielded to the new.
//! Measured on the vacuum cleaner: numbered as the first number free, the seam of a revolved wall went from 1 to 0 when
//! an edge of another pair wearing "the wall with itself, 0" took the name of its own pair after an edit.

use std::collections::HashMap;

use qymcad_kernel_port::{
    Absorbed, EdgeName, EndFaces, EntityKey, FaceName, FacePair, FaceRole, NameId, NameSource, NoNames, NodeKey,
};
use qymcad_math::Point3;

use super::{EdgeNames, name};
use crate::bridge::naming::{EdgeFaces, EdgeMiddle, EndFace};
use crate::bridge::{EdgeOnFace, Label, NamingFacts, OnFace};
use crate::naming::{Book, FaceNames};

/// A face of `node` in `role` drawn from the sketch entity `entity`, given its name in `book`.
struct Drawn {
    node: u64,
    role: FaceRole,
    entity: u64,
}

fn face(book: &mut Book<'_>, drawn: &Drawn) -> NameId {
    let source = NameSource::Entity { entity: EntityKey::from_bits(drawn.entity) };
    book.face_id(FaceName::whole(NodeKey::from_bits(drawn.node), drawn.role, source))
}

/// The label of an element the document names.
fn named(id: NameId) -> Label {
    Label::Named { name: id }
}

/// The label of an element the kernel numbered `index` in its walk.
fn bare(index: u32) -> Label {
    Label::Positional { index }
}

/// The live faces `ids`, each holding its own name.
fn live(ids: &[NameId]) -> FaceNames {
    FaceNames { live: ids.iter().copied().map(named).collect(), now: HashMap::new() }
}

/// The edge `edge` running between `first` and `second`.
fn between(edge: Label, faces: [NameId; 2]) -> EdgeFaces {
    let [first, second] = faces;
    EdgeFaces { edge, first: named(first), second: named(second) }
}

/// The name `edge` holds after `names`: the one given, or the one it wore.
fn now(names: &EdgeNames, edge: Label) -> Option<NameId> {
    names.given.iter().find(|g| g.edge == edge).map(|g| g.name).or_else(|| edge.name())
}

/// What the edges of `told` are named over the faces `faces`, and the book that holds the names.
struct Named<'a> {
    names: EdgeNames,
    book: Book<'a>,
}

fn named_over<'a>(told: &NamingFacts, faces: &[NameId], mut book: Book<'a>) -> Named<'a> {
    let names = name(told, &live(faces), &mut book);
    Named { names, book }
}

#[test]
fn a_seam_is_numbered_by_where_it_comes_from() {
    let mut book = Book::new(&NoNames);
    let f = face(&mut book, &Drawn { node: 5, role: FaceRole::Wall, entity: 96 });
    let g = face(&mut book, &Drawn { node: 6, role: FaceRole::Wall, entity: 157 });
    let seam_of_f = EdgeName { faces: FacePair::of([f, f]), ends: EndFaces::default(), index: 0 };
    let worn = book.edge_id(seam_of_f);
    let seam = bare(7);
    let told = NamingFacts {
        edge_faces: vec![between(named(worn), [f, g]), between(seam, [f, f])],
        edges_on_face: vec![EdgeOnFace { edge: seam, kind: OnFace::SeamAlongU, along: 500_000, across: 0 }],
        ..NamingFacts::default()
    };
    let Named { names, book } = named_over(&told, &[f, g], book);
    assert_eq!(now(&names, seam), Some(worn), "the seam is not the seam of F along U");
    let between_f_and_g = now(&names, named(worn)).and_then(|id| book.edge(id)).map(|e| e.faces);
    assert_eq!(between_f_and_g, Some(FacePair::of([f, g])), "the edge between F and G kept the name of the seam");
    assert!(
        names.yielded.iter().any(|a| a.loser == worn),
        "the name the edge between F and G gave up is not recorded as yielded: {:?}",
        names.yielded
    );
}

/// The names two pieces of one seam take: the piece numbered `first` by the kernel standing at 700 000 along it, the
/// one numbered `second` at 200 000, both handed in the order given.
fn seam_pieces(order: [u32; 2]) -> [Option<EdgeName>; 2] {
    let mut book = Book::new(&NoNames);
    let f = face(&mut book, &Drawn { node: 5, role: FaceRole::Wall, entity: 96 });
    let [first, second] = order;
    let higher = bare(8);
    let lower = bare(9);
    let told = NamingFacts {
        edge_faces: vec![between(bare(first), [f, f]), between(bare(second), [f, f])],
        edges_on_face: vec![
            EdgeOnFace { edge: higher, kind: OnFace::SeamAlongU, along: 700_000, across: 0 },
            EdgeOnFace { edge: lower, kind: OnFace::SeamAlongU, along: 200_000, across: 0 },
        ],
        ..NamingFacts::default()
    };
    let Named { names, book } = named_over(&told, &[f], book);
    [lower, higher].map(|edge| now(&names, edge).and_then(|id| book.edge(id)))
}

#[test]
fn the_pieces_of_a_seam_are_numbered_by_where_they_stand() {
    let one_way = seam_pieces([8, 9]);
    let other_way = seam_pieces([9, 8]);
    assert_eq!(one_way, other_way, "the order the pieces came in numbered them");
    let [lower, higher] = one_way.map(|n| n.map(|n| n.index));
    assert!(
        matches!((lower, higher), (Some(l), Some(h)) if l < h),
        "the piece lower along the seam does not come first: {one_way:?}"
    );
}

/// The edges of one pair: the kernel's number of the upper and of the lower, or of the left and of the right one.
#[derive(Clone, Copy)]
struct Two {
    first: u32,
    second: u32,
}

/// The names of the upper and the lower edge between a wall and a cap, numbered by the kernel as `two` says: the upper
/// one meets the top at its ends, the lower one the floor.
fn by_their_ends(two: Two) -> [Option<EdgeName>; 2] {
    let mut book = Book::new(&NoNames);
    let wall = face(&mut book, &Drawn { node: 5, role: FaceRole::Wall, entity: 1 });
    let cap = face(&mut book, &Drawn { node: 5, role: FaceRole::CapEnd, entity: 0 });
    let floor = face(&mut book, &Drawn { node: 6, role: FaceRole::CapStart, entity: 0 });
    let top = face(&mut book, &Drawn { node: 6, role: FaceRole::CapEnd, entity: 0 });
    let [upper, lower] = [bare(two.first), bare(two.second)];
    let told = NamingFacts {
        edge_faces: vec![between(upper, [wall, cap]), between(lower, [wall, cap])],
        end_faces: vec![EndFace { edge: upper, face: named(top) }, EndFace { edge: lower, face: named(floor) }],
        ..NamingFacts::default()
    };
    let Named { names, book } = named_over(&told, &[wall, cap, floor, top], book);
    [upper, lower].map(|edge| now(&names, edge).and_then(|id| book.edge(id)))
}

#[test]
fn edges_of_one_pair_are_told_by_their_ends() {
    let first = by_their_ends(Two { first: 7, second: 8 });
    let swapped = by_their_ends(Two { first: 8, second: 7 });
    assert_eq!(first, swapped, "the upper and the lower edge of one pair swapped names with their numbers");
    assert!(first.iter().all(Option::is_some) && first[0] != first[1], "the two edges are not named apart: {first:?}");
}

/// The names of the left and the right edge between a wall and a cap with the same ends, numbered by the kernel as
/// `two` says, standing at x = -5 and x = 5.
fn by_where_they_stand(two: Two) -> [Option<EdgeName>; 2] {
    let mut book = Book::new(&NoNames);
    let wall = face(&mut book, &Drawn { node: 5, role: FaceRole::Wall, entity: 1 });
    let cap = face(&mut book, &Drawn { node: 5, role: FaceRole::CapEnd, entity: 0 });
    let [left, right] = [bare(two.first), bare(two.second)];
    let told = NamingFacts {
        edge_faces: vec![between(left, [wall, cap]), between(right, [wall, cap])],
        edge_middles: vec![
            EdgeMiddle { edge: left, at: Point3 { x: -5.0, y: 0.0, z: 0.0 } },
            EdgeMiddle { edge: right, at: Point3 { x: 5.0, y: 0.0, z: 0.0 } },
        ],
        ..NamingFacts::default()
    };
    let Named { names, book } = named_over(&told, &[wall, cap], book);
    [left, right].map(|edge| now(&names, edge).and_then(|id| book.edge(id)))
}

#[test]
fn twins_with_the_same_ends_are_numbered_by_where_they_stand() {
    let one_way = by_where_they_stand(Two { first: 8, second: 7 });
    let other_way = by_where_they_stand(Two { first: 7, second: 8 });
    assert_eq!(one_way, other_way, "the numbers of the kernel numbered the twins");
    assert!(one_way.iter().all(Option::is_some) && one_way[0] != one_way[1], "the twins are not named apart");
}

#[test]
fn an_edge_named_beside_a_face_gone_takes_the_name_of_its_pair() {
    // the two long sides of a strip taken out between a rounding and a wall become one edge, and the name it kept
    // says "beside the strip"
    let mut book = Book::new(&NoNames);
    let strip = face(&mut book, &Drawn { node: 5, role: FaceRole::Wall, entity: 1 });
    let wall = face(&mut book, &Drawn { node: 5, role: FaceRole::Wall, entity: 2 });
    let blend = face(&mut book, &Drawn { node: 6, role: FaceRole::Blend, entity: 1 });
    let kept = book.edge_id(EdgeName { faces: FacePair::of([strip, wall]), ends: EndFaces::default(), index: 0 });
    let told = NamingFacts { edge_faces: vec![between(named(kept), [blend, wall])], ..NamingFacts::default() };
    let Named { names, book } = named_over(&told, &[blend, wall], book);
    let taken = now(&names, named(kept));
    let pair = taken.and_then(|id| book.edge(id)).map(|e| e.faces);
    assert_eq!(pair, Some(FacePair::of([blend, wall])), "the edge kept a name beside a face it does not touch");
    let yielded = taken.map(|winner| Absorbed { loser: kept, winner });
    assert!(
        yielded.is_some_and(|y| names.yielded.contains(&y)),
        "the name beside the strip is not recorded as yielded to the name of the pair: {:?}",
        names.yielded
    );
}
