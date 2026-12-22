//! The sets of a blend: edges given one number of their own are one set of the node, as a pro-CAD's blend keeps sets of
//! edges sharing one size; edges given numbers apart stay sets apart; reopened, each set's number stands at its values,
//! the field itself holding the first set's. Each set is made as a person makes it: "+" in the box, then the picks that
//! go into it. The edges of the set picked into are lit as picked, those of the other sets in a muted colour.

use qymcad_harness::Driver;
use qymcad_harness::Fixture;
use qymcad_math::Point3;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ItemField, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, code};

use crate::start;

/// The middle of the top front edge of the block 40 x 30 x 10.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// The middle of its top back edge.
const TOP_BACK: Point3 = Point3 { x: 20.0, y: 30.0, z: 10.0 };
/// A point of the top back edge three quarters along it.
const TOP_BACK_OFF_MIDDLE: Point3 = Point3 { x: 30.0, y: 30.0, z: 10.0 };
/// The middle of its top face.
const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// Two picks made two sets of a blend: the first, the second, and the switch that asks numbers of their own.
struct TwoSets {
    first: Aim,
    second: Aim,
    own: qymcad_tool::Code,
}

/// The first pick, its own numbers asked by the switch `own`, "+" pressed for a new set, the second pick into it: two
/// sets of the slot, as a person makes them in the box.
fn two_sets(driver: &mut Driver, sets: &TwoSets) {
    let TwoSets { first, second, own } = sets;
    driver.click_aim(first).expect("the first pick");
    driver.settle().expect("settled");
    driver.set_switch(&SwitchIs { key: SwitchKey::of(own.clone()), is: Lit::On }).expect("numbers of their own asked");
    driver.new_set().expect("a new set");
    driver.click_aim(second).expect("the second pick");
    driver.settle().expect("settled");
}

/// A set of a blend as recorded: how many edges it names one by one (none for the edges of a face) and its first
/// number.
#[derive(Debug, PartialEq)]
struct SetRead {
    picks: usize,
    number: Option<f64>,
    by: SetBy,
}

/// How a set of a node names its edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SetBy {
    /// By the edges picked.
    Picks,
    /// By the description the menu of a pick gave (the seam of two faces).
    Description,
}

/// How `edges` names its edges.
fn set_by(edges: &qymcad_doc::TopoRef) -> SetBy {
    if matches!(edges.query, qymcad_doc::TopoQuery::Between { .. }) { SetBy::Description } else { SetBy::Picks }
}

/// The number a value holds, where it is no formula.
fn literal(value: &qymcad_doc::Value) -> Option<f64> {
    match value.input() {
        qymcad_doc::ValueInput::Literal(number) => Some(*number),
        qymcad_doc::ValueInput::Formula(_) => None,
    }
}

/// How many edges a set names one by one.
fn picks_of(edges: &qymcad_doc::TopoRef) -> usize {
    if edges.query.is_pick_list() { edges.query.picked().len() } else { 0 }
}

