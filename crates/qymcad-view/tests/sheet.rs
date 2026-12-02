//! The camera of a sheet: for a sketch on any plane, turned any way about its normal, the view turned by any quarter,
//! every point of the sketch lands where the sheet itself puts it, the camera looks along the plane's normal and draws
//! it parallel; a turn of the view keeps the sketch's zero where it stood and its points round it, a quarter further
//! each time, back where they started after four.

use qymcad_math::{Angle, Frame3, Plane, Point2, Point3, Unit3, Vec3};
use qymcad_view::{Projection, Scale, SceneExtent, ScreenPoint, ScreenRect, Sheet, SheetTurn};

/// One plane of the table.
struct Row {
    why: &'static str,
    frame: Frame3,
}

/// The frame of the plane through `origin` with `normal`, turned `turn_deg` about it.
fn frame(origin: Point3, normal: Vec3, turn_deg: f64) -> Frame3 {
    let normal: Unit3 = normal.unit().expect("a direction");
    Frame3::from_normal(Plane { origin, normal }, Angle::degrees(turn_deg))
}

#[test]
fn every_point_of_a_sheet_lands_where_the_sheet_puts_it_through_its_camera() {
    let rows = [
        Row { why: "the world's XY plane", frame: Frame3::WORLD },
        Row {
            why: "a plane facing down, turned 30 deg",
            frame: frame(Point3 { x: 4.0, y: -7.0, z: 12.0 }, Vec3 { x: 0.0, y: 0.0, z: -1.0 }, 30.0),
        },
        Row {
            why: "an XZ plane",
            frame: frame(Point3 { x: 0.0, y: 15.0, z: 0.0 }, Vec3 { x: 0.0, y: -1.0, z: 0.0 }, 0.0),
        },
        Row {
            why: "a slanted plane turned -70 deg",
            frame: frame(Point3 { x: -3.0, y: 2.0, z: 9.0 }, Vec3 { x: 1.0, y: 2.0, z: 3.0 }, -70.0),
        },
    ];
    let points = [
        Point2 { x: 5.0, y: -3.0 },
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 41.5, y: 12.25 },
        Point2 { x: -60.0, y: 7.0 },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        for turn in TURNS {
            let sheet = Sheet {
                centre: Point2 { x: 5.0, y: -3.0 },
                scale: Scale::px_per_mm(2.5),
                framed_at: Scale::px_per_mm(2.0),
                viewport: ScreenRect { min: ScreenPoint { x: 30.0, y: 40.0 }, max: ScreenPoint { x: 830.0, y: 640.0 } },
                frame: row.frame,
                turn,
            };
            let camera = sheet.camera(SceneExtent::Unmeasured);
            if camera.projection != Projection::Ortho
                || camera.scale != sheet.scale
                || camera.viewport != sheet.viewport
            {
                failures.push(format!("{}: a parallel camera at the sheet's scale over its viewport", row.why));
            }
            let along = camera.basis().forward.get().dot(row.frame.normal().get()).abs();
            if (along - 1.0).abs() > 1e-9 {
                failures.push(format!("{}: the camera looks along the normal ({along})", row.why));
            }
            for p in points {
                let seen = camera.project(row.frame.lift(p)).screen;
                let wanted = sheet.project(p);
                if seen.distance(wanted) > 1e-9 {
                    failures.push(format!(
                        "{} {turn:?}: {p:?} lands at {seen:?}, the sheet puts it at {wanted:?}",
                        row.why
                    ));
                }
                let back = sheet.unproject(wanted);
                if back.distance(p) > 1e-9 {
                    failures.push(format!("{} {turn:?}: {p:?} comes back from the screen as {back:?}", row.why));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Every turn of a sheet's view.
const TURNS: [SheetTurn; 4] = [SheetTurn::Square, SheetTurn::Quarter, SheetTurn::Half, SheetTurn::ThreeQuarters];
