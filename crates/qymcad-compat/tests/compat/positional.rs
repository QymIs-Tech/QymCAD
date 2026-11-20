//! A FACE OF A SHELL WRITTEN AS A NUMBER OF THE OLD KERNEL: schema 2 wrote a face no recipe named by the number the
//! released kernel bound it to - 1 the cap an extrusion starts at, 2 the one it ends at (`seeded_sweep`), the walls
//! from 10 - and carried the numbers of the source through a change in place. A table over the numbers of the shell
//! of the reported file (a box of one region, extrusion 199, its contour 198): a cap reads as the name the kernel of
//! this build gives that cap; a number that is no cap names nothing it can tell and is found by its place.

use qymcad_compat::upgrade;
use qymcad_doc::{FeatureKind, Node, TopoQuery};
use qymcad_kernel_port::{EntityKey, FaceName, FaceRole, NameId, NameSource, NodeKey};

/// The document the fault was reported on, its shell opening the face numbered 2.
const REPORTED: &str = include_str!("../fixtures/reported_shell_cut.ron");

/// The query of the face the shell opens, as the file writes it.
const OPENED: &str = "query: Id(2),\n                    expect: Some,\n                    hint: (centroid: (0.0, 0.0, 0.0), normal: (0.0, 0.0, 1.0)),\n                ),\n                side: Inward,";

/// The extrusion the shelled box is, and the contour of its one region.
const EXTRUSION: u64 = 199;
/// See [`EXTRUSION`].
const CONTOUR: u64 = 198;
/// The shell.
const SHELL: u64 = 200;

/// The cap of the extrusion in `role`, as the kernel of this build names it.
fn cap(role: FaceRole) -> NameId {
    let source = NameSource::Entity { entity: EntityKey::from_bits(CONTOUR) };
    NameId::of_face(&FaceName { node: NodeKey::from_bits(EXTRUSION), role, source, piece: 0, cut: None })
}

/// One row: the number the shell opens, and the name it reads as (`None`: no cap).
struct Row {
    number: u32,
    name: fn() -> Option<NameId>,
}

const ROWS: &[Row] = &[
    Row { number: 1, name: || Some(cap(FaceRole::CapStart)) },
    Row { number: 2, name: || Some(cap(FaceRole::CapEnd)) },
    Row { number: 3, name: || None },
    Row { number: 9, name: || None },
    Row { number: 10, name: || None },
    Row { number: 13, name: || None },
];

/// The name of the one face the shell of `document` opens, brought up to this schema.
fn opened(document: &str) -> Option<NameId> {
    let upgraded = upgrade(document.as_bytes(), 2).expect("the document is brought up");
    let shell = upgraded.file.timeline.nodes.get(&crate::table::id::<Node>(SHELL)).map(|n| n.kind.clone());
    let Some(FeatureKind::Shell(shell)) = shell else { return None };
    let TopoQuery::Pick(pick) = shell.open.query else { return None };
    Some(pick.name)
}

#[test]
fn a_cap_numbered_by_the_old_kernel_reads_as_the_cap_and_any_other_number_as_no_cap() {
    assert!(REPORTED.contains(OPENED), "the fixture's shell opens its face as the table reads it");
    let caps = [cap(FaceRole::CapStart), cap(FaceRole::CapEnd)];
    let mut faults = Vec::new();
    for row in ROWS {
        let document = REPORTED.replace(OPENED, &OPENED.replace("Id(2)", &format!("Id({})", row.number)));
        let name = opened(&document);
        let wanted = (row.name)();
        let fits = match wanted {
            Some(cap) => name == Some(cap),
            None => name.is_some_and(|n| !caps.contains(&n)),
        };
        if !fits {
            faults.push(format!("number {}: read as {name:?}, wanted {wanted:?}", row.number));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
