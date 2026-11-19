//! Every mesh row of the format table round trips generated trees, not one fixture: one to a dozen nodes, groups to
//! any depth, pieces turned and shifted, repeats of earlier pieces, colours on pieces and on single triangles, and
//! names in other alphabets carrying the characters a markup escapes. What comes back is compared by what the row
//! says the format keeps ([`qymcad_io::Keeps`]): a format that loses more than its row says fails, and so does one
//! whose row promises what it does not hold.

use proptest::test_runner::TestCaseError;
use qymcad_io::{FORMATS, FormatId, Lands, NoSideFiles, ReadLimits, Writes, read_mesh, write_mesh};

use crate::generate::{Trip, cases, differences, reach, run_generated, tree_draw, tree_of};

/// How far a format's numbers may move a point of a tree reaching `reach` mm: single precision (STL, glTF) holds
/// about seven digits, the others write every bit.
fn tolerance(format: FormatId, reach: f64) -> f64 {
    if matches!(format, FormatId::Stl | FormatId::Glb) { 1e-6 * (1.0 + reach) } else { 1e-9 * (1.0 + reach) }
}

#[test]
fn every_mesh_row_round_trips_generated_trees_by_what_it_keeps() {
    let rows: Vec<_> =
        FORMATS.iter().filter(|f| f.reads == Some(Lands::Mesh) && f.writes == Some(Writes::Mesh)).collect();
    assert!(rows.len() >= 6, "the mesh rows of the table: {}", rows.len());
    run_generated("a generated tree", &tree_draw(12), cases(48), |draw| {
        let tree = tree_of(&draw);
        let mut failures = Vec::new();
        for format in &rows {
            let id = format.id;
            let bytes = match write_mesh(&tree, id) {
                Ok(bytes) => bytes,
                Err(refusal) => {
                    failures.push(format!("{id:?}: the writer refused: {refusal:?}"));
                    continue;
                }
            };
            let read = match read_mesh(&bytes, id, &ReadLimits::STANDARD, &NoSideFiles) {
                Ok(read) => read,
                Err(refusal) => {
                    failures.push(format!("{id:?}: what the writer wrote is refused: {refusal:?}"));
                    continue;
                }
            };
            let trip = Trip {
                written: &tree,
                read: &read,
                keeps: format.keeps,
                format: id,
                tolerance: tolerance(id, reach(&tree)),
            };
            failures.extend(differences(trip).into_iter().map(|d| format!("{id:?}: {d}")));
        }
        if failures.is_empty() { Ok(()) } else { Err(TestCaseError::fail(failures.join("\n"))) }
    });
}
