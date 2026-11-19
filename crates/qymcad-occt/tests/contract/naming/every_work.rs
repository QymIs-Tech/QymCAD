//! EVERY FACE, EDGE AND VERTEX EVERY WORK MAKES CARRIES A NAME BY RECIPE, not a number of the walk of the result: every
//! row of the operation matrix that lands is held to the bar of the naming (no two elements under one name, every
//! name held by the table, an edge named after two faces of its own body or a free edge of a sheet after its one face and
//! the face beside it in its source, a face one connected patch), and only the
//! bodies with no history - a mesh made solid, a mesh recognised, a body brought in - name a face by where it lies. A
//! face named by place on any other body is an operation that lost its history; the released program measured the box
//! and the prism primitives naming none of their faces, the offset surface and the face copy none of their edges.

use std::collections::BTreeSet;

use qymcad_kernel_port::{BodyKey, ImportAsk, Intent, NameLookup, OpKind, Work};
use qymcad_math::Relative;

use super::kit::{ByPlace, Names, bar, kind_of};
use crate::contract::fixture::{Ask, Kernel};
use crate::contract::matrix::{Expect, rows};

/// THE BODIES WITH NO HISTORY, which name a face with no named neighbour by where it lies: a mesh made solid has faces
/// of triangles, a recognised mesh faces no operation made, a body brought in from a file no recipe for its faces.
const NAMED_BY_PLACE: [OpKind; 3] = [OpKind::FromMesh, OpKind::Recognise, OpKind::LandImport];

/// Whether a row of `kind` may name by place.
fn by_place(kind: OpKind) -> ByPlace {
    if NAMED_BY_PLACE.contains(&kind) { ByPlace::Allowed } else { ByPlace::Refused }
}

#[test]
fn every_work_that_lands_names_every_face_edge_and_vertex_by_its_recipe() {
    let mut faults = Vec::new();
    for row in rows() {
        if matches!(row.expect, Expect::Refused { .. }) {
            continue;
        }
        let mut k = Kernel::new();
        let landed = match (row.run)(&mut k) {
            Ok(landed) => landed,
            Err(refusal) => {
                faults.push(format!("{}: did not build - {:?}", row.name, refusal.reason));
                continue;
            }
        };
        let kind = kind_of(&k, &landed);
        let table: &dyn NameLookup = &*k.table;
        faults.extend(bar(table, &landed, by_place(row.kind), kind).into_iter().map(|f| format!("{}: {f}", row.name)));
    }
    assert!(faults.is_empty(), "\nELEMENTS NOT NAMED BY RECIPE ({}):\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn every_work_variant_lands_in_some_row_the_naming_looks_at() {
    let landing: BTreeSet<OpKind> =
        rows().iter().filter(|r| !matches!(r.expect, Expect::Refused { .. })).map(|r| r.kind).collect();
    let builds: BTreeSet<OpKind> = OpKind::BUILDS.iter().copied().collect();
    let unseen: Vec<&OpKind> = builds.difference(&landing).collect();
    assert!(unseen.is_empty(), "works whose names no row looks at, every row of theirs refused: {unseen:?}");
}

#[test]
fn a_body_landed_from_its_bytes_twice_as_large_is_named_alike() {
    let mut source = Kernel::new();
    source.block(1, 10.0, qymcad_math::Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let blobs = source.session().save_bodies(&[BodyKey::from_bits(1)]).expect("the block saved");
    let shape = blobs.blobs[0].shape.clone();
    let landed = |scale: f64| {
        let mut k = Kernel::new();
        let work = Work::LandImport(ImportAsk { shape: shape.clone(), scale: Relative::of(scale) });
        let landed = k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(5, work) }).expect("the import lands");
        Names::of(&landed)
    };
    let once = landed(1.0);
    let twice = landed(2.0);
    assert_eq!(once.faces.len(), 6, "a block brought in has six faces");
    assert_eq!(once, twice, "the same body brought in at twice its scale named its faces, edges or vertices otherwise");
}
