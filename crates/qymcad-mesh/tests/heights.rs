//! A field of heights as a mesh: it holds exactly the material under the heights - over the bottom, or over a floor of
//! each cell - it is closed, and level places take no more triangles than their shape needs.

use proptest::prelude::{Strategy, prop, prop_assert, proptest};
use qymcad_math::{Box3, Point2, Point3, Unit3, Vec3};
use qymcad_mesh::{Floors, HeightField, HeightsAbout, Mesh, MeshRefusal};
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

/// The cells along a side of the square a shape stands in the middle of.
const SIDE: usize = 260;

/// The heights of a square of [`SIDE`] cells of 0.1 mm about the origin, 1 where `stands` over the bottom at 0.
fn standing(stands: impl Fn(Point2) -> bool) -> Vec<f32> {
    let middle = |place: usize| (real(place) + 0.5 - real(SIDE) / 2.0) * 0.1;
    let cells = (0..SIDE * SIDE).map(|place| Point2 { x: middle(place % SIDE), y: middle(place / SIDE) });
    cells.map(|at| if stands(at) { 1.0 } else { 0.0 }).collect()
}

/// The most any wall of the shape of `heights` is lit off the way `outward` says there, deg.
fn most_off(heights: &[f32], outward: impl Fn(Point2) -> Option<Vec3>) -> f64 {
    let half = real(SIDE) * 0.05;
    let corner = Point2 { x: -half, y: -half };
    let field = HeightField {
        heights,
        stride: SIDE,
        columns: SIDE,
        rows: SIDE,
        cell: CellSide::new(0.1).unwrap(),
        corner,
        far: Point2 { x: half, y: half },
        bottom: 0.0,
        floors: Floors::Flat,
    };
    let cell_of = |along: f64| {
        let cell = qymcad_value::grid_cell(along + half, field.cell).and_then(|cell| usize::try_from(cell).ok());
        cell.filter(|cell| *cell < SIDE)
    };
    let over = |at: Point2| Some(heights[cell_of(at.y)? * SIDE + cell_of(at.x)?]);
    let mesh = Mesh::of_heights(&field).unwrap().walls_lit(&HeightsAbout { cell: field.cell, over: &over }).unwrap();
    let off = |at: &Point3, way: Option<Unit3>| {
        let way = way?.get();
        let wanted = outward(Point2 { x: at.x, y: at.y })?;
        (way.z.abs() < 0.5).then(|| way.dot(wanted).clamp(-1.0, 1.0).acos().to_degrees())
    };
    let lit = mesh.vertices().iter().zip(mesh.vertex_normals());
    lit.filter_map(|(at, way)| off(at, way)).fold(0.0, f64::max)
}

#[test]
fn the_steps_of_a_round_side_are_lit_as_the_round_and_a_flat_side_keeps_its_way() {
    let round = standing(|at| at.x.hypot(at.y) < 10.0);
    let off = most_off(&round, |at| Vec3 { x: at.x, y: at.y, z: 0.0 }.unit().map(Unit3::get));
    assert!(off < 12.0, "a step of a round side is lit {off} deg off the round");
    let square = standing(|at| at.x.abs() < 8.0 && at.y.abs() < 8.0);
    let sides = |at: Point2| {
        // a corner is of both sides: only the middles are told
        let way = if at.x.abs() > at.y.abs() {
            Vec3 { x: at.x.signum(), y: 0.0, z: 0.0 }
        } else {
            Vec3 { x: 0.0, y: at.y.signum(), z: 0.0 }
        };
        ((at.x.abs() - at.y.abs()).abs() > 0.05).then_some(way)
    };
    let off = most_off(&square, sides);
    assert!(off < 1.0, "a flat side is lit {off} deg off its own way");
}
