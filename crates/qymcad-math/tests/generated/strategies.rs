//! The generators of the algebra's inputs: directions, rotations, placements, axis lines, and sparse matrices of a
//! known rank. Sizes run from a micrometre to a kilometre, angles over the whole turn, so the identities are tried
//! where rounding is largest.

use proptest::prelude::{Just, Strategy, prop_oneof};
use proptest::test_runner::Config;
use qymcad_math::linalg::{Entry, Shape, SparseRows};
use qymcad_math::{AxisLine, Placement, Point3, Rotation3, Unit3, Vec3};

/// How many cases a property draws on an ordinary run: enough to reach the edges every run, few enough that the
/// whole suite stays within seconds. `PROPTEST_CASES` sets another count for a longer run.
const USUAL_CASES: u32 = 256;

/// The configuration of every property of the suite: [`USUAL_CASES`], or the run's `PROPTEST_CASES`.
pub(crate) fn config() -> Config {
    let cases = std::env::var("PROPTEST_CASES").ok().and_then(|text| text.parse().ok()).unwrap_or(USUAL_CASES);
    Config { cases, ..Config::default() }
}

/// A coordinate: zero, small, ordinary and large, either sign.
pub(crate) fn coordinate() -> impl Strategy<Value = f64> {
    prop_oneof![Just(0.0), -1e-3..1e-3_f64, -100.0..100.0_f64, -1e5..1e5_f64]
}

/// A point anywhere within a hundred metres of the origin.
pub(crate) fn point() -> impl Strategy<Value = Point3> {
    (coordinate(), coordinate(), coordinate()).prop_map(|c| Point3 { x: c.0, y: c.1, z: c.2 })
}

/// A shift of the same range as [`point`].
pub(crate) fn shift() -> impl Strategy<Value = Vec3> {
    point().prop_map(Point3::to_vec)
}

/// A direction: any, the world axes either way, and directions within a hair of world Z (where the default frame
/// rule changes its X).
pub(crate) fn direction() -> impl Strategy<Value = Unit3> {
    let any = (-1.0..1.0_f64, -1.0..1.0_f64, -1.0..1.0_f64)
        .prop_filter_map("a direction of some length", |c| Vec3 { x: c.0, y: c.1, z: c.2 }.unit());
    let axis = prop_oneof![
        Just(Unit3::X),
        Just(Unit3::Y),
        Just(Unit3::Z),
        Just(Unit3::X.reversed()),
        Just(Unit3::Y.reversed()),
        Just(Unit3::Z.reversed())
    ];
    let near_z = (-0.05..0.05_f64, -0.05..0.05_f64, prop_oneof![Just(1.0), Just(-1.0)])
        .prop_filter_map("a direction near Z", |c| Vec3 { x: c.0, y: c.1, z: c.2 }.unit());
    prop_oneof![4 => any, 1 => axis, 1 => near_z]
}

/// A rotation: by a rotation vector anywhere in the ball of a half turn, the identity, and half turns.
pub(crate) fn rotation() -> impl Strategy<Value = Rotation3> {
    let any = (direction(), 0.0..core::f64::consts::PI).prop_map(|w| Rotation3::of_vector(w.0.get() * w.1));
    let half = direction().prop_map(|axis| Rotation3::of_vector(axis.get() * core::f64::consts::PI));
    prop_oneof![6 => any, 1 => Just(Rotation3::IDENTITY), 1 => half]
}

/// A rigid placement.
pub(crate) fn placement() -> impl Strategy<Value = Placement> {
    (rotation(), shift()).prop_map(|p| Placement { rotation: p.0, shift: p.1 })
}

/// An axis line anywhere.
pub(crate) fn axis_line() -> impl Strategy<Value = AxisLine> {
    (point(), direction()).prop_map(|line| AxisLine { origin: line.0, direction: line.1 })
}

/// A sparse matrix built as the product of two factors of small whole numbers, so its rank is at most the inner size
/// and its values exact: the rank the generator meant, and rows that follow from the others as a Jacobian of
/// redundant constraints has them.
#[derive(Clone, Debug)]
pub(crate) struct Product {
    /// The matrix, summed from the product.
    pub(crate) rows: SparseRows,
    /// The values row by row, for the dense reference.
    pub(crate) dense: Vec<Vec<f64>>,
}

/// The sizes of a [`Product`]: rows, inner size and columns.
#[derive(Clone, Copy, Debug)]
struct Sizes {
    rows: usize,
    inner: usize,
    columns: usize,
}

/// A small whole number, zero half the time so the factors are sparse.
fn sparse_value() -> impl Strategy<Value = f64> {
    prop_oneof![3 => Just(0.0), 2 => (-4_i32..=4).prop_map(f64::from)]
}

/// A sparse matrix of at most 12 rows and 12 columns and of any rank up to that.
pub(crate) fn product() -> impl Strategy<Value = Product> {
    (1_usize..=12, 1_usize..=12, 1_usize..=12)
        .prop_map(|s| Sizes { rows: s.0, inner: s.1, columns: s.2 })
        .prop_flat_map(|sizes| {
            let left = proptest::collection::vec(sparse_value(), sizes.rows * sizes.inner);
            let right = proptest::collection::vec(sparse_value(), sizes.inner * sizes.columns);
            (Just(sizes), left, right)
        })
        .prop_map(|factors| multiply(factors.0, &Factors { left: factors.1, right: factors.2 }))
}

/// The two factors of a [`Product`], row-major.
struct Factors {
    left: Vec<f64>,
    right: Vec<f64>,
}

/// The product of two factors.
fn multiply(sizes: Sizes, factors: &Factors) -> Product {
    let Factors { left, right } = factors;
    let mut dense = vec![vec![0.0; sizes.columns]; sizes.rows];
    for (row, values) in dense.iter_mut().enumerate() {
        for (column, value) in values.iter_mut().enumerate() {
            *value =
                (0..sizes.inner).map(|k| left[row * sizes.inner + k] * right[k * sizes.columns + column]).sum::<f64>();
        }
    }
    let mut rows = SparseRows::new(Shape { rows: sizes.rows, columns: sizes.columns });
    for (row, values) in dense.iter().enumerate() {
        for (column, value) in values.iter().enumerate() {
            if value.abs() > 0.0 {
                rows.push(Entry { row, column, value: *value });
            }
        }
    }
    Product { rows, dense }
}
