//! A ROUNDING THAT CANNOT END AT ITS RADIUS RUNS OUT TO NOTHING: where an edge goes on from the end of its contour along
//! it (two cylinders of one radius crossing: their edges meet tangent) or a face of its end edge closes to a point
//! there (the apex of a cone), the kernel ends a rounding only as a point. The rounding asked at its radius is brought
//! down to exactly zero at that end, lands sound and says so in yellow; a rounding that ends at its radius - an edge of
//! a block - lands as asked, saying nothing (`a_radius_of_zero_at_a_vertex_brings_a_rounding_to_a_point`).
//! Reported behaviour: the edge of the tee rounded R2 came back with one free edge and was refused.

use qymcad_kernel_port::{
    Combine, FilletRadius, Intent, PieceCount, PiecesTaken, PrimitiveAsk, PrimitiveShape, SolidIndex, SplitAsk,
    TakeSolidAsk, Work,
};
use qymcad_math::{Length, Placement, Plane, Point3, Unit3};

use super::a_radius_of_zero_at_a_vertex_brings_a_rounding_to_a_point::rounded;
use crate::contract::fixture::{Ask, Kernel, Lands, TeeAt, tee};

/// The body rounded.
const BODY: u64 = 1;
/// A body between.
const BETWEEN: u64 = 2;
/// The cone split in two.
const SPLIT: u64 = 4;

/// THE TEE: an upright cylinder of R5 crossed by a lying one of R5; an edge where they cross, rounded alone at every
/// radius of the table - the edges picked only - runs out at both its ends, where the other edges of the crossing go
/// on from it tangent, lands sound and fills the concave corner with material.
#[test]
fn an_edge_of_a_tee_rounded_runs_out_where_the_crossing_goes_on() {
    let mut off = Vec::new();
    for r in [1.0, 2.0, 3.0] {
        let mut k = Kernel::new();
        let at = tee(&mut k, TeeAt { upright: BETWEEN, tee: BODY });
        match rounded(&mut k, BODY, at, FilletRadius::Constant { radius: Length::mm(r) }) {
            Ok(came) if came.ran_out() && came.sound && came.taken < 0.0 => {}
            other => off.push(format!("R{r}: {other:?}")),
        }
    }
    assert!(off.is_empty(), "the edge of the tee rounded did not run out sound: {off:#?}");
}

/// THE APEX OF A CONE: half a cone of R10 and 20 high, its generatrix on the cut running into the apex, rounded at
/// every radius of the table, runs out into the apex, lands sound and takes material off.
#[test]
fn a_generatrix_of_a_cone_rounded_runs_out_into_its_apex() {
    let mut off = Vec::new();
    for r in [0.5, 1.0, 2.0] {
        let mut k = Kernel::new();
        let shape = PrimitiveShape::Cone { bottom: Length::mm(10.0), top: Length::mm(0.0), height: Length::mm(20.0) };
        k.apply(Ask::new_body(
            BETWEEN,
            Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody }),
        ))
        .expect("the cone");
        let split = Work::SplitBody(SplitAsk { plane: Plane { origin: Point3::ORIGIN, normal: Unit3::Y } });
        k.apply(Ask::on(Lands { body: SPLIT, from: BETWEEN }, split, Intent::SplitsInto { pieces: PieceCount::of(2) }))
            .expect("the split");
        let half = Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 0 }, pieces: PiecesTaken::AsCarried });
        k.apply(Ask::on(Lands { body: BODY, from: SPLIT }, half, Intent::ChangesFaces)).expect("the half");
        // the generatrix on the cut at +X: from (10, 0, 0) to the apex (0, 0, 20)
        let at = Point3 { x: 5.0, y: 0.0, z: 10.0 };
        match rounded(&mut k, BODY, at, FilletRadius::Constant { radius: Length::mm(r) }) {
            Ok(came) if came.ran_out() && came.sound && came.taken > 0.0 => {}
            other => off.push(format!("R{r}: {other:?}")),
        }
    }
    assert!(off.is_empty(), "the generatrix of the half cone rounded did not run out sound: {off:#?}");
}
