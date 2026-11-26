//! SEWN HALF DISCS ROUNDED AT EVERY SHIFT LAND SOUND OR ARE REFUSED: the walls of two halves of a disc of R500 - the
//! lower one 300 deep, the upper one swept 200 up and 100 across, shifted by a hair along X - copied as sheets,
//! stitched into one and their joint rounded R75. At every shift of -0.0015 .. 0.0005 by 5e-5 the rounding lands sound
//! or is refused in words - never landed with faces the check refuses; with no shift (k = 30) it lands. The area of the
//! rounding (803799 mm^2) is not read here: no question of the port answers an area.
//!
//! The copies, the stitch and the blend run through their doors.

use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Arc2, Curve, Segment2, Sweep};
use qymcad_kernel_port::{
    Answer, BodyKey, Combine, EdgeChoice, FaceSet, Intent, PlacedWire, PrismAsk, Profiles, Question, StitchAsk,
    SurfaceKind, SweepAsk, SweepPath, Validity, Work,
};
use qymcad_math::{Angle, Frame3, FrameAxes, Length, Point2, Point3, Vec3};

use crate::contract::cross_shapes::fillet;
use crate::contract::fixture::{Ask, Kernel, Lands};

/// The lower half, the upper half, the sheets copied of their walls, the stitched sheet and the rounding.
const LOWER: u64 = 1;
const UPPER: u64 = 2;
const LOWER_WALL: u64 = 3;
const UPPER_WALL: u64 = 4;
const SEWN: u64 = 5;
const ROUNDED: u64 = 6;

/// The half disc of R500 on the table, its arc above the X axis.
fn half_disc() -> Profiles {
    let arc = Curve::Round(Arc2 {
        centre: Point2 { x: 0.0, y: 0.0 },
        radius: 500.0,
        start: Angle::ZERO,
        sweep: Sweep::Part(Angle::degrees(180.0)),
    });
    let chord = Curve::Line(Segment2 { from: Point2 { x: -500.0, y: 0.0 }, to: Point2 { x: 500.0, y: 0.0 } });
    Profiles { plane: Frame3::WORLD, regions: vec![encode_curves(&[arc, chord])] }
}

/// What the rounding of the joint of the halves shifted by `shift` came to: landed sound, landed broken, refused, or
/// not even sewn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Came {
    Sound,
    Broken,
    Refused,
    NotSewn,
}

/// The two halves with the upper shifted by `shift`, sewn and rounded R75.
fn rounded_at(shift: f64) -> Came {
    let mut k = Kernel::new();
    let lower = Work::Prism(PrismAsk {
        profiles: half_disc(),
        reach: qymcad_kernel_port::PrismReach::Span(qymcad_kernel_port::ToolSpan {
            start: Length::mm(-300.0),
            length: Length::mm(300.0),
            ends: qymcad_kernel_port::ToolEnds::Kept,
        }),
        combine: Combine::NewBody,
    });
    if k.apply(Ask::new_body(LOWER, lower)).is_err() {
        return Came::NotSewn;
    }
    let run = Vec3 { x: shift, y: 100.0, z: 200.0 };
    let Some(along) = run.unit() else { return Came::NotSewn };
    let Some(frame) = Frame3::from_axes(Point3::ORIGIN, FrameAxes { normal: along.any_perpendicular(), x_hint: along })
    else {
        return Came::NotSewn;
    };
    let line = Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: run.length(), y: 0.0 } });
    let path = SweepPath::Sketch { path: PlacedWire { plane: frame, wire: encode_curves(&[line]) } };
    let upper = Work::Sweep(SweepAsk { profiles: half_disc(), path, combine: Combine::NewBody });
    if k.apply(Ask::new_body(UPPER, upper)).is_err() {
        return Came::NotSewn;
    }
    // the round wall of each half: its one face that is no plane
    let wall = |k: &Kernel, body: u64| k.faces(body).into_iter().find(|f| f.kind != SurfaceKind::Plane).map(|f| f.name);
    let Some(low) = wall(&k, LOWER) else { return Came::NotSewn };
    let Some(up) = wall(&k, UPPER) else { return Came::NotSewn };
    let copied = |k: &mut Kernel, body: u64, face, into: u64| {
        k.apply(Ask::on(
            Lands { body: into, from: body },
            Work::CopyFaces(FaceSet { faces: vec![face] }),
            Intent::ChangesFaces,
        ))
        .is_ok()
    };
    if !copied(&mut k, LOWER, low, LOWER_WALL) || !copied(&mut k, UPPER, up, UPPER_WALL) {
        return Came::NotSewn;
    }
    let sheets = vec![BodyKey::from_bits(LOWER_WALL), BodyKey::from_bits(UPPER_WALL)];
    let stitch = Work::Stitch(StitchAsk { sheets, gap: Length::mm(0.01) });
    if k.apply(Ask::on(Lands { body: SEWN, from: LOWER_WALL }, stitch, Intent::ChangesFaces)).is_err() {
        return Came::NotSewn;
    }
    // the joint: the edge where the two walls meet, along the arc on the table
    let joint = k.edge(SEWN, Point3 { x: 0.0, y: 500.0, z: 0.0 });
    let asked = fillet(EdgeChoice::Named { edges: vec![joint] }, 75.0);
    if k.apply(Ask::on(Lands { body: ROUNDED, from: SEWN }, asked, Intent::ChangesFaces)).is_err() {
        return Came::Refused;
    }
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(ROUNDED) });
    if matches!(sound, Answer::Validity(Validity::Sound)) { Came::Sound } else { Came::Broken }
}

#[test]
fn sewn_half_discs_rounded_at_every_shift_land_sound_or_are_refused() {
    let mut faults = Vec::new();
    for k in 0..=40 {
        let shift = -0.0015 + f64::from(k) * 0.000_05;
        let came = rounded_at(shift);
        // landed sound, or refused in words at a shift; with no shift it lands
        let fault = match came {
            Came::Sound => false,
            Came::Refused => k == 30,
            Came::Broken | Came::NotSewn => true,
        };
        if fault {
            faults.push(format!("shift {shift}: {came:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
