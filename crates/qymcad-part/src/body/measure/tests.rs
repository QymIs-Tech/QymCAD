//! WHAT THE MEASURE SAYS: one edge clicked already says its own length; two faces that meet say the angle between them
//! and no distance - an honest angle, not a made-up distance; a pair that gives no number names itself and says which
//! things do.

use qymcad_math::measure::{CurveLength, Item, ItemPair, Segment3};
use qymcad_math::{Length, Plane, Point3, Unit3, Vec3};
use qymcad_notice::Notice;
use qymcad_phrase::Arg;

use super::{SizeWord, measure, pair_words, words};

/// The keys of `says`, in order.
fn keys(says: &[Notice]) -> Vec<String> {
    says.iter().map(|n| n.phrase.key.text().to_owned()).collect()
}

/// A placeholder of a notice: the key of the notice and the name of the placeholder.
struct Slot {
    key: &'static str,
    name: &'static str,
}

/// The value of `slot` among `says`.
fn value_of<'a>(says: &'a [Notice], slot: &Slot) -> Option<&'a Arg> {
    let notice = says.iter().find(|n| n.phrase.key.text() == slot.key)?;
    notice.phrase.args.iter().find(|a| a.name == slot.name).map(|a| &a.value)
}

#[test]
fn one_edge_clicked_already_says_its_own_length() {
    let edge = Segment3::new(Point3::ORIGIN, Vec3 { x: 42.0, y: 0.0, z: 0.0 }).expect("an edge of 42");
    let says = words(measure::one(&Item::Line(edge)), SizeWord::Edge);
    assert_eq!(keys(&says), ["m3-edge"], "one edge says only its length: {says:?}");
    assert_eq!(
        value_of(&says, &Slot { key: "m3-edge", name: "v" }),
        Some(&Arg::length(42.0)),
        "the length said is not 42"
    );
}

#[test]
fn two_faces_meeting_say_the_angle_between_them_and_no_distance() {
    let flat = Plane { origin: Point3::ORIGIN, normal: Unit3::Z };
    let slanted =
        Plane { origin: Point3::ORIGIN, normal: Vec3 { x: 0.0, y: 1.0, z: 1.0 }.unit().expect("a direction") };
    let says = pair_words(ItemPair { first: Item::Plane(flat), second: Item::Plane(slanted) });
    let said = keys(&says);
    assert!(said.contains(&"m3-pair".to_owned()), "the pair is not named: {said:?}");
    assert!(!said.contains(&"m3-distance".to_owned()), "faces that meet were given a distance: {said:?}");
    let angle = value_of(&says, &Slot { key: "m3-angle", name: "v" });
    assert!(matches!(angle, Some(Arg::Angle(deg)) if (deg - 45.0).abs() < 1e-9), "the angle said is {angle:?}, not 45");
}

#[test]
fn a_pair_that_gives_no_number_names_itself_and_says_which_things_do() {
    let curve = CurveLength::new(Length::mm(30.0)).expect("a curved edge of 30");
    let says = pair_words(ItemPair { first: Item::Curve(curve), second: Item::Point(Point3::ORIGIN) });
    assert_eq!(keys(&says), ["m3-not-parallel", "m3-no-value"], "a curved edge and a vertex: {says:?}");
    assert!(
        matches!(value_of(&says, &Slot { key: "m3-not-parallel", name: "what" }), Some(Arg::Phrase(named)) if named.key.text() == "m3-pair"),
        "the pair with no number does not name itself"
    );
}
