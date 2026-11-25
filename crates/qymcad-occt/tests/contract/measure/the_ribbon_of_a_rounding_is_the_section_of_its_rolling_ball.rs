//! THE RIBBON OF A ROUNDING IS THE SECTION OF ITS ROLLING BALL: asked at stations along an edge with a radius, the
//! answer is the centre of the ball of that radius touching both faces and the two points it touches them at - inside
//! the body at a convex edge (the top front edge of a block of 10, R3: the centre 3 in from the top and from the
//! front), outside it at a concave one (the root of a boss on a plate, R2: the centre 2 out from the plate and from the
//! boss); the stations run from end to end of the edge. An edge with no two faces of its own answers no section; a
//! radius of no size is refused.

use qymcad_kernel_port::{
    Answer, BodyKey, Combine, Junction, NameId, Question, RefusalReason, RibbonSection, StationCount,
};
use qymcad_math::{Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_at, block_work, rod_at};

/// The body asked.
const BODY: u64 = 1;
/// The plate a boss is united on.
const PLATE: u64 = 2;
/// The stations asked along an edge.
const STATIONS: u32 = 5;
/// How far a point may stand from the drawing, mm.
const WITHIN: f64 = 1e-6;

/// The sections of the ribbon of `radius` along `edge` of `body`.
fn ribbon(k: &Kernel, body: u64, edge: NameId, radius: f64) -> Vec<RibbonSection> {
    let stations = StationCount::of(STATIONS).expect("a count of stations");
    let question = Question::BlendRibbon { body: BodyKey::from_bits(body), edge, radius: Length::mm(radius), stations };
    let answer = k.ask(&question);
    let Answer::BlendRibbon(sections) = answer else { panic!("a ribbon question answered {answer:?}") };
    sections
}

/// A section as drawn, from the point of the edge: where the centre and the two points of touch stand off it.
struct Drawn {
    centre: Vec3,
    /// Where it touches one face, and the other.
    one: Vec3,
    other: Vec3,
    /// Where the edge runs along x, from and to.
    from: f64,
    to: f64,
}

/// The faults of `sections` against `drawn`.
fn faults_of(what: &str, sections: &[RibbonSection], drawn: &Drawn) -> Vec<String> {
    let mut faults = Vec::new();
    if usize::try_from(STATIONS).ok() != Some(sections.len()) {
        faults.push(format!("{what}: {} sections, not {STATIONS}", sections.len()));
        return faults;
    }
    let near = |a: Point3, b: Point3| a.distance(b) <= WITHIN;
    for section in sections {
        let at = section.at;
        let one = at + drawn.one;
        let other = at + drawn.other;
        let touches_right = (near(section.first, one) && near(section.second, other))
            || (near(section.first, other) && near(section.second, one));
        if !near(section.centre, at + drawn.centre) || !touches_right {
            faults.push(format!("{what}: {section:?}"));
        }
    }
    let first = sections.first().map(|s| s.at.x);
    let last = sections.last().map(|s| s.at.x);
    let runs = |x: Option<f64>, want: f64| x.is_some_and(|x| (x - want).abs() <= WITHIN);
    if !(runs(first, drawn.from) && runs(last, drawn.to) || runs(first, drawn.to) && runs(last, drawn.from)) {
        faults.push(format!("{what}: the stations run from {first:?} to {last:?}, not end to end"));
    }
    faults
}

#[test]
fn the_ribbon_of_a_rounding_is_the_section_of_its_rolling_ball_inside_a_convex_edge_and_outside_a_concave_one() {
    let v = |x: f64, y: f64, z: f64| Vec3 { x, y, z };
    let mut faults = Vec::new();
    // the top front edge of a block of 10, R3: the ball inside, touching the top 3 back and the front 3 down
    let mut k = Kernel::new();
    k.block(BODY, 10.0, Point3::ORIGIN);
    let top_front = k.edge(BODY, Point3 { x: 5.0, y: 0.0, z: 10.0 });
    let convex =
        Drawn { centre: v(0.0, 3.0, -3.0), one: v(0.0, 3.0, 0.0), other: v(0.0, 0.0, -3.0), from: 0.0, to: 10.0 };
    faults.extend(faults_of("convex", &ribbon(&k, BODY, top_front, 3.0), &convex));
    // the front root of a block of 10 on a plate 20 x 20 x 10, R2: the ball outside, on the plate 2 out and on the boss
    // 2 up
    let mut k = Kernel::new();
    let plate = block_at(Vec3 { x: 20.0, y: 20.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(PLATE, plate)).expect("the plate");
    let boss = block_work(10.0, Point3 { x: 5.0, y: 5.0, z: 10.0 }, Combine::Add);
    k.apply(Ask::on(Lands { body: BODY, from: PLATE }, boss, qymcad_kernel_port::Intent::AddsVolume))
        .expect("the boss");
    let root = k.edge(BODY, Point3 { x: 10.0, y: 5.0, z: 10.0 });
    let concave =
        Drawn { centre: v(0.0, -2.0, 2.0), one: v(0.0, -2.0, 0.0), other: v(0.0, 0.0, 2.0), from: 5.0, to: 15.0 };
    faults.extend(faults_of("concave", &ribbon(&k, BODY, root, 2.0), &concave));
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_ribbon_of_a_radius_of_no_size_is_refused() {
    let mut k = Kernel::new();
    k.block(BODY, 10.0, Point3::ORIGIN);
    let edge = k.edge(BODY, Point3 { x: 5.0, y: 0.0, z: 10.0 });
    let stations = StationCount::of(STATIONS).expect("a count of stations");
    let asked = k.session().ask(&Question::BlendRibbon {
        body: BodyKey::from_bits(BODY),
        edge,
        radius: Length::mm(0.0),
        stations,
    });
    assert!(
        matches!(asked, Err(ref refused) if matches!(refused.reason, RefusalReason::NotAboveZero { .. })),
        "{asked:?}"
    );
}

#[test]
fn the_seam_of_a_cylinder_has_no_two_faces_and_answers_no_section() {
    let mut k = Kernel::new();
    let rod = rod_at(Rod { radius: 5.0, height: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(BODY, rod)).expect("the cylinder");
    // the seam itself: the edge nearest a point never answers a seam
    let seam = k.edges(BODY).into_iter().find(|e| e.junction == Junction::Seam).expect("the seam").edge.name;
    let sections = ribbon(&k, BODY, seam, 1.0);
    assert!(sections.is_empty(), "the seam answered {sections:?}");
}
