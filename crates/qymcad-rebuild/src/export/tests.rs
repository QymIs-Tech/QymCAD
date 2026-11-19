//! The class every body is written in, by what it is made of and where its shape is.

use super::*;

/// A row of the table: what a body is and how it is written.
struct Row {
    held: Held,
    written: ExportShape,
}

/// EVERY KIND OF BODY IS WRITTEN IN ITS CLASS: a solid or a sheet whose shape the kernel or the bundle holds by its
/// exact shape, a mesh brought in by its mesh whatever is said of a shape, and a solid whose shape was lost with a
/// thread as stale, by its mesh until it is built again.
#[test]
fn every_kind_of_body_is_written_in_its_class() {
    let row = |sheet, shape, written| Row { held: Held { sheet, shape }, written };
    let rows = [
        row(Sheetness::Solid, ShapeHeld::InKernel, ExportShape::Exact),
        row(Sheetness::Sheet, ShapeHeld::BlobOnly, ExportShape::Exact),
        row(Sheetness::Solid, ShapeHeld::None, ExportShape::Stale),
        row(Sheetness::Sheet, ShapeHeld::None, ExportShape::Stale),
        row(Sheetness::Mesh, ShapeHeld::None, ExportShape::Mesh),
        row(Sheetness::Mesh, ShapeHeld::InKernel, ExportShape::Mesh),
    ];
    let wrong: Vec<String> = rows
        .iter()
        .filter(|r| shape_of(r.held) != r.written)
        .map(|r| format!("{:?} written {:?}, not {:?}", r.held, shape_of(r.held), r.written))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
