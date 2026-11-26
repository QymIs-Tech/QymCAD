//! The one door of the names: every descriptor of the table of a document of schema 2 read as the name the kernel of
//! this build gives the same element, by the recipes the kernel names by. A table over every way the two builds write
//! one recipe differently: the corner patch of a blend (`2 x place + end` against the place and the end as its piece),
//! the drill of a hole on a face (the one site, the surface as the piece), the caps of a node (the contour of its
//! region, written as the contour, as nothing for one region, or as the lowest wall by an earlier build), an edge by
//! its faces and the faces at its ends.

use std::collections::BTreeMap;

use qymcad_compat::upgrade;
use qymcad_kernel_port::{EdgeName, EndFaces, EntityKey, FaceName, FacePair, FaceRole, NameId, NameSource, NodeKey};
use qymcad_kernel_port::{ReleasedName, ReleasedRecipe};

/// The document of schema 2 holding one record of every kind.
const EVERY_KIND: &str = include_str!("../fixtures/every_kind.ron");

/// The tag of a face descriptor.
const FACE: u32 = 0x4000_0000;
/// The tag of an edge descriptor.
const EDGE: u32 = 0x6000_0000;

/// The id of the face of `node` in `role` from `source` as piece `piece`.
fn face(node: u64, role: FaceRole, source: NameSource, piece: u16) -> NameId {
    NameId::of_face(&FaceName { node: NodeKey::from_bits(node), role, source, piece, cut: None })
}

/// A sketch entity as a source.
fn entity(bits: u64) -> NameSource {
    NameSource::Entity { entity: EntityKey::from_bits(bits) }
}

/// The edge between two faces, with the faces at its ends.
fn edge(faces: [NameId; 2], ends: [Option<NameId>; 2]) -> NameId {
    NameId::of_edge(&EdgeName { faces: FacePair::of(faces), ends: EndFaces::of(ends), index: 0 })
}

/// One row: a descriptor of the fixture and the name it reads as.
struct Row {
    what: &'static str,
    descriptor: u32,
    name: fn() -> NameId,
}

/// The wall of curve 40 of the extrusion 201.
fn wall_40() -> NameId {
    face(201, FaceRole::Wall, entity(40), 0)
}

/// The cap of the extrusion 201, after the contour 100 of its one region.
fn cap_end() -> NameId {
    face(201, FaceRole::CapEnd, entity(100), 0)
}

/// The wall of curve 41 of the extrusion 201.
fn wall_41() -> NameId {
    face(201, FaceRole::Wall, entity(41), 0)
}

const ROWS: &[Row] = &[
    Row { what: "a wall after its curve", descriptor: FACE, name: wall_40 },
    Row { what: "the cap of a node of one region, written as no region", descriptor: FACE | 0x1, name: cap_end },
    Row {
        what: "a corner patch at the end of the edge of place 1",
        descriptor: FACE | 0x7,
        name: || face(212, FaceRole::Corner, NameSource::Index { index: 1 }, 1),
    },
    Row {
        what: "a corner patch at the start of an edge no pick holds, after the edge's name",
        descriptor: FACE | 0x8,
        name: || {
            let second = edge([cap_end(), wall_41()], [None, None]);
            face(212, FaceRole::Corner, NameSource::Name { name: second }, 0)
        },
    },
    Row {
        what: "the wall of a hole on a face, its one site",
        descriptor: FACE | 0x9,
        name: || face(216, FaceRole::Hole, NameSource::Index { index: 0 }, 0),
    },
    Row {
        what: "the wall of the counterbore of a hole on a face",
        descriptor: FACE | 0xa,
        name: || face(216, FaceRole::HoleTool, NameSource::Index { index: 0 }, 2),
    },
    Row {
        what: "the point cone of a counterbored hole on a face",
        descriptor: FACE | 0xb,
        name: || face(216, FaceRole::HoleTool, NameSource::Index { index: 0 }, 1),
    },
    Row {
        what: "a cap written as the contour of its region",
        descriptor: FACE | 0xc,
        name: || face(201, FaceRole::CapStart, entity(100), 0),
    },
    Row {
        what: "a cap written as the lowest wall of its region by an earlier build",
        descriptor: FACE | 0xd,
        name: || face(201, FaceRole::CapStart, entity(100), 0),
    },
    Row {
        what: "an edge with a face at one of its ends",
        descriptor: EDGE | 0x2,
        name: || {
            let wall_41 = face(201, FaceRole::Wall, entity(41), 0);
            edge([wall_40(), wall_41], [Some(cap_end()), None])
        },
    },
];

/// Every descriptor of the fixture's table translated, by its descriptor: what the step of the document hands the
/// reader of the released shapes ([`qymcad_compat::KeptNames::released`]).
fn translated() -> BTreeMap<u32, ReleasedName> {
    let upgraded = upgrade(EVERY_KIND.as_bytes(), 2).expect("the fixture is brought up");
    let kept = upgraded.kept.expect("the names of the fixture");
    kept.released().iter().map(|name| (name.descriptor, *name)).collect()
}

#[test]
fn every_way_a_recipe_was_written_reads_as_the_name_the_kernel_gives_it() {
    let names = translated();
    let name = |descriptor: u32| names.get(&descriptor).map(|t| t.name);
    let wrong: Vec<String> = ROWS
        .iter()
        .filter(|row| name(row.descriptor) != Some((row.name)()))
        .map(|row| format!("{}: {:#x} reads as {:?}", row.what, row.descriptor, name(row.descriptor)))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let every = names.len();
    assert_eq!(every, 14 + 3 + 1, "every face, edge and vertex of the table translated");
}

/// THE RECIPE OF A TRANSLATED NAME IS THE ONE IT IS THE HASH OF: what a file of the released program holds its bodies
/// under at once (the record of names beside them), so a face or an edge looked up by its name later reads the recipe
/// the kernel would give it.
#[test]
fn the_recipe_of_every_translated_name_is_the_one_it_hashes() {
    let names = translated();
    let wrong: Vec<String> = names
        .values()
        .filter(|t| match t.recipe {
            ReleasedRecipe::Face(face) => NameId::of_face(&face) != t.name,
            ReleasedRecipe::Edge(edge) => NameId::of_edge(&edge) != t.name,
            ReleasedRecipe::Vertex => false,
        })
        .map(|t| format!("{:#x}", t.descriptor))
        .collect();
    assert!(wrong.is_empty(), "a name whose recipe hashes otherwise: {wrong:?}");
    assert!(
        names.iter().all(|(descriptor, t)| *descriptor == t.descriptor),
        "the recipe read by the descriptor is the one listed"
    );
}

/// A NODE THE RELEASED PROGRAM REFUSED OPENS REFUSED: the fixture keeps the refusal of its rounding 212 and one of a
/// node it no longer holds (9999); the step names the rounding among the nodes refused, by its node of schema 3, and
/// nothing for the node gone - a node opened built on the body the file kept and refused by the first rebuild was told
/// apart from its own opening.
#[test]
fn a_node_the_released_program_refused_opens_refused() {
    let upgraded = upgrade(EVERY_KIND.as_bytes(), 2).expect("the fixture is brought up");
    let kept = upgraded.kept.expect("the names of the fixture");
    let refused: Vec<u64> = kept.refused().iter().map(|node| node.raw()).collect();
    assert_eq!(refused, vec![212], "the nodes refused");
}
