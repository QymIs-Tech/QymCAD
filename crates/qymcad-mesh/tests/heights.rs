//! A field of heights as a mesh: it holds exactly the material under the heights - over the bottom, or over a floor of
//! each cell - it is closed, and level places take no more triangles than their shape needs.

use proptest::prelude::{Strategy, prop, prop_assert, proptest};
use qymcad_math::{Box3, Point2};
use qymcad_mesh::{Floors, HeightField, Mesh, MeshRefusal};
use qymcad_value::{CellSide, real};

#[path = "common/leaning.rs"]
mod leaning;
use leaning::leaning;

const COLUMNS: usize = 7;
const ROWS: usize = 5;
/// One height a row more than is read: a height that must not be looked at.
const STRIDE: usize = COLUMNS + 1;

/// A field of cells of half a millimetre, the last column and row reaching past its end by a part of a cell.
fn field(heights: &[f32]) -> HeightField<'_> {
    HeightField {
        heights,
        stride: STRIDE,
        columns: COLUMNS,
        rows: ROWS,
        cell: CellSide::new(0.5).unwrap(),
        corner: Point2 { x: -1.0, y: 2.0 },
        far: Point2 { x: 2.3, y: 4.4 },
        bottom: -3.0,
        floors: Floors::Flat,
    }
}

/// The material under the heights, cell by cell, counted with no mesh.
fn material(field: &HeightField<'_>) -> f64 {
    let side = field.cell.size();
    let mut sum = 0.0;
    for row in 0..field.rows {
        for column in 0..field.columns {
            let wide = side.min(field.far.x - field.corner.x - real(column) * side);
            let deep = side.min(field.far.y - field.corner.y - real(row) * side);
            let place = row * field.stride + column;
            let height = field.heights[place].max(field.bottom);
            let floor = match field.floors {
                Floors::Flat => field.bottom,
                Floors::Cells(floors) => floors[place].max(field.bottom),
            };
            sum += wide * deep * (f64::from(height) - f64::from(floor)).max(0.0);
        }
    }
    sum
}

/// Heights of few levels, so that level places are met, one of them the bottom and one under it.
fn heights() -> impl Strategy<Value = Vec<f32>> {
    prop::collection::vec(prop::sample::select(vec![-4.0_f32, -3.0, -1.5, 0.0, 2.25]), STRIDE * ROWS)
}

proptest! {
    #[test]
    fn a_field_of_heights_holds_the_material_under_them_and_is_closed(heights in heights()) {
        let field = field(&heights);
        let mesh = Mesh::of_heights(&field).unwrap();
        prop_assert!((mesh.volume() - material(&field)).abs() < 1e-9, "{} of {}", mesh.volume(), material(&field));
        prop_assert!(leaning(&mesh).length() < 1e-9, "the surface is open by {:?}", leaning(&mesh));
    }

    #[test]
    fn a_field_on_floors_of_its_own_holds_the_material_between_and_is_closed(
        heights in heights(),
        floors in heights(),
    ) {
        let field = HeightField { floors: Floors::Cells(&floors), ..field(&heights) };
        let mesh = Mesh::of_heights(&field).unwrap();
        prop_assert!((mesh.volume() - material(&field)).abs() < 1e-9, "{} of {}", mesh.volume(), material(&field));
        prop_assert!(leaning(&mesh).length() < 1e-9, "the surface is open by {:?}", leaning(&mesh));
    }
}

#[test]
fn a_level_field_is_a_box_of_twelve_triangles_up_to_its_end() {
    let heights = vec![1.0; STRIDE * ROWS];
    let mesh = Mesh::of_heights(&field(&heights)).unwrap();
    assert_eq!(mesh.triangles().len(), 12);
    let Box3::Spanned(span) = mesh.bounds() else { panic!("the mesh is empty") };
    assert!((span.max.x - 2.3).abs() < 1e-12 && (span.max.y - 4.4).abs() < 1e-12, "{span:?}");
    assert!((span.min.z + 3.0).abs() < 1e-12 && (span.max.z - 1.0).abs() < 1e-12, "{span:?}");
}

#[test]
fn a_field_cut_to_its_bottom_is_a_mesh_with_no_triangle() {
    let heights = vec![-3.0; STRIDE * ROWS];
    assert!(Mesh::of_heights(&field(&heights)).unwrap().is_empty());
}

#[test]
fn a_height_past_where_a_mesh_reaches_is_refused_and_one_that_is_no_number_opens_its_cell() {
    let mut heights = vec![1.0; STRIDE * ROWS];
    heights[STRIDE + 2] = f32::INFINITY;
    assert!(matches!(Mesh::of_heights(&field(&heights)), Err(MeshRefusal::VertexNotFinite { .. })));
    heights[STRIDE + 2] = f32::NAN;
    let open = Mesh::of_heights(&field(&heights)).unwrap();
    heights[STRIDE + 2] = -3.0;
    assert!((open.volume() - material(&field(&heights))).abs() < 1e-9, "{}", open.volume());
}
