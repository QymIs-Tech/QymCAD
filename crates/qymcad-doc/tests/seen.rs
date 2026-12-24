//! Where a pick was seen, as the document keeps it ([`seen_at`]): the place a reference holds for a name is found by
//! the name, whichever record holds the pick, for places generated over the whole range of coordinates; a name no
//! reference holds a place for is found nowhere; and a place is never invented for a pick that holds none.

#[expect(dead_code, reason = "the fixture is shared with the edit and key checks; this file writes one pick into it")]
mod fixture;

use fixture::{Plain, start, step};
use qymcad_doc::{
    AxisDef, Edit, History, NameId, OffsetBase, Picked, PlaceHint, PlaneDef, PlaneOffset, PlaneTilt, PointDef, TopoRef,
    Value, seen_at,
};
use qymcad_math::{Point3, Vec3};

/// The places generated: enough to meet every sign of every coordinate and both kinds of place many times.
const ROUNDS: u64 = 96;

/// Where the names handed out start: past every name the fixture holds.
const FIRST_NAME: u64 = 9_000_000;

/// A seeded generator of numbers over a wide range: zero, tiny, huge, of either sign.
struct Seeded {
    state: u64,
}

impl Seeded {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.state >> 11
    }

    /// A coordinate: zero, a thousandth, a metre or a kilometre, either sign, scaled by a fraction.
    fn coordinate(&mut self) -> f64 {
        let scales = [0.0, 1e-3, 1.0, 1e3, 1e6];
        let scale = scales[usize::try_from(self.next() % 5).expect("a small index")];
        let fraction = f64::from(u32::try_from(self.next() % 1000).expect("a small number")) / 1000.0;
        let sign = if self.next().is_multiple_of(2) { 1.0 } else { -1.0 };
        sign * scale * fraction
    }

    /// A place: a point, with a direction or none (a vertex has none).
    fn place(&mut self) -> PlaceHint {
        let at = Point3 { x: self.coordinate(), y: self.coordinate(), z: self.coordinate() };
        let way = if self.next().is_multiple_of(2) {
            None
        } else {
            Vec3 { x: self.coordinate(), y: self.coordinate(), z: 1.0 + self.coordinate().abs() }.unit()
        };
        PlaceHint { at, way }
    }
}

/// One way a record holds a pick, written into the fixture's records.
struct Holder {
    /// What it is.
    what: &'static str,
    /// The write of the pick.
    write: fn(&mut Edit<'_>, TopoRef),
}

/// Every way of the fixture's datums a record holds a picked element: a datum point at a vertex, a datum axis along
/// an edge and along a face, a datum plane offset from a face.
fn holders() -> Vec<Holder> {
    vec![
        Holder {
            what: "a datum point at a vertex",
            write: |edit, vertex| {
                let id = edit.view().points().ids().next().expect("a point");
                edit.points().get_mut(id).expect("the point").def =
                    PointDef::AtVertex { vertex, body: qymcad_doc::DatumBody::OfPart };
            },
        },
        Holder {
            what: "a datum axis along an edge",
            write: |edit, edge| {
                let id = edit.view().axes().ids().next().expect("an axis");
                edit.axes().get_mut(id).expect("the axis").def =
                    AxisDef::FromEdge { edge, body: qymcad_doc::DatumBody::OfPart };
            },
        },
        Holder {
            what: "a datum axis along a face",
            write: |edit, face| {
                let id = edit.view().axes().ids().next().expect("an axis");
                edit.axes().get_mut(id).expect("the axis").def =
                    AxisDef::FromFace { face, body: qymcad_doc::DatumBody::OfPart };
            },
        },
        Holder {
            what: "a datum plane offset from a face",
            write: |edit, face| {
                let id = edit.view().planes().ids().next().expect("a plane");
                let tilt = PlaneTilt { about_x: Value::literal(0.0), about_y: Value::literal(0.0) };
                let offset = PlaneOffset {
                    from: OffsetBase::Face(face),
                    offset: Value::literal(0.0),
                    shift: qymcad_doc::PlaneShift::default(),
                    tilt,
                    body: qymcad_doc::DatumBody::OfPart,
                };
                edit.planes().get_mut(id).expect("the plane").def = PlaneDef::Offset(Box::new(offset));
            },
        },
    ]
}

/// The fixture with `reference` written by `holder`.
fn holding(holder: &Holder, reference: &TopoRef) -> History {
    let mut history = start();
    let written = history.run::<()>(step(holder.what), &Plain, &mut |edit| {
        (holder.write)(edit, reference.clone());
        Ok(())
    });
    written.expect("the pick is written");
    history
}

#[test]
fn the_place_a_pick_was_seen_at_is_found_by_its_name_through_every_holder_for_generated_places() {
    let mut seeded = Seeded { state: 0x005E_ED0F_5EE1 };
    let mut faults = Vec::new();
    for round in 0..ROUNDS {
        for holder in holders() {
            let name = NameId::from_bits(FIRST_NAME + round);
            let place = seeded.place();
            let history = holding(&holder, &TopoRef::one(Picked { name, seen: Some(place) }));
            let view = history.head().view();
            if seen_at(view, name) != Some(place) {
                faults.push(format!("{}: {place:?} was not found by its name", holder.what));
            }
            if seen_at(view, NameId::from_bits(FIRST_NAME + ROUNDS + round)).is_some() {
                faults.push(format!("{}: a name nothing holds was found", holder.what));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_pick_held_by_its_name_alone_gives_no_place_through_any_holder() {
    for holder in holders() {
        let name = NameId::from_bits(FIRST_NAME);
        let history = holding(&holder, &TopoRef::one(Picked { name, seen: None }));
        assert_eq!(seen_at(history.head().view(), name), None, "{}", holder.what);
    }
}
