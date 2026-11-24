//! A ROUNDING KEPT ON ITS SURFACE AND A SPAN OF AN EDGE LAND AS DRAWN. Kept on its surface: a plate with a lip 5
//! deep for x < 10 and 2 deep past it, its step square across apart from the edge the rounding runs off at, is cut by
//! the back of the shallow lip and cuts the end of the deep one, and rolled along the edge it is built too; a lip
//! bitten by a round runs off its top and comes back onto it, the volume by the section integrated. A span: the top front edge of a block 20 x 10 x 10 rounded R1 from 0.25 to
//! 0.75 of its length takes off the section 1 - pi/4 along 10, and the two ends are cut square by faces whose normals
//! run along the edge, at x = 5 and x = 15.

use qymcad_kernel_port::{
    Answer, BlendOverflow, BodyKey, ChainReach, Combine, EdgeChoice, EdgeSpan, FilletAsk, FilletCorner, FilletPartial,
    FilletRadius, FilletSection, Intent, Question, Validity, Work,
};
use qymcad_math::{Length, Point3, Relative, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_at, rod_at};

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
        spans: Vec::new(),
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

/// A ROUNDING KEPT ON ITS SURFACE INTO A STEP APART FROM ITS EDGE IS BUILT: the front top edge of the stepped lip
/// rounded R3 takes `A_full = 9 (1 - pi/4)` across the deep half and `A_cut(2)` across the shallow one, cut there by
/// the back of the lip, the end of the deep lip cut by the rounding: `1870 - 10 A_full - 10 A_cut(2)` left, sound.
#[test]
fn a_rounding_kept_on_its_surface_into_a_step_apart_from_its_edge_is_cut_by_the_step_and_cuts_it() {
    let full = 9.0 * (1.0 - std::f64::consts::FRAC_PI_4);
    let primitive = |u: f64| 0.5 * u * (9.0 - u * u).sqrt() + 4.5 * (u / 3.0).asin();
    let cut_at = |w: f64| 3.0 * w - (primitive(3.0) - primitive(3.0 - w));
    let want = 1870.0 - 10.0 * full - 10.0 * cut_at(2.0);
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
    // rolled along the edge of the lip it is built, sound
    let mut on_edge = Kernel::new();
    stepped(&mut on_edge);
    let front = on_edge.edge(STEPPED, Point3 { x: 5.0, y: 0.0, z: 10.0 });
    let rolled = rounding(front, 3.0, BlendOverflow::KeepEdge, FilletPartial::Whole);
    on_edge
        .apply(Ask::on(Lands { body: OUT, from: STEPPED }, rolled, Intent::ChangesFaces))
        .expect("rolled along the edge");
    let sound = on_edge.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
    assert!(matches!(sound, Answer::Validity(Validity::Sound)), "{sound:?}");
}

