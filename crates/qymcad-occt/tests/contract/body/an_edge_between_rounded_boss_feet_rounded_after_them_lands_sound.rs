//! AN EDGE BETWEEN ROUNDED BOSS FEET, ROUNDED AFTER THEM, LANDS SOUND: a triangle of side 60, 5 thick, a boss R6 12
//! high on each corner, its seam facing away from the middle of the plate, the three feet rounded R0.5, R1, R2 or R3 first, then the plate's front edge at z = 5 rounded
//! R2 on its own - its stripe running on tangentially into the foot roundings. It lands a sound body taking material
//! off, or is refused saying the largest radius its edge takes - or, taking none, that its ends run into the smooth
//! junction of the feet's rounding, as they do; never landed broken. Reported behaviour: after the feet rounded R1 the
//! edge R2 came out with the wires of the plate's side and of the boss walls crossing themselves; after the feet R2 it
//! was not built. An edge R3 asked rolled along its edge, whose end closes on no face there, lands kept on the surface
//! of its faces past their edges and says so; left to choose, it says nothing.

use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    Answer, BlendOverflow, BodyKey, Combine, EdgeChoice, EdgeTakes, Intent, LandingNote, PrimitiveAsk, PrismAsk,
    Question, RefusalReason, TakesNothing, Validity, Work,
};
use qymcad_math::{Angle, Placement, Point2, Point3, Rotation3, Unit3};

use crate::contract::cross_shapes::{fillet, with_overflow};
use crate::contract::fixture::{Ask, Kernel, Lands, Rod, on_table, rod_at};
use crate::contract::merges::up;

/// The plate's thickness, mm.
const THICK: f64 = 5.0;
/// The radius of a boss, mm.
const BOSS: f64 = 6.0;
/// The body the edge is rounded on, and the rounding.
const FEET: u64 = 10;
const OUT: u64 = 11;

/// The corners of the plate.
fn corners() -> [Point2; 3] {
    [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 60.0, y: 0.0 }, Point2 { x: 30.0, y: 30.0 * 3f64.sqrt() }]
}

/// The plate with its bosses, their feet rounded `feet`, landed as [`FEET`].
fn feet_rounded(k: &mut Kernel, feet: f64) {
    let [a, b, c] = corners();
    let side = |from, to| Curve::Line(Segment2 { from, to });
    let plate = Work::Prism(PrismAsk {
        profiles: on_table(encode_curves(&[side(a, b), side(b, c), side(c, a)])),
        reach: up(THICK),
        combine: Combine::NewBody,
    });
    k.apply(Ask::new_body(1, plate)).expect("the plate");
    let mut from = 1;
    for corner in corners() {
        let at = Point3 { x: corner.x, y: corner.y, z: 0.0 };
        // the seam of each boss faces away from the middle of the plate, not along the edge rounded after the feet
        let away = Angle::radians((corner.y - 17.32).atan2(corner.x - 30.0));
        let boss = match rod_at(Rod { radius: BOSS, height: 12.0 }, at, Combine::Add) {
            Work::Primitive(PrimitiveAsk { shape, placement, combine }) => Work::Primitive(PrimitiveAsk {
                shape,
                placement: Placement { rotation: Rotation3::about(Unit3::Z, away), shift: placement.shift },
                combine,
            }),
            other => other,
        };
        k.apply(Ask::on(Lands { body: from + 1, from }, boss, Intent::AddsVolume)).expect("a boss");
        from += 1;
    }
    let foot = |p: Point3| {
        (p.z - THICK).abs() < 1e-6 && corners().iter().any(|c| ((p.x - c.x).hypot(p.y - c.y) - BOSS).abs() < 1e-3)
    };
    let edges = k.edges(from).into_iter().filter(|e| foot(e.edge.middle)).map(|e| e.edge.name).collect();
    k.apply(Ask::on(Lands { body: FEET, from }, fillet(EdgeChoice::Named { edges }, feet), Intent::ChangesFaces))
        .expect("the feet rounded");
}

#[test]
fn an_edge_between_rounded_boss_feet_rounded_after_them_lands_sound_or_says_what_it_takes() {
    let mut faults = Vec::new();
    for feet in [0.5, 1.0, 2.0, 3.0] {
        let mut k = Kernel::new();
        feet_rounded(&mut k, feet);
        let front = k.edge(FEET, Point3 { x: 30.0, y: 0.0, z: THICK });
        let asked = fillet(EdgeChoice::Named { edges: vec![front] }, 2.0);
        match k.apply(Ask::on(Lands { body: OUT, from: FEET }, asked, Intent::ChangesFaces)) {
            Ok(_) => {
                let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
                if !matches!(sound, Answer::Validity(Validity::Sound)) || k.volume(OUT) >= k.volume(FEET) {
                    faults.push(format!("feet R{feet}: landed {sound:?}, {} of {}", k.volume(OUT), k.volume(FEET)));
                }
            }
            Err(refused) => {
                let says = matches!(&refused.reason, RefusalReason::FilletRadiusTooBig { issues, .. }
                    if issues.iter().all(|i| matches!(i.takes,
                        EdgeTakes::UpTo { .. } | EdgeTakes::Nothing { why: TakesNothing::EndsAtSmoothJunction })));
                if !says {
                    faults.push(format!("feet R{feet}: refused {:?}", refused.reason));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_edge_r3_rolled_on_its_edge_between_rounded_boss_feet_lands_kept_on_its_surface_and_says_so() {
    let mut faults = Vec::new();
    for feet in [0.5, 1.0, 2.0, 3.0] {
        for asked in [BlendOverflow::KeepEdge, BlendOverflow::Auto] {
            let mut k = Kernel::new();
            feet_rounded(&mut k, feet);
            let front = k.edge(FEET, Point3 { x: 30.0, y: 0.0, z: THICK });
            let rounding = with_overflow(fillet(EdgeChoice::Named { edges: vec![front] }, 3.0), asked);
            match k.apply(Ask::on(Lands { body: OUT, from: FEET }, rounding, Intent::ChangesFaces)) {
                Ok(landed) => {
                    let said =
                        landed.notes.iter().any(|note| matches!(note, LandingNote::KeptOnSurface { contours: 1 }));
                    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
                    if !matches!(sound, Answer::Validity(Validity::Sound)) || said != (asked == BlendOverflow::KeepEdge)
                    {
                        faults
                            .push(format!("feet R{feet} {asked:?}: {sound:?}, said {said}, notes {:?}", landed.notes));
                    }
                }
                Err(refused) => faults.push(format!("feet R{feet} {asked:?}: refused {:?}", refused.reason)),
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