/// The sets of the last fillet or chamfer of the part, each with its first number.
fn sets_now(driver: &Driver, code: qymcad_doc::FeatureCode) -> Vec<SetRead> {
    let Ok(qymcad_doc::AnyId::Node(node)) = driver.last_node(Some(code)) else { return Vec::new() };
    driver
        .harness()
        .read(|read| match read.doc().node(node).map(|node| &node.kind) {
            Some(qymcad_doc::FeatureKind::Fillet(fillet)) => fillet
                .edge_radii
                .iter()
                .map(|set| SetRead { picks: picks_of(&set.edge), number: literal(&set.radius), by: set_by(&set.edge) })
                .collect(),
            Some(qymcad_doc::FeatureKind::Chamfer(chamfer)) => chamfer
                .edge_sizes
                .iter()
                .map(|set| {
                    let first = match &set.size {
                        qymcad_doc::ChamferSize::Symmetric { distance }
                        | qymcad_doc::ChamferSize::TwoDistances { first: distance, .. }
                        | qymcad_doc::ChamferSize::DistanceAngle { distance, .. } => distance,
                    };
                    SetRead { picks: picks_of(&set.edge), number: literal(first), by: set_by(&set.edge) }
                })
                .collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default()
}

/// The top front and top back edges of the block rounded, "Radius per edge" ticked, the front given 3 and the back
/// `back`; how many sets of edges the fillet records, and how many edges each names.
fn sets_of(back: &str) -> Vec<usize> {
    let mut driver = start(&format!("fillet-sets-{back}"));
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    two_sets(
        &mut driver,
        &TwoSets { first: Aim::Edge(TOP_FRONT), second: Aim::Edge(TOP_BACK), own: code!("radius-per-edge") },
    );
    let own = FieldKey::of(code!("edge-radius"));
    driver.type_item(&ItemField { field: own.clone(), item: 0 }, "3").expect("the front's radius");
    driver.type_item(&ItemField { field: own, item: 1 }, back).expect("the back's radius");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let sets = sets_now(&driver, qymcad_doc::FeatureCode::Fillet).into_iter().map(|set| set.picks).collect();
    driver.quit();
    sets
}

/// EDGES GIVEN ONE RADIUS OF THEIR OWN ARE ONE SET OF THE FILLET: the top front and top back edges both given 3 are one
/// set of two edges; the back given 4 instead, two sets of one edge each.
#[test]
fn edges_given_one_radius_of_their_own_are_one_set_of_the_fillet() {
    assert_eq!(sets_of("3"), vec![2], "both edges at 3");
    assert_eq!(sets_of("4"), vec![1, 1], "the front at 3, the back at 4");
}

/// THE SETS OF A FILLET REOPENED STAND AT THEIR EDGES AND THE FIELD CHANGES THE FIRST SET: the top front edge at 3 and
/// the top back at `back`, reopened, each edge reads its set's radius; 5 typed at the field of the radius and Enter -
/// every edge of the first set takes 5, the back keeps its own where it was a set apart.
#[test]
fn the_sets_of_a_fillet_reopened_stand_at_their_edges_and_the_field_changes_the_first_set() {
    for back in ["3", "4"] {
        let mut driver = start(&format!("fillet-sets-reopened-{back}"));
        Fixture::Block.build(&mut driver).expect("the block");
        let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
        driver.take(&fillet).expect("taken");
        two_sets(
            &mut driver,
            &TwoSets { first: Aim::Edge(TOP_FRONT), second: Aim::Edge(TOP_BACK), own: code!("radius-per-edge") },
        );
        let own = FieldKey::of(code!("edge-radius"));
        driver.type_item(&ItemField { field: own.clone(), item: 0 }, "3").expect("the front's radius");
        driver.type_item(&ItemField { field: own.clone(), item: 1 }, back).expect("the back's radius");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let node = driver.last_node(Some(qymcad_doc::FeatureCode::Fillet)).expect("the fillet made");
        driver.open_row(node).expect("reopened");
        driver.settle().expect("settled");
        let front = crate::item_number(&driver, &own, 0);
        let back_reopened = crate::item_number(&driver, &own, 1);
        driver.type_field(&own, "5").expect("5 typed at the field");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let sets = sets_now(&driver, qymcad_doc::FeatureCode::Fillet);
        driver.quit();
        let back_number = back.parse::<f64>().ok();
        assert_eq!(front, Some(3.0), "the front reopened with the back at {back}");
        assert_eq!(back_reopened, back_number, "the back reopened at {back}");
        let want = if back == "3" {
            vec![SetRead { picks: 2, number: Some(5.0), by: SetBy::Picks }]
        } else {
            vec![
                SetRead { picks: 1, number: Some(5.0), by: SetBy::Picks },
                SetRead { picks: 1, number: back_number, by: SetBy::Picks },
            ]
        };
        assert_eq!(sets, want, "5 typed at the field with the back at {back}");
    }
}

/// A FACE OF A CHAMFER OF TWO LEGS KEEPS ITS SIZE OVER A REOPEN: the top front edge at legs 1 and 1 and the top face at
/// 2 and 2 in a set of its own made by "Add a set", "Size per edge" ticked, two sets - the edge, and the three other
/// edges of the face, laid as the edges of the moment; reopened, the second set reads 2; Enter at once records the same
/// two sets.
#[test]
fn a_face_of_a_chamfer_of_two_legs_keeps_its_size_over_a_reopen() {
    let mut driver = start("chamfer-face-reopened");
    Fixture::Block.build(&mut driver).expect("the block");
    let chamfer = driver.tool("part", code!("chamfer")).expect("the chamfer");
    driver.take(&chamfer).expect("taken");
    driver
        .set_mode(&ModeIs { group: ModeKey::of(code!("size")), choice: ChoiceKey::of(code!("two-distances")) })
        .expect("two legs");
    two_sets(
        &mut driver,
        &TwoSets { first: Aim::Edge(TOP_FRONT), second: Aim::Face(TOP), own: code!("size-per-edge") },
    );
    let leg = FieldKey::of(code!("edge-leg"));
    let leg2 = FieldKey::of(code!("edge-leg2"));
    for field in [&leg, &leg2] {
        driver.type_item(&ItemField { field: field.clone(), item: 0 }, "1").expect("the edge's legs");
        driver.type_item(&ItemField { field: field.clone(), item: 1 }, "2").expect("the face's legs");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let made = sets_now(&driver, qymcad_doc::FeatureCode::Chamfer);
    let node = driver.last_node(Some(qymcad_doc::FeatureCode::Chamfer)).expect("the chamfer made");
    driver.open_row(node).expect("reopened");
    driver.settle().expect("settled");
    let face = crate::item_number(&driver, &leg, 1);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let again = sets_now(&driver, qymcad_doc::FeatureCode::Chamfer);
    driver.quit();
    let want = vec![
        SetRead { picks: 1, number: Some(1.0), by: SetBy::Picks },
        SetRead { picks: 3, number: Some(2.0), by: SetBy::Picks },
    ];
    assert_eq!(made, want, "the sets made");
    assert_eq!(face, Some(2.0), "the leg of an edge of the face reopened");
    assert_eq!(again, want, "the sets after the reopen and Enter");
}

/// A field of a chamfer given per set and what its two sets are typed.
struct Typed2<'f> {
    field: &'f FieldKey,
    first: &'static str,
    second: &'static str,
}

/// TWO SETS OF A CHAMFER ALIKE IN ONE NUMBER STAY TWO SETS OVER A REOPEN: the chamfer by a leg and an angle, the top
/// front edge in the first set at leg 1 and 30 deg, "Add a set", the top back edge at leg 1 and 60 deg - one number
/// alike, the other apart; reopened, the second set reads 60 deg and leg 1, not the first set's angle.
#[test]
fn two_sets_of_a_chamfer_alike_in_one_number_stay_two_sets_over_a_reopen() {
    let mut driver = start("chamfer-sets-one-alike");
    Fixture::Block.build(&mut driver).expect("the block");
    let chamfer = driver.tool("part", code!("chamfer")).expect("the chamfer");
    driver.take(&chamfer).expect("taken");
    driver
        .set_mode(&ModeIs { group: ModeKey::of(code!("size")), choice: ChoiceKey::of(code!("distance-angle")) })
        .expect("leg and angle");
    two_sets(
        &mut driver,
        // the back picked off its middle: the tip of the arrow of the first leg of the front stands 12 points from it
        &TwoSets { first: Aim::Edge(TOP_FRONT), second: Aim::Edge(TOP_BACK_OFF_MIDDLE), own: code!("size-per-edge") },
    );
    let leg = FieldKey::of(code!("edge-leg"));
    let angle = FieldKey::of(code!("edge-angle"));
    for typed in [Typed2 { field: &leg, first: "1", second: "1" }, Typed2 { field: &angle, first: "30", second: "60" }]
    {
        driver.type_item(&ItemField { field: typed.field.clone(), item: 0 }, typed.first).expect("the first set");
        driver.type_item(&ItemField { field: typed.field.clone(), item: 1 }, typed.second).expect("the second set");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let node = driver.last_node(Some(qymcad_doc::FeatureCode::Chamfer)).expect("the chamfer made");
    driver.open_row(node).expect("reopened");
    driver.settle().expect("settled");
    let second_angle = crate::item_number(&driver, &angle, 1);
    let second_leg = crate::item_number(&driver, &leg, 1);
    driver.quit();
    assert_eq!(second_angle, Some(60.0), "the second set's angle reopened");
    assert_eq!(second_leg, Some(1.0), "the second set's leg reopened");
}

/// A SEAM FROM THE MENU IN A SECOND SET KEEPS THE FIRST SET AND ITS RADIUS: the top front edge picked, "Radius per
/// edge" ticked, a new set, and the seam of the top and the back taken from the menu over the top into it; the front
/// given 3 and the back 2 - Enter records two sets, the front at 3 and the back at 2. Reported behaviour: the menu let
/// the first set and its radius go.
#[test]
fn a_seam_from_the_menu_in_a_second_set_keeps_the_first_sets_radius() {
    let mut driver = start("fillet-sets-menu");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the front");
    driver.settle().expect("settled");
    let own = SwitchIs { key: SwitchKey::of(code!("radius-per-edge")), is: Lit::On };
    driver.set_switch(&own).expect("Radius per edge ticked");
    driver.new_set().expect("a new set");
    seam_from_the_menu(&mut driver, BACK_SEEN);
    let held = driver.held_count("edges");
    let radius = FieldKey::of(code!("edge-radius"));
    driver.type_item(&ItemField { field: radius.clone(), item: 0 }, "3").expect("the front's radius");
    driver.type_item(&ItemField { field: radius, item: 1 }, "2").expect("the back's radius");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let mut numbers: Vec<Option<f64>> =
        sets_now(&driver, qymcad_doc::FeatureCode::Fillet).into_iter().map(|set| set.number).collect();
    driver.quit();
    numbers.sort_by(|a, b| a.unwrap_or(0.0).total_cmp(&b.unwrap_or(0.0)));
    assert!(held == 2 && numbers == vec![Some(2.0), Some(3.0)], "held {held}, the sets recorded at {numbers:?}");
}

/// The middle of the back face of the block.
const BACK: Point3 = Point3 { x: 20.0, y: 30.0, z: 5.0 };

/// The middle of the right face of the block.
const RIGHT: Point3 = Point3 { x: 40.0, y: 15.0, z: 5.0 };

/// A face of the block and the side the view shows it from: the back is turned to, the right seen from home.
#[derive(Clone, Copy)]
struct SeenFace {
    at: Point3,
    from: qymcad_view::StandardView,
}

/// The back face of the block, seen from the corner behind it on the right.
const BACK_SEEN: SeenFace =
    SeenFace { at: BACK, from: qymcad_view::StandardView::Corner(qymcad_view::Octant::BackRightTop) };

/// The right face of the block, seen from home.
const RIGHT_SEEN: SeenFace = SeenFace { at: RIGHT, from: qymcad_view::StandardView::Home };

/// The seam of the top and the face `other` taken from the menu of the view over the top into the set picked into, the
/// view turned to the other face first where home does not show it, as a person turns it.
fn seam_from_the_menu(driver: &mut Driver, other: SeenFace) {
    let top = driver.aim(&Aim::Face(TOP)).expect("the top on the screen");
    driver.click_with(top, qymcad_harness::Button::Secondary).expect("the menu of the view");
    driver.settle().expect("settled");
    let words = driver.say(qymcad_tool::Expansion::Between.words());
    driver.press_words(&words).expect("the edges between two faces");
    driver
        .looking_from(other.from, |driver| driver.click_aim(&Aim::Face(other.at)))
        .expect("the other face clicked, the view turned to it");
    driver.settle().expect("settled");
}

/// A SECOND SET FILLED FROM THE MENU AGAIN KEEPS ITS OWN RADIUS: the top front edge picked, "Radius per edge" ticked,
/// its radius 3; a new set given the seam of the top and the back from the menu, its radius 2; the menu again over the
/// top into the same set, the seam of the top and the right this time. The set holds the right seam in place of the
/// back one and keeps its radius 2, the first set its 3: a radius is given by set, its edges change under it.
#[test]
fn a_second_set_filled_from_the_menu_again_keeps_its_own_radius() {
    let mut driver = start("fillet-sets-menu-again");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the front");
    driver.settle().expect("settled");
    let own = SwitchIs { key: SwitchKey::of(code!("radius-per-edge")), is: Lit::On };
    driver.set_switch(&own).expect("Radius per edge ticked");
    let radius = FieldKey::of(code!("edge-radius"));
    driver.type_item(&ItemField { field: radius.clone(), item: 0 }, "3").expect("the front's radius");
    driver.new_set().expect("a new set");
    seam_from_the_menu(&mut driver, BACK_SEEN);
    driver.type_item(&ItemField { field: radius.clone(), item: 1 }, "2").expect("the back's radius");
    seam_from_the_menu(&mut driver, RIGHT_SEEN);
    let held = driver.held_count("edges");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let mut numbers: Vec<Option<f64>> =
        sets_now(&driver, qymcad_doc::FeatureCode::Fillet).into_iter().map(|set| set.number).collect();
    driver.quit();
    numbers.sort_by(|a, b| a.unwrap_or(0.0).total_cmp(&b.unwrap_or(0.0)));
    assert!(held == 2 && numbers == vec![Some(2.0), Some(3.0)], "held {held}, the sets recorded at {numbers:?}");
}

/// A SET FILLED FROM THE MENU IS RECORDED BY ITS DESCRIPTION AND REOPENS WITH ITS EDGES: the top front edge picked,
/// "Radius per edge" ticked, its radius 3; a new set given the seam of the top and the right side from the menu (the
/// back stands hidden in the home view), its radius 2; Enter records the front by its pick and the seam by the
/// description of the two faces at 2, so the set follows the part; the node reopened holds both edges again, the seam
/// in its own set at 2, and applied again records it so.
#[test]
fn a_set_filled_from_the_menu_is_recorded_by_its_description_and_reopens_with_its_edges() {
    let mut driver = start("fillet-set-described");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the front");
    driver.settle().expect("settled");
    let own = SwitchIs { key: SwitchKey::of(code!("radius-per-edge")), is: Lit::On };
    driver.set_switch(&own).expect("Radius per edge ticked");
    let radius = FieldKey::of(code!("edge-radius"));
    driver.type_item(&ItemField { field: radius.clone(), item: 0 }, "3").expect("the front's radius");
    driver.new_set().expect("a new set");
    seam_from_the_menu(&mut driver, RIGHT_SEEN);
    driver.type_item(&ItemField { field: radius, item: 1 }, "2").expect("the seam's radius");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let recorded: Vec<SetBy> = sets_now(&driver, qymcad_doc::FeatureCode::Fillet)
        .into_iter()
        .filter(|set| set.number == Some(2.0))
        .map(|set| set.by)
        .collect();
    driver.put_down().expect("put down");
    let node = driver.last_node(Some(qymcad_doc::FeatureCode::Fillet)).expect("the rounding");
    driver.open_row(node).expect("reopened");
    driver.settle().expect("settled");
    let held = driver.held_count("edges");
    // applied again as it reopened: the seam is still its own set at 2, by its description
    driver.enter().expect("Enter again");
    driver.settle().expect("settled");
    let again: Vec<SetBy> = sets_now(&driver, qymcad_doc::FeatureCode::Fillet)
        .into_iter()
        .filter(|set| set.number == Some(2.0))
        .map(|set| set.by)
        .collect();
    driver.quit();
    assert!(
        recorded == vec![SetBy::Description] && held == 2 && again == vec![SetBy::Description],
        "the set at 2 recorded {recorded:?}, the node reopened holds {held} edges, applied again {again:?}"
    );
}

/// How many pixels of a colour along the middle of an edge make it lit in that colour: the middle half of a top edge of
/// the block is some hundred points long on the screen.
const LIT_AT_LEAST: usize = 30;

/// The pixels of `role`'s colour along the middle half of the top edge at `y` of the block, as the last frame drew it.
fn lit_along(driver: &mut Driver, y: f64, role: qymcad_scheme::Role) -> usize {
    let colour = driver.role_colour(role).expect("the colours of the scheme");
    let from = driver.on_screen(Point3 { x: 10.0, y, z: 10.0 }).expect("the edge on the screen");
    let to = driver.on_screen(Point3 { x: 30.0, y, z: 10.0 }).expect("the edge on the screen");
    crate::part_refused::pixels_along(driver, crate::part_refused::ScreenLine { from, to }, colour)
}

/// THE EDGES OF THE SET PICKED INTO ARE LIT AS PICKED AND THE EDGES OF THE OTHER SETS APART: the top front edge in the
/// first set of a fillet and the top back edge in the second, picked into now - the back lit in the colour of the
/// selection, the front in the muted colour of another set, as a pro-CAD lights the row at hand.
#[test]
fn the_edges_of_the_set_picked_into_are_lit_as_picked_and_the_edges_of_the_other_sets_apart() {
    let mut driver = start("fillet-sets-lit");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    two_sets(
        &mut driver,
        &TwoSets { first: Aim::Edge(TOP_FRONT), second: Aim::Edge(TOP_BACK), own: code!("radius-per-edge") },
    );
    let off = driver.on_screen(Point3 { x: 20.0, y: -40.0, z: 30.0 }).expect("a place off the body");
    driver.rest_over(off);
    driver.frames_seen(4, |_| {});
    let back_picked = lit_along(&mut driver, 30.0, qymcad_scheme::Role::Selected);
    let front_other = lit_along(&mut driver, 0.0, qymcad_scheme::Role::OtherSet);
    let front_picked = lit_along(&mut driver, 0.0, qymcad_scheme::Role::Selected);
    driver.quit();
    assert!(
        back_picked >= LIT_AT_LEAST && front_other >= LIT_AT_LEAST && front_picked < LIT_AT_LEAST,
        "the back as picked {back_picked}, the front as another set {front_other}, the front as picked {front_picked}"
    );
}

/// The words of the row of the set at `place` (from 0) of the field of the tool in hand given per set of the slot
/// `slot`, holding `count` values, as the box writes it ("Radius of the edge: set 2 (1)").
fn set_row_words(driver: &Driver, slot: &qymcad_tool::SlotKey, place: u32, count: usize) -> String {
    let caption = driver
        .harness()
        .held(|tool| {
            tool.shown_fields()
                .into_iter()
                .find(|field| match &field.value {
                    qymcad_tool::FieldValue::PerItem(per) => {
                        per.slot == *slot && per.grouping == qymcad_tool::Grouping::BySet
                    }
                    qymcad_tool::FieldValue::Op(_)
                    | qymcad_tool::FieldValue::Own(_)
                    | qymcad_tool::FieldValue::Words => false,
                })
                .map(|field| tool.derived.field_words(field))
        })
        .flatten()
        .expect("a field given per set");
    let name = driver.harness().say(&caption);
    driver.harness().say(
        &qymcad_phrase::Phrase::new(qymcad_phrase::key!("name-set-numbered"))
            .with("name", qymcad_phrase::Arg::Text(name))
            .with("n", qymcad_phrase::Arg::place(place))
            .with("count", qymcad_phrase::Arg::count(count)),
    )
}

/// THE ROW OF AN EDGE UNDER THE POINTER LIGHTS ITS EDGE IN THE VIEW: the top front edge in the first set of a fillet
/// and the top back edge in the second; the pointer resting on the row of the first set lights the front edge as what
/// is under the pointer and not the back, resting on the row of the second lights the back and not the front, as a
/// pro-CAD lights the edge of the row the pointer stands on.
#[test]
fn the_row_of_an_edge_under_the_pointer_lights_its_edge_in_the_view() {
    let mut driver = start("fillet-row-pointed");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    two_sets(
        &mut driver,
        &TwoSets { first: Aim::Edge(TOP_FRONT), second: Aim::Edge(TOP_BACK), own: code!("radius-per-edge") },
    );
    let first = lit_by_row(&mut driver, 0);
    let second = lit_by_row(&mut driver, 1);
    driver.quit();
    assert!(
        first.front >= LIT_AT_LEAST
            && first.back < LIT_AT_LEAST
            && second.back >= LIT_AT_LEAST
            && second.front < LIT_AT_LEAST,
        "the row of the first set lit the front {} and the back {}; of the second the front {} and the back {}",
        first.front,
        first.back,
        second.front,
        second.back
    );
}

/// The pointer rested on the row of the set at `place` of the edges of the fillet in hand, one edge in it: the top
/// front and the top back edges as lit then.
fn lit_by_row(driver: &mut Driver, place: u32) -> RowLit {
    let words = set_row_words(driver, &qymcad_tool::SlotKey::of(code!("edges")), place, 1);
    let row = driver.place_of(&words).expect("the row of the set");
    driver.rest_over(row);
    driver.frames_seen(4, |_| {});
    RowLit {
        front: lit_along(driver, 0.0, qymcad_scheme::Role::Highlight),
        back: lit_along(driver, 30.0, qymcad_scheme::Role::Highlight),
    }
}

/// The pixels of the colour of what is under the pointer along the top front and the top back edges.
struct RowLit {
    front: usize,
    back: usize,
}
