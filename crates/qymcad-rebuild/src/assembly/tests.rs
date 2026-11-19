//! The side a tangent mate keeps, read off how the parts stand: inside or outside for two round surfaces, the side of
//! the plane for a sphere and for a cylinder, the first axis turned for two cylinders whose axes run against each other, and the plane
//! the solver's first frame whichever surface was picked first.

use qymcad_kernel_port::SurfaceKind;
use qymcad_math::{Angle, Length, Placement, Rotation3, Vec3};
use qymcad_solver::assembly::{Contact, Side};

use super::contacts::ContactOf;
use super::{Order, SurfacesNow, contact_of};
use crate::{SurfacePlace, TangentPlaces};

fn surface(kind: SurfaceKind, radius: f64) -> SurfacePlace {
    SurfacePlace { local: Placement::IDENTITY, kind, radius: Length::mm(radius) }
}

/// A shift along X and Z, mm.
#[derive(Clone, Copy)]
struct Shift {
    x: f64,
    z: f64,
}

fn at(shift: Shift) -> Placement {
    Placement::shift(Vec3 { x: shift.x, y: 0.0, z: shift.z })
}

/// Upside down: the main axis turned half about X.
fn upside_down(x: f64) -> Placement {
    Placement {
        rotation: Rotation3::about(Vec3 { x: 1.0, y: 0.0, z: 0.0 }.unit().expect("an axis"), Angle::degrees(180.0)),
        shift: Vec3 { x, y: 0.0, z: 0.0 },
    }
}

/// A pair of surfaces as they stand and what the mate must hold.
struct Row {
    what: &'static str,
    first: SurfacePlace,
    second: SurfacePlace,
    now: SurfacesNow,
    contact: Contact,
    distance: f64,
    order: Order,
    side: Side,
}

/// The rows of spheres: on a plate, under it, in a socket, apart.
fn sphere_rows() -> Vec<Row> {
    let (plane, ball, small_ball) =
        (surface(SurfaceKind::Plane, 0.0), surface(SurfaceKind::Sphere, 5.0), surface(SurfaceKind::Sphere, 4.0));
    let big_ball = surface(SurfaceKind::Sphere, 10.0);
    vec![
        Row {
            what: "a ball above a plate",
            first: plane,
            second: ball,
            now: SurfacesNow { first: at(Shift { x: 0.0, z: 0.0 }), second: at(Shift { x: 0.0, z: 2.0 }) },
            contact: Contact::SphereOnPlane,
            distance: 5.0,
            order: Order::AsGiven,
            side: Side::AsIs,
        },
        Row {
            what: "a ball under a plate",
            first: plane,
            second: ball,
            now: SurfacesNow { first: at(Shift { x: 0.0, z: 0.0 }), second: at(Shift { x: 0.0, z: -3.0 }) },
            contact: Contact::SphereOnPlane,
            distance: -5.0,
            order: Order::AsGiven,
            side: Side::AsIs,
        },
        Row {
            what: "a ball under a plate, the ball picked first",
            first: ball,
            second: plane,
            now: SurfacesNow { first: at(Shift { x: 0.0, z: -30.0 }), second: at(Shift { x: 0.0, z: 0.0 }) },
            contact: Contact::SphereOnPlane,
            distance: -5.0,
            order: Order::Swapped,
            side: Side::AsIs,
        },
        Row {
            what: "a ball inside a socket",
            first: big_ball,
            second: small_ball,
            now: SurfacesNow { first: at(Shift { x: 0.0, z: 0.0 }), second: at(Shift { x: 5.0, z: 0.0 }) },
            contact: Contact::SphereOnSphere,
            distance: 6.0,
            order: Order::AsGiven,
            side: Side::AsIs,
        },
        Row {
            what: "two balls apart",
            first: big_ball,
            second: small_ball,
            now: SurfacesNow { first: at(Shift { x: 0.0, z: 0.0 }), second: at(Shift { x: 12.0, z: 0.0 }) },
            contact: Contact::SphereOnSphere,
            distance: 14.0,
            order: Order::AsGiven,
            side: Side::AsIs,
        },
    ]
}

/// The rows of cylinders: in a bore, against it, beside a post, under and on a plate.
fn cylinder_rows() -> Vec<Row> {
    let plane = surface(SurfaceKind::Plane, 0.0);
    let (bore, shaft) = (surface(SurfaceKind::Cylinder, 10.0), surface(SurfaceKind::Cylinder, 4.0));
    vec![
        Row {
            what: "a shaft in a bore",
            first: bore,
            second: shaft,
            now: SurfacesNow { first: at(Shift { x: 0.0, z: 0.0 }), second: at(Shift { x: 3.0, z: 40.0 }) },
            contact: Contact::CylinderOnCylinder,
            distance: 6.0,
            order: Order::AsGiven,
            side: Side::AsIs,
        },
        Row {
            what: "a shaft in a bore whose axis runs the other way",
            first: bore,
            second: shaft,
            now: SurfacesNow { first: at(Shift { x: 0.0, z: 0.0 }), second: upside_down(3.0) },
            contact: Contact::CylinderOnCylinder,
            distance: 6.0,
            order: Order::AsGiven,
            side: Side::MainReversed,
        },
        Row {
            what: "a shaft beside a post",
            first: bore,
            second: shaft,
            now: SurfacesNow { first: at(Shift { x: 0.0, z: 0.0 }), second: at(Shift { x: 13.0, z: 0.0 }) },
            contact: Contact::CylinderOnCylinder,
            distance: 14.0,
            order: Order::AsGiven,
            side: Side::AsIs,
        },
        Row {
            what: "a shaft under a plate, the shaft picked first",
            first: shaft,
            second: plane,
            now: SurfacesNow { first: at(Shift { x: 0.0, z: -9.0 }), second: at(Shift { x: 0.0, z: 0.0 }) },
            contact: Contact::CylinderOnPlane,
            distance: -4.0,
            order: Order::Swapped,
            side: Side::AsIs,
        },
        Row {
            what: "a shaft under a plate, the plate picked first",
            first: plane,
            second: shaft,
            now: SurfacesNow { first: at(Shift { x: 0.0, z: 0.0 }), second: at(Shift { x: 0.0, z: -9.0 }) },
            contact: Contact::CylinderOnPlane,
            distance: -4.0,
            order: Order::AsGiven,
            side: Side::AsIs,
        },
        Row {
            what: "a shaft on a plate, the shaft picked first",
            first: shaft,
            second: plane,
            now: SurfacesNow { first: at(Shift { x: 0.0, z: 9.0 }), second: at(Shift { x: 0.0, z: 0.0 }) },
            contact: Contact::CylinderOnPlane,
            distance: 4.0,
            order: Order::Swapped,
            side: Side::AsIs,
        },
    ]
}

#[test]
fn a_tangent_mate_keeps_the_side_the_parts_stand_on() {
    let mut failures = Vec::new();
    for row in sphere_rows().into_iter().chain(cylinder_rows()) {
        let places = TangentPlaces { first: row.first, second: row.second };
        match contact_of(&places, row.now) {
            Some(ContactOf { contact, distance, order, side })
                if contact == row.contact
                    && (distance.mm - row.distance).abs() < 1e-9
                    && order == row.order
                    && side == row.side => {}
            Some(got) => failures.push(format!(
                "{}: {:?} at {} mm, first {}, {:?}",
                row.what,
                got.contact,
                got.distance.mm,
                if got.order == Order::AsGiven { "as picked" } else { "swapped" },
                got.side
            )),
            None => failures.push(format!("{}: no contact", row.what)),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