/// A plate with a lip 5 deep whose back is bitten by a round of R4 about (10, 6), as body [`STEPPED`].
fn bitten(k: &mut Kernel) {
    k.apply(Ask::new_body(PLATE, block_at(Vec3 { x: 20.0, y: 10.0, z: 9.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the plate");
    let lip = block_at(Vec3 { x: 20.0, y: 5.0, z: 1.0 }, Point3 { x: 0.0, y: 0.0, z: 9.0 }, Combine::Add);
    k.apply(Ask::on(Lands { body: LIPPED, from: PLATE }, lip, Intent::AddsVolume)).expect("the lip");
    let bite = rod_at(Rod { radius: 4.0, height: 1.5 }, Point3 { x: 10.0, y: 6.0, z: 9.0 }, Combine::Cut);
    k.apply(Ask::on(Lands { body: STEPPED, from: LIPPED }, bite, Intent::RemovesVolumeInside)).expect("the bite");
}

/// A ROUNDING KEPT ON ITS SURFACE COMES BACK ONTO ITS FACE PAST A BITE: the front top edge of the bitten lip rounded R3
/// runs off the top where the lip is under 3 deep (|x - 10| < sqrt 7), is cut by the round face of the bite, and comes
/// back onto the top past it: `1900 - bite - (20 - 2 sqrt 7) A_full - int A_cut(w(x)) dx` left, the lip
/// `w(x) = 6 - sqrt(16 - (x - 10)^2)` deep over the bite, the integral by Simpson on 2000 steps.
#[test]
fn a_rounding_kept_on_its_surface_comes_back_onto_its_face_past_a_bite() {
    let full = 9.0 * (1.0 - std::f64::consts::FRAC_PI_4);
    let primitive = |u: f64| 0.5 * u * (9.0 - u * u).sqrt() + 4.5 * (u / 3.0).asin();
    let cut_at = |w: f64| 3.0 * w - (primitive(3.0) - primitive(3.0 - w));
    let half = 7.0_f64.sqrt();
    let steps = 2000_u32;
    let simpson: f64 = (0..=steps)
        .map(|k| {
            let x = 10.0 - half + 2.0 * half * f64::from(k) / f64::from(steps);
            let weight = if k == 0 || k == steps {
                1.0
            } else if k % 2 == 1 {
                4.0
            } else {
                2.0
            };
            weight * cut_at(6.0 - (16.0 - (x - 10.0) * (x - 10.0)).sqrt())
        })
        .sum::<f64>()
        * 2.0
        * half
        / f64::from(steps)
        / 3.0;
    let bite = 16.0 * 0.25_f64.acos() - 15.0_f64.sqrt();
    let want = 1900.0 - bite - (20.0 - 2.0 * half) * full - simpson;
    let mut k = Kernel::new();
    bitten(&mut k);
    let front = k.edge(STEPPED, Point3 { x: 5.0, y: 0.0, z: 10.0 });
    let kept = rounding(front, 3.0, BlendOverflow::KeepSurface, FilletPartial::Whole);
    k.apply(Ask::on(Lands { body: OUT, from: STEPPED }, kept, Intent::ChangesFaces)).expect("kept on its surface");
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
    let left = k.volume(OUT);
    assert!(
        matches!(sound, Answer::Validity(Validity::Sound)) && (left - want).abs() < WITHIN,
        "{sound:?}, {left} left, not {want}"
    );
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

/// AN EDGE GIVEN A SPAN OF ITS OWN IS ROUNDED OVER IT: the top front edge of the block given 0.1 to 0.4, the fillet's
/// span 0.25 to 0.75 - the section taken along 6, the ends square at x = 2 and x = 8, not at 5 and 15.
#[test]
fn an_edge_given_a_span_of_its_own_is_rounded_over_it_not_over_the_fillets() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(PLATE, block_at(Vec3 { x: 20.0, y: 10.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the block");
    let front = k.edge(PLATE, Point3 { x: 10.0, y: 0.0, z: 10.0 });
    let Work::Fillet(mut ask) = rounding(
        front,
        1.0,
        BlendOverflow::KeepEdge,
        FilletPartial::Span { start: Relative::of(0.25), end: Relative::of(0.75) },
    ) else {
        unreachable!("a rounding is a fillet")
    };
    ask.spans = vec![EdgeSpan { edges: vec![front], start: Relative::of(0.1), end: Relative::of(0.4) }];
    k.apply(Ask::on(Lands { body: OUT, from: PLATE }, Work::Fillet(ask), Intent::ChangesFaces)).expect("the span");
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
    let want = 2000.0 - 6.0 * (1.0 - std::f64::consts::FRAC_PI_4);
    let left = k.volume(OUT);
    let ends: Vec<f64> = k
        .faces(OUT)
        .into_iter()
        .filter(|f| f.normal.get().x.abs() > 1.0 - 1e-9 && f.at.y < 1.0 && f.at.z > 9.0)
        .map(|f| f.at.x)
        .collect();
    let squared = [2.0, 8.0].iter().all(|x| ends.iter().any(|at| (at - x).abs() < 1e-6));
    assert!(
        matches!(sound, Answer::Validity(Validity::Sound)) && (left - want).abs() < WITHIN && squared,
        "{sound:?}, {left} left, not {want}; ends at {ends:?}"
    );
}
