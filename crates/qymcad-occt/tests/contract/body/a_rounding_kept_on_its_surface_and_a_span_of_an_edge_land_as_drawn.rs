//! A ROUNDING KEPT ON ITS SURFACE AND A SPAN OF AN EDGE LAND AS DRAWN. Kept on its surface: a plate with a lip 5 deep
//! for x < 10 and 2 deep past it, its step square across apart from the edge the rounding runs off at, is cut by the
//! back of the shallow lip and cuts the end of the deep one, and rolled along the edge it is built too; a lip bitten by
//! a round runs off its top and comes back onto it, the volume by the section integrated. A span: the top front edge of
//! a block 20 x 10 x 10 rounded R1 from 0.25 to 0.75 of its length takes off the section 1 - pi/4 along 10, and the two
//! ends are cut square by faces whose normals run along the edge, at x = 5 and x = 15.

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
/// The middle of the front top edge of the plate with its lip, 20 long once the lips' fronts merge: a point off its
/// middle stands as near the middle of an edge of the back of the lip.
const FRONT_MIDDLE: Point3 = Point3 { x: 10.0, y: 0.0, z: 10.0 };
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
        turned: Vec::new(),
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
    let front = k.edge(STEPPED, FRONT_MIDDLE);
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
    let front = on_edge.edge(STEPPED, FRONT_MIDDLE);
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
    let front = k.edge(STEPPED, FRONT_MIDDLE);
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

/// How a span of an edge is worked: rounded R1 or bevelled 1.
#[derive(Clone, Copy, Debug)]
enum Worked {
    Rounded,
    Bevelled,
}

/// A span of the edge: where it starts and ends, shares of its length.
#[derive(Clone, Copy, Debug)]
struct SpanOn {
    start: f64,
    end: f64,
}

