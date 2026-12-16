//! HOW FAR A SHEET REACHES, checked against the points of it: a disc on a plane turned any way,
//! of any thickness - the box of the plate is the box of the densely laid points of both its sides.

use proptest::prelude::*;
use qymcad_cam::CurveRun;
use qymcad_curve2::{Arc2, Curve, Sweep};
use qymcad_math::{Angle, Box3, Frame3, Length, Placement, Point2, Point3, Rotation3, Vec2, Vec3};

use super::{Reached, boxed};

proptest! {
    #[test]
    fn a_plate_turned_any_way_reaches_as_far_as_its_points(
        turn in prop::array::uniform3(-1.8..1.8_f64),
        shift in prop::array::uniform3(-200.0..200.0_f64),
        thickness in 0.5..40.0_f64,
        radius in 1.0..60.0_f64,
    ) {
        let vector = |[x, y, z]: [f64; 3]| Vec3 { x, y, z };
        let by = Placement { rotation: Rotation3::of_vector(vector(turn)), shift: vector(shift) };
        let runs = [CurveRun { curves: vec![Curve::Round(Arc2 { centre: Point2::ORIGIN, radius, start: Angle::ZERO, sweep: Sweep::Whole })] }];
        let plate = Reached { frame: Frame3::WORLD.moved(by), runs: &runs, thickness: Length::mm(thickness) };
        let reached = boxed(|axis| Ok(plate.along(axis).expect("a disc reaches along every axis"))).expect("the box");
        let on_rim = |step: u32| Vec2::at_heading(Angle::degrees(f64::from(step) / 20.0)) * radius;
        let points = (0..7200).map(on_rim).flat_map(|on| {
            [0.0, -thickness].map(|deep| by.point(Point3 { x: on.x, y: on.y, z: deep }))
        });
        let Box3::Spanned(wanted) = Box3::of_points(points) else { panic!("no point laid") };
        let apart = (reached.min - wanted.min).length().max((reached.max - wanted.max).length());
        prop_assert!(apart < 1e-3, "{reached:?} against {wanted:?}");
    }
}
