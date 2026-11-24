//! A ROUNDING KEPT ON ITS SURFACE AND A SPAN OF AN EDGE LAND AS DRAWN. Kept on its surface: a plate [0,20] x [0,10] x
//! [0,9] with a lip on top, 5 deep for x < 10 and 2 deep for x > 10, its front top edge rounded R3 - where the lip is 2
//! deep the ball would touch the top past the lip, and the rounding keeps to the plane of the top and is cut by the
//! step at y = 2: `1870 - 10 (A_full + A_cut)` left, `A_full = 9 (1 - pi/4)`, `A_cut = int_0^2 3 - sqrt(9 - (3 - y)^2) dy`;
//! rolled along the edge of the lip it leaves another volume. A span: the top front edge of a block 20 x 10 x 10
//! rounded R1 from 0.25 to 0.75 of its length takes off the section 1 - pi/4 along 10, and the two ends are cut square
//! by faces whose normals run along the edge, at x = 5 and x = 15.

use qymcad_kernel_port::{
    Answer, BlendOverflow, BodyKey, ChainReach, Combine, EdgeChoice, FilletAsk, FilletCorner, FilletPartial,
    FilletRadius, FilletSection, Intent, Question, Validity, Work,
};
use qymcad_math::{Length, Point3, Relative, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The plate, the plate with its lip, the step, the rounding.
const PLATE: u64 = 1;
const LIPPED: u64 = 2;
const STEPPED: u64 = 3;
const OUT: u64 = 4;
/// How far what a rounding takes off may stand from the drawing, mm^3.
const WITHIN: f64 = 1e-4;

/// A rounding of R`radius` of the edge `edge`, kept on its surface or rolled along an edge, of a span or the whole.
fn rounding(edge: qymcad_kernel_port::NameId, radius: f64, overflow: BlendOverflow, partial: FilletPartial) -> Work {
    Work::Fillet(FilletAsk {
        partial,
        overflow,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Constant { radius: Length::mm(radius) },
        chain: ChainReach::Tangent,
        corner: FilletCorner::Ball,
        section: FilletSection::Circular,
    })
}

/// The plate with its lip, 5 deep then 2 deep, as body [`STEPPED`].
fn stepped(k: &mut Kernel) {
    k.apply(Ask::new_body(PLATE, block_at(Vec3 { x: 20.0, y: 10.0, z: 9.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the plate");
    let deep = block_at(Vec3 { x: 10.0, y: 5.0, z: 1.0 }, Point3 { x: 0.0, y: 0.0, z: 9.0 }, Combine::Add);
    k.apply(Ask::on(Lands { body: LIPPED, from: PLATE }, deep, Intent::AddsVolume)).expect("the deep lip");
    let shallow = block_at(Vec3 { x: 10.0, y: 2.0, z: 1.0 }, Point3 { x: 10.0, y: 0.0, z: 9.0 }, Combine::Add);
    k.apply(Ask::on(Lands { body: STEPPED, from: LIPPED }, shallow, Intent::AddsVolume)).expect("the shallow lip");
}

#[test]
fn a_rounding_kept_on_its_surface_past_a_lip_is_cut_by_the_step_it_runs_over() {
    let full = 9.0 * (1.0 - std::f64::consts::FRAC_PI_4);
    let primitive = |u: f64| 0.5 * u * (9.0 - u * u).sqrt() + 4.5 * (u / 3.0).asin();
    let cut = 6.0 - (primitive(3.0) - primitive(1.0));
    let want = 1870.0 - 10.0 * (full + cut);
    let mut k = Kernel::new();
    stepped(&mut k);
    let front = k.edge(STEPPED, Point3 { x: 5.0, y: 0.0, z: 10.0 });
    let kept = rounding(front, 3.0, BlendOverflow::KeepSurface, FilletPartial::Whole);
    k.apply(Ask::on(Lands { body: OUT, from: STEPPED }, kept, Intent::ChangesFaces)).expect("kept on its surface");
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
    let left = k.volume(OUT);
    assert!(
        matches!(sound, Answer::Validity(Validity::Sound)) && (left - want).abs() < WITHIN,
        "{sound:?}, {left} left, not {want}"
    );
    let mut on_edge = Kernel::new();
    stepped(&mut on_edge);
    let front = on_edge.edge(STEPPED, Point3 { x: 5.0, y: 0.0, z: 10.0 });
    let rolled = rounding(front, 3.0, BlendOverflow::KeepEdge, FilletPartial::Whole);
    if on_edge.apply(Ask::on(Lands { body: OUT, from: STEPPED }, rolled, Intent::ChangesFaces)).is_ok() {
        assert!((on_edge.volume(OUT) - left).abs() > 1e-3, "rolled along the edge it took off the same");
    }
}

#[test]
fn a_span_of_an_edge_is_rounded_between_two_square_ends() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(PLATE, block_at(Vec3 { x: 20.0, y: 10.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the block");
    let front = k.edge(PLATE, Point3 { x: 10.0, y: 0.0, z: 10.0 });
    let span = FilletPartial::Span { start: Relative::of(0.25), end: Relative::of(0.75) };
    k.apply(Ask::on(
        Lands { body: OUT, from: PLATE },
        rounding(front, 1.0, BlendOverflow::KeepEdge, span),
        Intent::ChangesFaces,
    ))
    .expect("the span rounded");
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
    let want = 2000.0 - 10.0 * (1.0 - std::f64::consts::FRAC_PI_4);
    let left = k.volume(OUT);
    // each end square to the edge: a face whose normal runs along X, its point inside the corner taken off
    let ends: Vec<f64> = k
        .faces(OUT)
        .into_iter()
        .filter(|f| f.normal.get().x.abs() > 1.0 - 1e-9 && f.at.y < 1.0 && f.at.z > 9.0)
        .map(|f| f.at.x)
        .collect();
    let squared = [5.0, 15.0].iter().all(|x| ends.iter().any(|at| (at - x).abs() < 1e-6));
    assert!(
        matches!(sound, Answer::Validity(Validity::Sound)) && (left - want).abs() < WITHIN && squared,
        "{sound:?}, {left} left, not {want}; ends at {ends:?}"
    );
}
