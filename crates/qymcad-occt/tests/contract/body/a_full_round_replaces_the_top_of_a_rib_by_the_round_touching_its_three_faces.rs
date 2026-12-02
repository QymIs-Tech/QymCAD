//! A FULL ROUND REPLACES THE TOP OF A RIB BY THE ROUND TOUCHING ITS THREE FACES: a rib 40 long, `w` wide and 10 high
//! standing on a plate 40 x 40 x 5, its top asked by its four edges - the kernel finds the two edges with its sides,
//! the radius the three faces hold (w / 2 between parallel sides) and rounds them, eating the top whole: the body is
//! sound and takes off 40 (w r - pi r^2 / 2) with r = w / 2, for widths 2, 4 and 6. A face with no two flat sides
//! running the same way along it - the top of a cylinder - is refused `FullRoundNotFound`.

use std::f64::consts::PI;

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, Combine, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, FilletSection, Intent,
    Question, RefusalReason, Validity, Work,
};
use qymcad_math::{Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_at, rod_at};

/// The plate, the plate with its rib, the full round.
const PLATE: u64 = 1;
const RIBBED: u64 = 2;
const OUT: u64 = 3;
/// The length and the height of the rib.
const LONG: f64 = 40.0;
const HIGH: f64 = 10.0;
/// How far what the round takes off may stand from the drawing, mm^3.
const WITHIN: f64 = 1e-4;

/// The full round of the top of the body `body` of `k`, its edges asked by the middles `at`.
fn full_round(k: &mut Kernel, body: u64, at: &[Point3]) -> Result<(), RefusalReason> {
    let edges = at.iter().map(|p| k.edge(body, *p)).collect();
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges },
        radius: FilletRadius::FullRound,
        chain: ChainReach::Asked,
        corner: FilletCorner::Ball,
        section: FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: OUT, from: body }, work, Intent::ChangesFaces)).map(|_| ()).map_err(|r| r.reason)
}

#[test]
fn a_full_round_of_a_rib_takes_off_the_section_of_its_top_and_eats_the_top_whole() {
    let mut faults = Vec::new();
    for wide in [2.0_f64, 4.0, 6.0] {
        let mut k = Kernel::new();
        let plate = block_at(Vec3 { x: LONG, y: 40.0, z: 5.0 }, Point3::ORIGIN, Combine::NewBody);
        k.apply(Ask::new_body(PLATE, plate)).expect("the plate");
        let low = 20.0 - wide / 2.0;
        let rib = block_at(Vec3 { x: LONG, y: wide, z: HIGH }, Point3 { x: 0.0, y: low, z: 5.0 }, Combine::Add);
        k.apply(Ask::on(Lands { body: RIBBED, from: PLATE }, rib, Intent::AddsVolume)).expect("the rib");
        let top = 5.0 + HIGH;
        let at = [
            Point3 { x: 20.0, y: low, z: top },
            Point3 { x: 20.0, y: low + wide, z: top },
            Point3 { x: 0.0, y: 20.0, z: top },
            Point3 { x: LONG, y: 20.0, z: top },
        ];
        if let Err(reason) = full_round(&mut k, RIBBED, &at) {
            faults.push(format!("{wide} wide: refused {reason:?}"));
            continue;
        }
        let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
        let r = wide / 2.0;
        let want = LONG * (wide * r - PI * r * r / 2.0);
        let taken = k.volume(RIBBED) - k.volume(OUT);
        if !matches!(sound, Answer::Validity(Validity::Sound)) || (taken - want).abs() > WITHIN {
            faults.push(format!("{wide} wide: {sound:?}, took off {taken}, not {want}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_full_round_of_a_face_with_no_two_sides_running_its_way_is_refused_in_words() {
    let mut k = Kernel::new();
    let rod = rod_at(Rod { radius: 5.0, height: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(PLATE, rod)).expect("the cylinder");
    let refused = full_round(&mut k, PLATE, &[Point3 { x: 5.0, y: 0.0, z: 10.0 }, Point3 { x: -5.0, y: 0.0, z: 10.0 }]);
    assert_eq!(refused, Err(RefusalReason::FullRoundNotFound));
}
