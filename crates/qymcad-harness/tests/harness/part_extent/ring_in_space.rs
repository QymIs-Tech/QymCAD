//! A RING ON A FACE IS TAKEN WHERE THE POINTER STANDS IN IT, in the view: on the top of the block a circle of radius
//! 7.5 with a hole of radius 3 about the same centre; the extrusion taken, a click in the hole takes the hole, a click
//! anywhere in the ring - near the hole's edge too, within the reach of its rim - takes the ring. The one rule of the
//! rims a click may take ([`qymcad_pick`]), here through the pick in space; the sheet's is `qymcad-pick`'s
//! `ring_pick`. Reported behaviour: a ring of a sketch clicked near its hole took the hole.

use qymcad_doc::{AnyId, ContourRec, Id, ItemRef};
use qymcad_math::{Point2, Point3};
use qymcad_tool::{Aim, SlotKey, SlotValue, code};

use super::{sketch, start};

/// The centre of the ring on the sheet of the top, which lies over the world's XY.
const CENTRE: Point2 = Point2 { x: 20.0, y: 15.0 };

/// Which contour a click takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Takes {
    /// The hole: a contour inside another.
    Hole,
    /// The ring: the outer contour.
    Ring,
}

/// A click and the contour it takes.
struct Row {
    what: &'static str,
    /// How far from the centre, mm, along X.
    off: f64,
    takes: Takes,
}

/// The contours the profile of the tool in hand holds.
fn held_contours(driver: &qymcad_harness::Driver) -> Vec<Id<ContourRec>> {
    let profiles = SlotKey::of(code!("profiles"));
    driver
        .harness()
        .held(|tool| {
            tool.state
                .values(&profiles)
                .iter()
                .filter_map(|value| {
                    let SlotValue::Item(picked) = value else { return None };
                    let ItemRef::Record(AnyId::Contour(contour)) = picked.item else { return None };
                    Some(contour)
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_ring_on_a_face_is_taken_wherever_the_pointer_stands_in_it_and_its_hole_only_inside_the_hole() {
    let rows = [
        Row { what: "in the hole", off: 1.0, takes: Takes::Hole },
        Row { what: "in the ring near the hole's edge", off: 3.5, takes: Takes::Ring },
        Row { what: "in the middle of the ring", off: 5.2, takes: Takes::Ring },
        Row { what: "in the ring near its edge", off: 7.2, takes: Takes::Ring },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("ring-in-space-{}", row.off));
        qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
        sketch(&mut driver, Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }), |driver| {
            crate::circle_drawn(driver, CENTRE, 7.5);
            crate::circle_drawn(driver, CENTRE, 3.0);
        });
        driver.clear_selection().expect("nothing selected");
        let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
        driver.take(&extrude).expect("taken");
        driver.settle().expect("settled");
        let at = Point3 { x: CENTRE.x + row.off, y: CENTRE.y, z: 10.0 };
        driver.click_aim(&Aim::Space(at)).expect("clicked");
        driver.settle().expect("settled");
        let held = held_contours(&driver);
        let took = driver.harness().read(|read| {
            held.iter()
                .map(|contour| {
                    let sketch = read.doc().sketch_of(AnyId::Contour(*contour));
                    let parent = sketch.and_then(|s| read.doc().sketch(s)).and_then(|s| s.contours.get(*contour));
                    if parent.is_some_and(|c| c.parent.is_some()) { Takes::Hole } else { Takes::Ring }
                })
                .collect::<Vec<Takes>>()
        });
        if took.as_deref() != Some(&[row.takes][..]) {
            faults.push(format!("{}: took {took:?}, wanted {:?}", row.what, row.takes));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