/// A SPAN RUNNING TO A VERTEX LEAVES NO PIECE OF THE EDGE THERE, ROUNDED OR BEVELLED: the top front edge of a block 20 x
/// 10 x 10 rounded R1 or bevelled 1 from its start to its middle, from its middle to its end, and over its middle half,
/// each after the same blend of the whole edge was built on the same body: the section is taken off along the span
/// (1 - pi/4 a rounding, 0.5 a bevel), the body is sound, and an end is cut square where the span ends inside the edge
/// (x = 10; x = 5 and 15), none at a vertex. The whole edge built first shows a span remembered as the whole edge.
#[test]
fn a_span_running_to_a_vertex_leaves_no_piece_of_the_edge_there_rounded_or_bevelled() {
    let mut wrong = Vec::new();
    for worked in [Worked::Rounded, Worked::Bevelled] {
        for span in
            [SpanOn { start: 0.0, end: 0.5 }, SpanOn { start: 0.5, end: 1.0 }, SpanOn { start: 0.25, end: 0.75 }]
        {
            let mut k = Kernel::new();
            k.apply(Ask::new_body(
                PLATE,
                block_at(Vec3 { x: 20.0, y: 10.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody),
            ))
            .expect("the block");
            let front = k.edge(PLATE, Point3 { x: 10.0, y: 0.0, z: 10.0 });
            let partial = FilletPartial::Span { start: Relative::of(span.start), end: Relative::of(span.end) };
            // the blend of the edge over `partial`
            let make = |partial: FilletPartial| match worked {
                Worked::Rounded => rounding(front, 1.0, BlendOverflow::KeepEdge, partial),
                Worked::Bevelled => Work::Chamfer(qymcad_kernel_port::ChamferAsk {
                    overflow: BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![front] },
                    size: qymcad_kernel_port::ChamferSize::Equal { leg: Length::mm(1.0) },
                    sets: Vec::new(),
                    turned: Vec::new(),
                    chain: ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                    partial,
                    spans: Vec::new(),
                }),
            };
            let section = match worked {
                Worked::Rounded => 1.0 - std::f64::consts::FRAC_PI_4,
                Worked::Bevelled => 0.5,
            };
            // the same blend of the whole edge first, on the same body: a span is another body
            k.apply(Ask::on(Lands { body: STEPPED, from: PLATE }, make(FilletPartial::Whole), Intent::ChangesFaces))
                .expect("the whole edge");
            if let Err(refused) =
                k.apply(Ask::on(Lands { body: OUT, from: PLATE }, make(partial), Intent::ChangesFaces))
            {
                wrong.push(format!("{worked:?} {span:?}: refused {refused:?}"));
                continue;
            }
            let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
            let want = 2000.0 - 20.0 * (span.end - span.start) * section;
            let left = k.volume(OUT);
            let ends: Vec<f64> = k
                .faces(OUT)
                .into_iter()
                .filter(|f| f.normal.get().x.abs() > 1.0 - 1e-9 && f.at.y < 1.0 && f.at.z > 9.0)
                .map(|f| f.at.x)
                .collect();
            // a cap where the span ends inside the edge, none at a vertex
            let inside: Vec<f64> =
                [span.start, span.end].into_iter().filter(|s| *s > 0.0 && *s < 1.0).map(|s| 20.0 * s).collect();
            let capped =
                ends.len() == inside.len() && inside.iter().all(|x| ends.iter().any(|at| (at - x).abs() < 1e-6));
            let faces = k.faces(OUT).len();
            if !matches!(sound, Answer::Validity(Validity::Sound)) || (left - want).abs() >= WITHIN || !capped {
                wrong.push(format!(
                    "{worked:?} {span:?}: {sound:?}, {left} left, not {want}; ends at {ends:?}, {faces} faces"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A body a rounding left to choose is tried on: how it is made, the point of its edge rounded, the radius.
struct Chosen {
    made: fn(&mut Kernel),
    edge: Point3,
    radius: f64,
}

/// The block 20 x 10 x 10 as body [`STEPPED`]: its front top edge rounded R10 is the limit of its faces, built only
/// by the exact construction of the limit.
fn whole_block(k: &mut Kernel) {
    k.apply(Ask::new_body(STEPPED, block_at(Vec3 { x: 20.0, y: 10.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the block");
}

/// What a rounding of `chosen` asked with `overflow` leaves, sound, or its refusal.
fn left_by(chosen: &Chosen, overflow: BlendOverflow) -> Result<f64, String> {
    let mut k = Kernel::new();
    (chosen.made)(&mut k);
    let front = k.edge(STEPPED, chosen.edge);
    k.apply(Ask::on(
        Lands { body: OUT, from: STEPPED },
        rounding(front, chosen.radius, overflow, FilletPartial::Whole),
        Intent::ChangesFaces,
    ))
    .map_err(|r| format!("{r:?}"))?;
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
    if matches!(sound, Answer::Validity(Validity::Sound)) { Ok(k.volume(OUT)) } else { Err(format!("{sound:?}")) }
}

/// A ROUNDING LEFT TO CHOOSE ROLLS ALONG ITS EDGES IF THAT BUILDS, ELSE KEEPS TO ITS SURFACE, over a table: the
/// stepped lip, the bitten lip (both build, the kept one takes off another volume) and the limit R10 of a block of 10
/// high (built by the exact construction). On each, Auto leaves what the rounding rolled along the edge leaves where
/// that builds, else what the one kept to the surface leaves, else it is refused with the refusal of the roll.
#[test]
fn a_rounding_left_to_choose_rolls_along_its_edges_if_that_builds_else_keeps_to_its_surface() {
    let table = [
        Chosen { made: stepped, edge: FRONT_MIDDLE, radius: 3.0 },
        Chosen { made: bitten, edge: FRONT_MIDDLE, radius: 3.0 },
        Chosen { made: whole_block, edge: Point3 { x: 10.0, y: 0.0, z: 10.0 }, radius: 10.0 },
    ];
    for (row, chosen) in table.iter().enumerate() {
        let auto = left_by(chosen, BlendOverflow::Auto);
        let rolled = left_by(chosen, BlendOverflow::KeepEdge);
        let kept = left_by(chosen, BlendOverflow::KeepSurface);
        let want = rolled.clone().or_else(|_| kept.clone());
        let agrees = match (&auto, &want) {
            (Ok(a), Ok(w)) => (a - w).abs() < WITHIN,
            (Err(a), Err(_)) => Some(a) == rolled.as_ref().err(),
            _ => false,
        };
        assert!(agrees, "row {row}: Auto {auto:?}, rolled {rolled:?}, kept {kept:?}");
    }
    // the bitten lip tells the two ways apart: rolled along the edge it takes off another volume than kept
    let bitten_lip = &table[1];
    let rolled = left_by(bitten_lip, BlendOverflow::KeepEdge).expect("the bitten lip rolled");
    let kept = left_by(bitten_lip, BlendOverflow::KeepSurface).expect("the bitten lip kept");
    assert!((rolled - kept).abs() > 1e-2, "rolled {rolled} and kept {kept} alike: the table tells nothing");
    // the limit is built by Auto, not refused
    assert!(left_by(&table[2], BlendOverflow::Auto).is_ok(), "the limit R10 refused by Auto");
}

/// Where a span starts and ends: shares of an edge, or the x it runs over.
#[derive(Clone, Copy)]
struct Shares {
    start: f64,
    end: f64,
}

/// A row of the laws over a span: the top edge of the block 20 x 10 x 10 at `y`, the radii at its vertices (by x), a
/// point at `point_share` of the edge from its end at x = 0 (none at 0), the fallback, the transition, whether the span
/// is the fillet's or the edge's own, and the radius the law has at x, which the volume is drawn from.
struct LawRow {
    y: f64,
    at_left: Option<f64>,
    at_right: Option<f64>,
    point: Option<GivenAt>,
    default: f64,
    transition: qymcad_kernel_port::RadiusTransition,
    own_span: SpanOf,
    radius: fn(f64) -> f64,
}

/// A radius given at a share of an edge from its end at x = 0.
#[derive(Clone, Copy)]
struct GivenAt {
    share: f64,
    radius: f64,
}

/// Whose span a row rounds: the fillet's, or the edge's own (the fillet's then 0.1 to 0.9).
#[derive(Clone, Copy, PartialEq, Eq)]
enum SpanOf {
    Fillet,
    Edge,
}

/// What the rounding of `row` takes off over the span `start` to `end` of its edge, sound.
fn taken_by_span_of_a_law(row: &LawRow, over: Shares) -> f64 {
    let Shares { start, end } = over;
    let mut k = Kernel::new();
    k.apply(Ask::new_body(PLATE, block_at(Vec3 { x: 20.0, y: 10.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the block");
    let edge = k.edge(PLATE, Point3 { x: 10.0, y: row.y, z: 10.0 });
    let end_at = |x: f64| Point3 { x, y: row.y, z: 10.0 };
    let vertex = |x: f64, given: Option<f64>| {
        given.map(|radius| qymcad_kernel_port::RadiusAt { at: end_at(x), radius: Length::mm(radius) })
    };
    let at = vertex(0.0, row.at_left).into_iter().chain(vertex(20.0, row.at_right)).collect();
    let along = row
        .point
        .map(|p| qymcad_kernel_port::RadiusAlong {
            edge,
            from: end_at(0.0),
            toward: end_at(5.0),
            share: Relative::of(p.share),
            radius: Length::mm(p.radius),
        })
        .into_iter()
        .collect();
    let span = FilletPartial::Span { start: Relative::of(start), end: Relative::of(end) };
    let partial = match row.own_span {
        SpanOf::Fillet => span,
        SpanOf::Edge => FilletPartial::Span { start: Relative::of(0.1), end: Relative::of(0.9) },
    };
    let spans = match row.own_span {
        SpanOf::Fillet => Vec::new(),
        SpanOf::Edge => vec![EdgeSpan { edges: vec![edge], start: Relative::of(start), end: Relative::of(end) }],
    };
    let work = Work::Fillet(FilletAsk {
        spans,
        partial,
        overflow: BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Varied { default: Length::mm(row.default), at, along, transition: row.transition },
        chain: ChainReach::Tangent,
        corner: FilletCorner::Ball,
        section: FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: OUT, from: PLATE }, work, Intent::ChangesFaces)).expect("the span of a law rounded");
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
    assert!(matches!(sound, Answer::Validity(Validity::Sound)), "{start} to {end}: {sound:?}");
    2000.0 - k.volume(OUT)
}

/// What a rounding of the radius `radius(x)` across a square corner takes off from x = `from` to `to`: its section
/// `r^2 (1 - pi/4)` integrated by Simpson on 2000 steps.
fn drawn(radius: fn(f64) -> f64, over: Shares) -> f64 {
    let Shares { start: from, end: to } = over;
    let steps = 2000_u32;
    let h = (to - from) / f64::from(steps);
    let sum: f64 = (0..=steps)
        .map(|k| {
            let weight = if k == 0 || k == steps {
                1.0
            } else if k % 2 == 1 {
                4.0
            } else {
                2.0
            };
            weight * radius(from + h * f64::from(k)).powi(2)
        })
        .sum();
    (1.0 - std::f64::consts::FRAC_PI_4) * sum * h / 3.0
}

/// A SPAN OF AN EDGE TAKES THE RADIUS ITS LAW HAS THERE, over a table: a point a fifth along from x = 0 (outside the
/// span 0.25 to 0.75, x = 5 to 15) peaks the law there, so a law read mirrored or counted from the other end takes off
/// another volume; the same on the back edge, which the body walks the other way; a fallback apart from the radius at
/// the one vertex given; a smooth transition; the span the edge's own. Each takes off its law's volume over x = 5 to
/// 15, and the span 0.25 to 0.75 what its halves 0.25 to 0.5 and 0.5 to 0.75 take off together.
#[test]
fn a_span_of_an_edge_takes_the_radius_its_law_has_there() {
    use qymcad_kernel_port::RadiusTransition::{Smooth, Straight};
    let peaked = GivenAt { share: 0.2, radius: 3.0 };
    let table = [
        LawRow {
            y: 0.0,
            at_left: Some(1.0),
            at_right: Some(1.0),
            point: Some(peaked),
            default: 1.0,
            transition: Straight,
            own_span: SpanOf::Fillet,
            radius: |x| 3.0 - (x - 4.0) / 8.0,
        },
        LawRow {
            y: 10.0,
            at_left: Some(1.0),
            at_right: Some(1.0),
            point: Some(peaked),
            default: 1.0,
            transition: Straight,
            own_span: SpanOf::Fillet,
            radius: |x| 3.0 - (x - 4.0) / 8.0,
        },
        LawRow {
            y: 0.0,
            at_left: Some(2.0),
            at_right: None,
            point: None,
            default: 1.0,
            transition: Straight,
            own_span: SpanOf::Fillet,
            radius: |x| 2.0 - x / 20.0,
        },
        LawRow {
            y: 0.0,
            at_left: Some(1.0),
            at_right: Some(3.0),
            point: None,
            default: 1.0,
            transition: Smooth,
            own_span: SpanOf::Fillet,
            radius: |x| {
                let t = x / 20.0;
                1.0 + 2.0 * t * t * (3.0 - 2.0 * t)
            },
        },
        LawRow {
            y: 0.0,
            at_left: Some(1.0),
            at_right: Some(1.0),
            point: Some(peaked),
            default: 1.0,
            transition: Straight,
            own_span: SpanOf::Edge,
            radius: |x| 3.0 - (x - 4.0) / 8.0,
        },
    ];
    for (n, row) in table.iter().enumerate() {
        let span = |start, end| taken_by_span_of_a_law(row, Shares { start, end });
        let whole = span(0.25, 0.75);
        let halves = span(0.25, 0.5) + span(0.5, 0.75);
        let want = drawn(row.radius, Shares { start: 5.0, end: 15.0 });
        assert!(
            (whole - halves).abs() < 1e-3 && (whole - want).abs() < 1e-2,
            "row {n}: the span took off {whole}, its halves {halves}, the law {want}"
        );
    }
}

/// A ROUNDING ROLLED ALONG THE EDGE OF A LIP TAKES OFF LESS THAN ONE KEPT TO ITS SURFACE: over the shallow half of the
/// stepped lip (2 deep, R3) the ball kept on its edge turns about the point where it touched the step (a horn torus),
/// touches the lip's edge (y = 2, z = 10) and rolls on along it, its centre at (y 3, z 10 - sqrt 8); kept to its
/// surface it stays on the plane of the top at (3, 7) and is cut by the back of the lip. Integrated over the union of
/// the balls along each path: 1835.2188 mm^3 kept on its edge, 1831.9369 kept to its surface.
#[test]
fn a_rounding_rolled_along_the_edge_of_a_lip_takes_off_less_than_one_kept_to_its_surface() {
    let stepped_lip = Chosen { made: stepped, edge: FRONT_MIDDLE, radius: 3.0 };
    let rolled = left_by(&stepped_lip, BlendOverflow::KeepEdge).expect("rolled along the edge");
    let kept = left_by(&stepped_lip, BlendOverflow::KeepSurface).expect("kept to the surface");
    assert!(
        (rolled - 1835.2188).abs() < 1e-3 && (kept - 1831.9369).abs() < 1e-3,
        "rolled along the edge {rolled}, not 1835.2188; kept to the surface {kept}, not 1831.9369"
    );
}

/// A SPAN OF AN EDGE BETWEEN A PLANE AND A CYLINDER IS ROUNDED BETWEEN TWO FLAT ENDS: a quarter disc of R10 on the
/// table raised 20, the upright edge where its flat side x = 0 meets its round side (x 0, y 10) given the span 0.25 to
/// 0.75 and rounded R1 - each end flat in the plane z = 5 or z = 15, bounded by the section of the round side by it: 10
/// A taken, A = 50 atan(1/h) - h/2 - acos(-1/9)/2, h = sqrt 80, 1568.257865880 left of 1570.796326795. Reported
/// behaviour: the span between a plane and a cylinder was refused, its ends not capped.
#[test]
fn a_span_of_an_edge_between_a_plane_and_a_cylinder_is_rounded_between_two_flat_ends() {
    use qymcad_curve2::{Arc2, Curve, Segment2, Sweep};
    let mut k = Kernel::new();
    let sides = [
        Curve::Line(Segment2 {
            from: qymcad_math::Point2 { x: 0.0, y: 0.0 },
            to: qymcad_math::Point2 { x: 10.0, y: 0.0 },
        }),
        Curve::Round(Arc2 {
            centre: qymcad_math::Point2 { x: 0.0, y: 0.0 },
            radius: 10.0,
            start: qymcad_math::Angle::ZERO,
            sweep: Sweep::Part(qymcad_math::Angle::degrees(90.0)),
        }),
        Curve::Line(Segment2 {
            from: qymcad_math::Point2 { x: 0.0, y: 10.0 },
            to: qymcad_math::Point2 { x: 0.0, y: 0.0 },
        }),
    ];
    let quarter = Work::Prism(qymcad_kernel_port::PrismAsk {
        profiles: crate::contract::fixture::on_table(qymcad_curve2::wire::encode_curves(&sides)),
        reach: crate::contract::merges::up(20.0),
        combine: Combine::NewBody,
    });
    k.apply(Ask::new_body(PLATE, quarter)).expect("the quarter disc");
    let edge = k.edge(PLATE, Point3 { x: 0.0, y: 10.0, z: 10.0 });
    let span = FilletPartial::Span { start: Relative::of(0.25), end: Relative::of(0.75) };
    let landed = k.apply(Ask::on(
        Lands { body: OUT, from: PLATE },
        rounding(edge, 1.0, BlendOverflow::KeepEdge, span),
        Intent::ChangesFaces,
    ));
    let h = 80f64.sqrt();
    let across = 50.0 * (1.0 / h).atan() - h / 2.0 - (-1.0f64 / 9.0).acos() / 2.0;
    let want = std::f64::consts::PI * 100.0 / 4.0 * 20.0 - 10.0 * across;
    let sound = landed.as_ref().ok().map(|_| k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) }));
    let left = k.volume(OUT);
    let ends: Vec<f64> = k
        .faces(OUT)
        .into_iter()
        .filter(|f| f.normal.get().z.abs() > 1.0 - 1e-9 && f.at.x < 1.0 && f.at.y > 9.0)
        .map(|f| f.at.z)
        .collect();
    let flat = [5.0, 15.0].iter().all(|z| ends.iter().any(|at| (at - z).abs() < 1e-6));
    assert!(
        matches!(sound, Some(Answer::Validity(Validity::Sound))) && (left - want).abs() < 1e-4 && flat,
        "{:?}, {sound:?}, {left} left, not {want}; ends at {ends:?}",
        landed.err()
    );
}

/// A BEVEL OF A SPAN OF EDGES MEETING AT A MITRED CORNER BEVELS THE SPANS ALONE: the top front edge (20 long) and the
/// top right edge (10 long) of a block 20 x 10 x 10, meeting at the corner (20, 0, 10), bevelled 1 with their corner
/// mitred over the middle half of each - the triangle 0.5 taken along 10 and 5, 7.5 in all, the body sound: the mitre's
/// exact construction lays whole edges and is not taken for a span.
#[test]
fn a_bevel_of_a_span_of_edges_meeting_at_a_mitred_corner_bevels_the_spans_alone() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(PLATE, block_at(Vec3 { x: 20.0, y: 10.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the block");
    let front = k.edge(PLATE, Point3 { x: 10.0, y: 0.0, z: 10.0 });
    let right = k.edge(PLATE, Point3 { x: 20.0, y: 5.0, z: 10.0 });
    let work = Work::Chamfer(qymcad_kernel_port::ChamferAsk {
        overflow: BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![front, right] },
        size: qymcad_kernel_port::ChamferSize::Equal { leg: Length::mm(1.0) },
        sets: Vec::new(),
        turned: Vec::new(),
        chain: ChainReach::Asked,
        corner: qymcad_kernel_port::ChamferCorner::Mitre,
        partial: FilletPartial::Span { start: Relative::of(0.25), end: Relative::of(0.75) },
        spans: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: OUT, from: PLATE }, work, Intent::ChangesFaces)).expect("the spans bevelled");
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
    let left = k.volume(OUT);
    let want = 2000.0 - 7.5;
    assert!(
        matches!(sound, Answer::Validity(Validity::Sound)) && (left - want).abs() < WITHIN,
        "{sound:?}, {left} left, not {want}"
    );
}
