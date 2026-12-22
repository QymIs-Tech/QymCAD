//! THE STATE A JOINT SHOWS AND HOLDS, read against the released list and box: the line of its freedom in the list of
//! joints in the colour of its state, the keyboard its box leaves free as it is reopened, and where it is driven from;
//! a part let go of its grounding said.

use qymcad_harness::{Driver, Fixture};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_tool::{Aim, Code, code};

use crate::asm_rules::{grounded_words, joint, reopen_joint, the_joint};
use crate::assembly::{FIRST_TOP, SECOND_TOP};
use crate::start;

/// THE BOX OF A JOINT REOPENED LEAVES THE KEYBOARD FREE, as the released box of a joint came up (`Focus::Waits`): the
/// rigid joint of the two blocks reopened by a double click on its row - no field of its box holds the keyboard until
/// the person clicks one.
#[test]
fn the_box_of_a_joint_reopened_leaves_the_keyboard_free() {
    let mut driver = start("asm-joint-box-keyboard");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    reopen_joint(&mut driver);
    let reopened = driver.tool_in_hand().is_some();
    let keyboard = driver.harness().held(|held| held.keyboard.clone());
    driver.quit();
    assert!(reopened, "the double click on the row reopened nothing");
    assert_eq!(keyboard, Some(qymcad_tool::Keyboard::Free), "the box of the joint reopened took the keyboard");
}

/// THE STATE OF A JOINT IN THE LIST IS SAID IN ITS COLOUR, as the released list drew it (`jp-dof`, defined in the colour
/// of a good state, free in that of a shape not yet defined): the first block grounded, a rigid joint of the two
/// blocks by their origins held as they stand leaves the second block no freedom and its line reads "defined" in the
/// colour of a good state; a revolute leaves it one, and its line reads "underdefined" in the colour of a shape not yet
/// defined. A rigid joint of the tops of the two blocks, their second axes worked out from the faces, leaves no freedom
/// either, as the released count of a rigid joint on face centres (0).
#[test]
fn the_state_of_a_joint_in_the_list_is_said_in_its_colour() {
    use qymcad_scheme::Role;
    let cases = [
        JointState {
            kind: code!("rigid"),
            on: vec![code!("as-built"), code!("by-origin")],
            freedom: 0,
            state: key!("jp-defined"),
            role: Role::Ok,
        },
        JointState {
            kind: code!("rigid"),
            on: vec![code!("as-built")],
            freedom: 0,
            state: key!("jp-defined"),
            role: Role::Ok,
        },
        JointState {
            kind: code!("revolute"),
            on: vec![code!("as-built")],
            freedom: 1,
            state: key!("jp-underdefined"),
            role: Role::Underdefined,
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut driver = start(&format!("asm-joint-state-{}-{}", case.kind.as_str(), case.on.len()));
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        let ground = driver.tool("assembly", code!("ground")).expect("the ground");
        driver
            .use_tool(&qymcad_harness::ToolUse::of(ground, vec![Aim::Face(FIRST_TOP)], Vec::new()))
            .expect("grounded");
        joint(&mut driver, case.kind.clone(), [FIRST_TOP, SECOND_TOP], &case.on);
        driver.settle().expect("settled");
        let words = driver.harness().say(
            &Phrase::new(key!("jp-dof"))
                .with("d", Arg::count(case.freedom))
                .with("state", Arg::Phrase(Box::new(Phrase::new(case.state)))),
        );
        let painted = crate::sketch::card::painted_colour(&driver, &words).map(|run| run.colour);
        let wanted = driver.role_colour(case.role).expect("the colours of the scheme");
        if painted != Some(wanted) {
            faults.push(format!(
                "{} {:?}: {words:?} painted {painted:?}, wanted {wanted:?}",
                case.kind.as_str(),
                case.on
            ));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A joint of the table of states: its kind, the switches of its bar set on, the freedom it leaves the second block,
/// and the state and colour its line is said in.
struct JointState {
    kind: Code,
    on: Vec<Code>,
    freedom: usize,
    state: Key,
    role: qymcad_scheme::Role,
}

/// THE DRIVE FROM THE ROOT TURNS OVER IN THE RECORD OF THE JOINT, as the released switch did (`global` turned over in
/// the joint): two blocks built in a sub-assembly and joined there by a revolute, the joint reopened, "Drive from the
/// root" switched on and Enter - the joint is driven from the root; reopened, switched off and Enter - from its home.
#[test]
fn the_drive_from_the_root_turns_over_in_the_record_of_the_joint() {
    use qymcad_doc::JointScope;
    use qymcad_harness::{Parameter, Place, Setup};
    use qymcad_tool::{Lit, SwitchIs, SwitchKey};
    let mut driver = start("asm-joint-from-root");
    let setup = Setup { place: Place::Subassembly, parameter: Parameter::None };
    Fixture::TwoBlocksInAssembly.build_in(&mut driver, setup).expect("two blocks in a sub-assembly");
    joint(&mut driver, code!("revolute"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let mut faults = Vec::new();
    let turns = [Turn { is: Lit::On, wanted: JointScope::Global }, Turn { is: Lit::Off, wanted: JointScope::Local }];
    for Turn { is, wanted } in turns {
        reopen_joint(&mut driver);
        if let Err(error) = driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("global")), is }) {
            faults.push(format!("{is:?}: the switch is not on the bar: {error}"));
            break;
        }
        driver.settle().expect("settled");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        if the_joint(&driver).map(|joint| joint.scope) != Some(wanted) {
            faults.push(format!(
                "{is:?}: the joint is driven {:?}, wanted {wanted:?}",
                the_joint(&driver).map(|joint| joint.scope)
            ));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A turn of the switch of the drive from the root, and where the joint is driven from after it.
struct Turn {
    is: qymcad_tool::Lit,
    wanted: qymcad_doc::JointScope,
}

/// A PART LET GO SAYS IT WITH ITS NAME, as the released grounding said "jt-released" (`joint_pick_ground_click`): the
/// block of the assembly grounded by a click with the grounding in hand, then clicked again with it - the words say the
/// part is released, with its name, and the part is free. The words of the first click are the table's of every step of
/// the Assembly.
#[test]
fn a_part_let_go_says_it_with_its_name() {
    use qymcad_doc::Grounding;
    use qymcad_phrase::Tone;
    let mut driver = start("asm-ground-let-go");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block");
    let part = crate::assembly::parts(&driver)[0];
    let ground = driver.tool("assembly", code!("ground")).expect("the grounding");
    let click = |driver: &mut Driver| {
        driver.take(&ground).expect("the grounding taken");
        driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the block clicked");
        driver.settle().expect("settled");
    };
    click(&mut driver);
    let grounded = crate::assembly::grounding(&driver, part);
    driver.put_down().expect("put down");
    let before = driver.harness().told_count();
    click(&mut driver);
    let words = driver.harness().say(&grounded_words(&driver, key!("jt-released")));
    let told: Vec<String> = driver.harness().words_since_in(before, Tone::Info);
    let free = crate::assembly::grounding(&driver, part);
    driver.quit();
    assert_eq!(grounded, Some(Grounding::Grounded), "the first click did not ground the block");
    assert!(told.contains(&words), "{words:?} not said; said {told:?}");
    assert_ne!(free, Some(Grounding::Grounded), "let go, the part stays grounded");
}

/// A JOINT REOPENED AND APPLIED SAYS ITS EDITING IS OVER, as the released `exit_joint_edit` said at every door of the
/// editing ("Editing the joint is finished"), Apply among them through `joint_edit_keep`: a rigid joint of the two blocks reopened by its row,
/// Enter - the words of the editing finished, once.
#[test]
fn a_joint_reopened_and_applied_says_its_editing_is_over() {
    let mut driver = start("asm-joint-edit-applied");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    reopen_joint(&mut driver);
    driver.press(key!("jt-flip-axis")).expect("the axis flipped");
    driver.settle().expect("settled");
    let before = driver.harness().told_count();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let told: Vec<String> = driver.harness().words_since(before);
    let wanted = driver.say(key!("g-joint-edit-done"));
    let down = driver.tool_in_hand().is_none();
    driver.quit();
    assert!(down, "Enter left the joint in hand");
    assert_eq!(told.iter().filter(|words| **words == wanted).count(), 1, "said {told:?}, wanted {wanted:?} once");
}

/// THE RATIO OF A RELATION TYPED AS A FORMULA COMES BACK TYPED WHEN THE RELATION IS REOPENED, as the released bar kept
/// the text of the number of a relation while it gave the same number: the relation taken on the two hinges, both
/// joints picked, its ratio typed `1+1`, Enter; the relation reopened by its row - the field of the ratio reads `1+1`.
#[test]
fn the_ratio_of_a_relation_typed_as_a_formula_comes_back_typed() {
    let mut driver = start("asm-relation-ratio-formula");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.take(&tool).expect("taken");
    for joint in ["Revolute 1", "Revolute 2"] {
        driver.click_aim(&Aim::Named(joint.to_owned())).expect("a joint picked");
    }
    let ratio = qymcad_tool::FieldKey::of(code!("ratio"));
    driver.type_field(&ratio, "1+1").expect("the ratio typed");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let made = driver.harness().read(|read| read.doc().relations().iter().map(|r| r.id).next()).flatten();
    let row = made.and_then(|id| crate::asm_rules::row_in_panel(&driver, qymcad_doc::AnyId::Relation(id)));
    driver.double_click(row.expect("the relation has its row")).expect("the row reopens the relation");
    driver.settle().expect("settled");
    driver.calm_frames();
    let caption = driver
        .harness()
        .held(|tool| tool.spec.field(&ratio).map(|spec| tool.derived.field_words(spec)))
        .flatten()
        .map(|caption| driver.harness().say(&caption))
        .unwrap_or_default();
    let shown = driver.field_at_geometry(&caption).and_then(|field| field.value);
    driver.quit();
    assert_eq!(shown.as_deref(), Some("1+1"), "the ratio of the relation reopened reads {shown:?}");
}

/// A RING OF A JOINT TURNS AS A RING OF THE GIZMO OF A PART, as the released ring of a freedom took its sign from the
/// one rule of the gizmo of a body (`ring_drag_sign`; the sign had been the other way): the second block clicked, the
/// ring about Z of its gizmo dragged a sixth of its round counter-clockwise as seen; a revolute of the two blocks held
/// as they stand, the second block clicked, the ring of the turn dragged the same way - the second block turns about Z
/// the same way both times, counter-clockwise seen from above as the released rule turned it, read off its X axis
/// where the solve leaves it.
#[test]
fn a_ring_of_a_joint_turns_as_a_ring_of_the_gizmo_of_a_part() {
    use qymcad_tool::FieldKey;
    let mut driver = start("asm-ring-sign-gizmo");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("settled");
    let path = crate::round_drag(&mut driver, "turn-z-handle").expect("GUARD: the ring about Z is laid");
    let body = turned_by(&mut driver, &path);
    driver.quit();
    let mut driver = start("asm-ring-sign-joint");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("revolute"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("settled");
    let turn = (1..=3u8)
        .map(|n| FieldKey::new(&format!("joint-{n}-turn")).expect("a field key"))
        .find(|key| driver.harness().held(|tool| tool.shown_fields().iter().any(|f| f.key == *key)).unwrap_or(false))
        .expect("GUARD: the gizmo shows the turn of the revolute");
    let handle = format!("{}-handle", turn.as_str());
    let path = crate::round_drag(&mut driver, &handle).expect("GUARD: the ring of the turn is laid");
    let joint_turn = turned_by(&mut driver, &path);
    driver.quit();
    let sign = |turn: Option<f64>| turn.filter(|turn| turn.abs() > 1.0).map(f64::signum);
    assert!(
        sign(body) == Some(1.0) && sign(joint_turn) == Some(1.0),
        "turned counter-clockwise as seen: by the gizmo {body:?} deg, by the joint {joint_turn:?} deg"
    );
}

/// How far the second block turns about Z by the drag `path`, degrees, counter-clockwise seen from above positive:
/// the X axis of its placement where the solve leaves it, before and after.
fn turned_by(driver: &mut Driver, path: &qymcad_harness::DragPath) -> Option<f64> {
    let second = *crate::assembly::parts(driver).get(1)?;
    let heading = |driver: &Driver| {
        let placement = crate::asm_rules::solved(driver, second)?;
        let x = placement.point(qymcad_math::Point3 { x: 1.0, y: 0.0, z: 0.0 })
            - placement.point(qymcad_math::Point3::ORIGIN);
        Some(x.y.atan2(x.x).to_degrees())
    };
    let before = heading(driver)?;
    driver.drag(path).ok()?;
    driver.settle().ok()?;
    let after = heading(driver)?;
    // the difference brought into -180..180: a heading near a half turn would flip its sign otherwise
    Some((after - before + 540.0).rem_euclid(360.0) - 180.0)
}

/// AN ARROW OF A FREEDOM MOVES THE PART BY THE HAND'S WAY ALONG IT, as the released arrow of a freedom took the shift
/// from the move of the pointer projected on the arrow on the screen (`joint_giz_drag_to`): a slider of the two blocks
/// held as built, the second block clicked, its arrow of travel pressed and carried 30 points across itself - the
/// block stays; pressed again and carried 30 points along towards its tip - the block moves.
#[test]
fn an_arrow_of_a_freedom_moves_the_part_by_the_hand_s_way_along_it() {
    use qymcad_tool::FieldKey;
    let mut driver = start("asm-arrow-projection");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let sides = [crate::assembly::FIRST_RIGHT, crate::assembly::SECOND_RIGHT];
    joint(&mut driver, code!("slider"), sides, &[code!("as-built")]);
    let second = *crate::assembly::parts(&driver).get(1).expect("GUARD: two parts");
    let origin = |driver: &Driver| {
        crate::asm_rules::solved(driver, second).map(|placement| placement.point(qymcad_math::Point3::ORIGIN))
    };
    let arrow = |driver: &mut Driver| {
        driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
        driver.settle().expect("settled");
        let travel = (1..=3u8)
            .map(|n| format!("joint-{n}-travel"))
            .find(|code| {
                let key = FieldKey::new(code).expect("a field key");
                driver.harness().held(|tool| tool.shown_fields().iter().any(|f| f.key == key)).unwrap_or(false)
            })
            .expect("GUARD: the gizmo shows the travel of the slider");
        let handles = crate::laid_handles(driver).expect("GUARD: the gizmo is in hand");
        crate::arrow_on_screen(&handles, &format!("{travel}-handle")).expect("GUARD: the arrow of the travel is laid")
    };
    let along = crate::along_arrow(arrow(&mut driver), 30.0);
    // the same press carried as far a quarter turn off the arrow
    let way = along.to - along.from;
    let across = qymcad_harness::DragPath { to: along.from + egui::vec2(-way.y, way.x), ..along };
    let before = origin(&driver).expect("GUARD: the second block is solved");
    driver.drag(&across).expect("carried across");
    driver.settle().expect("settled");
    let crossed = origin(&driver).expect("the second block is solved").distance(before);
    let laid = arrow(&mut driver);
    driver.drag(&crate::along_arrow(laid, 30.0)).expect("carried along");
    driver.settle().expect("settled");
    let carried = origin(&driver).expect("the second block is solved").distance(before);
    driver.quit();
    assert!(crossed < 0.01 && carried > 1.0, "the block went {crossed} mm carried across, {carried} mm along");
}

/// A JOINT REOPENED AND LET GO BY ESC LEAVES THE DOCUMENT AS IT WAS OPENED, as the released box of a joint opened for
/// editing took back what it had done and its steps of the history (`joint_edit_cancel`): a revolute of the two
/// blocks reopened, its turn locked at 30, Esc until it is out of hand - the document, the steps of undo and redo and
/// where the solve leaves the second block are as they were before it was reopened.
#[test]
fn a_joint_reopened_and_let_go_by_esc_leaves_the_document_as_it_was_opened() {
    use qymcad_harness::Snapshot;
    use qymcad_tool::{FieldKey, Lit, SwitchIs, SwitchKey};
    let mut driver = start("asm-joint-esc-back");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("revolute"), [FIRST_TOP, SECOND_TOP], &[]);
    let second = *crate::assembly::parts(&driver).get(1).expect("GUARD: two parts");
    let before = Snapshot::of(&driver).expect("the program runs");
    let placed = crate::asm_rules::solved(&driver, second);
    reopen_joint(&mut driver);
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("lock1")), is: Lit::On }).expect("the lock");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("drive1")), "30").expect("the turn typed");
    driver.settle().expect("settled");
    for _ in 0..4 {
        if driver.tool_in_hand().is_none() {
            break;
        }
        driver.escape().expect("Esc");
        driver.settle().expect("settled");
    }
    let down = driver.tool_in_hand().is_none();
    let after = Snapshot::of(&driver).expect("the program runs");
    let replaced = crate::asm_rules::solved(&driver, second);
    driver.quit();
    assert!(down, "GUARD: Esc put the joint down");
    assert!(after.key == before.key, "the document after Esc is not the one reopened");
    assert_eq!(after.undo, before.undo, "the steps of undo after Esc");
    assert_eq!(after.redo, before.redo, "the steps of redo after Esc");
    assert_eq!(replaced, placed, "where the second block stands after Esc");
}

/// A PART LET GO OF ITS DRIVE STAYS WHERE IT STOOD, as the released solve wrote where the parts stood into the
/// document and a part let go stayed there: two blocks, or three in a chain, the first joint reopened, its drives
/// locked and Enter - the blocks stand moved; reopened, the locks let go and Enter - every block stands where it stood,
/// within 0.01 mm, not back where it was made, in the one step of undo of that Enter. A revolute of two blocks turned
/// 30; a cylindrical of two blocks turned 30 and carried 5, both let go at once; a revolute of three blocks whose
/// second joint, a revolute of the fronts held as built, the turn carries the third block along.
#[test]
fn a_part_let_go_of_its_drive_stays_where_it_stood() {
    use crate::assembly::{SECOND_FRONT, THIRD_FRONT};
    let cases = [
        LetGo { name: "revolute", chain: Chain::TwoBlocks, kind: code!("revolute"), drives: &["30"] },
        LetGo { name: "cylindrical", chain: Chain::TwoBlocks, kind: code!("cylindrical"), drives: &["30", "5"] },
        LetGo { name: "chain", chain: Chain::ThirdCarried, kind: code!("revolute"), drives: &["30"] },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut driver = start(&format!("asm-drive-let-go-{}", case.name));
        match case.chain {
            Chain::TwoBlocks => Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks"),
            Chain::ThirdCarried => Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("three blocks"),
        }
        joint(&mut driver, case.kind.clone(), [FIRST_TOP, SECOND_TOP], &[]);
        if case.chain == Chain::ThirdCarried {
            // the second block stands where the first joint put it: its front is clicked where it stands now
            let second = *crate::assembly::parts(&driver).get(1).expect("the second block");
            let front = crate::asm_rules::solved(&driver, second).expect("the second block placed").point(SECOND_FRONT);
            joint(&mut driver, code!("revolute"), [front, THIRD_FRONT], &[code!("as-built")]);
        }
        let parts = crate::assembly::parts(&driver);
        let places = |driver: &Driver| -> Vec<Option<qymcad_math::Point3>> {
            parts
                .iter()
                .map(|part| crate::asm_rules::solved(driver, *part).map(|at| at.point(qymcad_math::Point3::ORIGIN)))
                .collect()
        };
        let made = places(&driver);
        locks(&mut driver, case.drives, Locks::Set);
        let moved = places(&driver);
        let steps = crate::undo_steps(&driver);
        locks(&mut driver, case.drives, Locks::LetGo);
        let let_go = places(&driver);
        let taken = crate::undo_steps(&driver) - steps;
        driver.quit();
        let apart = |a: &[Option<qymcad_math::Point3>], b: &[Option<qymcad_math::Point3>]| {
            a.iter().zip(b).map(|(a, b)| a.zip(*b).map_or(f64::INFINITY, |(a, b)| a.distance(b))).fold(0.0, f64::max)
        };
        if apart(&made, &moved) < 1.0 || apart(&moved, &let_go) > 0.01 || taken != 1 {
            faults.push(format!("{}: made {made:?}, moved {moved:?}, let go {let_go:?}, {taken} steps", case.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A joint whose drives are set and let go: its name, the blocks, its kind, the drives typed for its slots in turn.
struct LetGo {
    name: &'static str,
    chain: Chain,
    kind: Code,
    drives: &'static [&'static str],
}

/// The blocks a joint of the first two moves.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Chain {
    /// Two blocks.
    TwoBlocks,
    /// Three, the third joined to the second by a revolute of their fronts held as built.
    ThirdCarried,
}

/// Whether the locks of the drives are set or let go.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Locks {
    Set,
    LetGo,
}

/// The first joint reopened, the locks of its first slots set at the drives `typed` or let go, and Enter.
fn locks(driver: &mut Driver, typed: &[&str], locks: Locks) {
    use qymcad_tool::{FieldKey, Lit, SwitchIs, SwitchKey};
    reopen_joint(driver);
    for (slot, drive) in (1..).zip(typed) {
        let is = if locks == Locks::Set { Lit::On } else { Lit::Off };
        let lock = SwitchKey::new(&format!("lock{slot}")).expect("a key");
        driver.set_switch(&SwitchIs { key: lock, is }).expect("the lock set");
        driver.settle().expect("settled");
        if locks == Locks::Set {
            let field = FieldKey::new(&format!("drive{slot}")).expect("a key");
            driver.type_field(&field, drive).expect("the drive typed");
        }
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
}

/// A TURN TYPED INTO A FRESH REVOLUTE PINS IT AND TURNS THE PART, as the released box pinned a value typed into its field
/// (`popup.rs`: "typed, the degree is pinned") with its lock lit: the joint taken, made a revolute, the tops of the two
/// blocks clicked, 30 typed into its turn and Enter - the document drives the turn at 30 and the second block stands
/// turned. Reported behaviour: the box of a fresh revolute showed no turn to type and the part did not turn.
#[test]
fn a_turn_typed_into_a_fresh_revolute_pins_it_and_turns_the_part() {
    use qymcad_doc::{JointSlot, ValueInput};
    use qymcad_harness::{ToolUse, Typed};
    use qymcad_tool::{ChoiceKey, ModeIs, ModeKey};
    let mut driver = start("asm-fresh-turn");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let second = crate::assembly::parts(&driver)[1];
    let made = crate::asm_hand::origin(&driver, second).expect("the second block placed");
    let using = ToolUse {
        modes: vec![ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(code!("revolute")) }],
        ..ToolUse::of(
            crate::asm_rules::tool(&driver, code!("joint")),
            vec![Aim::Face(FIRST_TOP), Aim::Face(SECOND_TOP)],
            vec![Typed::number(code!("drive1"), 30.0)],
        )
    };
    driver.use_tool(&using).expect("the revolute made with its turn typed");
    driver.settle().expect("settled");
    let turned = crate::asm_hand::origin(&driver, second).is_some_and(|at| (at.x - made.x).abs() > 1.0);
    let held = crate::asm_hand::drive_held(&driver, JointSlot::First);
    driver.quit();
    let pinned = matches!(held, Some(ValueInput::Literal(value)) if (value - 30.0).abs() < 1e-9);
    assert!(pinned && turned, "the turn typed: the drive held {held:?}, the block turned {turned}");
}

/// A JOINT IS MADE AT ITS SECOND CLICK AND EDITED ON, ITS ESC TAKING IT BACK, as the released second click made the
/// joint and opened it ("Editing: Revolute 1"): the revolute taken, the tops of the two blocks clicked - the document
/// holds the joint, the joint stays in hand and its box offers "Animate the angle"; Esc until it is out of hand - the
/// document holds no joint, and the steps of undo and redo are as before the joint was taken. Reported behaviour: a new
/// joint had no run of its angle until it was applied and reopened.
#[test]
fn a_joint_is_made_at_its_second_click_and_edited_on_its_esc_taking_it_back() {
    use qymcad_harness::Snapshot;
    use qymcad_tool::{ChoiceKey, ModeIs, ModeKey};
    let mut driver = start("asm-joint-made-at-click");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let before = Snapshot::of(&driver).expect("the program runs");
    let tool = crate::asm_rules::tool(&driver, code!("joint"));
    driver.take(&tool).expect("taken");
    let revolute = ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(code!("revolute")) };
    driver.set_mode(&revolute).expect("the revolute");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the first top");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second top");
    driver.settle().expect("settled");
    let made = the_joint(&driver).is_some();
    let in_hand = driver.tool_in_hand().is_some();
    let play = driver.widget(&driver.say(qymcad_phrase::key!("j-anim-angle"))).is_some();
    for _ in 0..4 {
        if driver.tool_in_hand().is_none() {
            break;
        }
        driver.escape().expect("Esc");
        driver.settle().expect("settled");
    }
    let after = Snapshot::of(&driver).expect("the program runs");
    let gone = the_joint(&driver).is_none();
    driver.quit();
    assert!(made && in_hand && play, "at the second click: made {made}, in hand {in_hand}, the run offered {play}");
    assert!(gone, "Esc left the joint made");
    assert_eq!((after.undo, after.redo), (before.undo, before.redo), "the steps of undo and redo after Esc");
}

/// ESC TAKES BACK ONLY THE STEP OF THE JOINT IT MADE: the joint made at the second click, then the second block
/// grounded by its row of the panel with the tool still in hand, then Esc - the grounding stays; Esc takes back no step
/// the take did not make.
#[test]
fn esc_after_a_step_of_the_panel_takes_back_no_other_step() {
    let mut driver = start("asm-joint-esc-panel-step");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let second = crate::assembly::parts(&driver)[1];
    let tool = crate::asm_rules::tool(&driver, code!("joint"));
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the first top");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second top");
    driver.settle().expect("settled");
    let row = crate::assembly::part_row(&driver, second);
    let at = crate::assembly::in_panel(&driver, &row).expect("the second block has its grounding row");
    driver.click(at).expect("its row clicked");
    driver.settle().expect("settled");
    let grounded = |driver: &Driver| {
        driver
            .harness()
            .read(|read| read.doc().component(second).map(|c| c.grounding == qymcad_doc::Grounding::Grounded))
            .flatten()
    };
    let by_row = grounded(&driver);
    for _ in 0..4 {
        if driver.tool_in_hand().is_none() {
            break;
        }
        driver.escape().expect("Esc");
        driver.settle().expect("settled");
    }
    let after = grounded(&driver);
    driver.quit();
    assert_eq!(by_row, Some(true), "the row of the panel grounded the second block");
    assert_eq!(after, Some(true), "Esc took back the grounding the panel made");
}

/// A RING OF THE GIZMO TURNS ABOUT ITS OWN AXIS AFTER ANOTHER TURN: the second block clicked, its ring about Y dragged,
/// then its ring about X - the second turn is a turn about the X axis of the assembly, the axis that ring stands
/// about: the turn it added, the placement after it over the placement before it, leaves the X axis where it was, and
/// it turned at all. Reported behaviour: after a turn by the gizmo, the ring about X dragged turned the part about Z.
#[test]
fn a_ring_of_the_gizmo_turns_about_its_own_axis_after_another_turn() {
    use qymcad_math::Unit3;
    let mut driver = start("asm-ring-after-turn");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("settled");
    let second = *crate::assembly::parts(&driver).get(1).expect("the second block");
    let about_y = crate::round_drag(&mut driver, "turn-y-handle").expect("GUARD: the ring about Y is laid");
    driver.drag(&about_y).expect("the ring about Y dragged");
    driver.settle().expect("settled");
    let before = crate::asm_rules::solved(&driver, second).expect("GUARD: the block placed").rotation;
    let about_x = crate::round_drag(&mut driver, "turn-x-handle").expect("GUARD: the ring about X is laid");
    driver.drag(&about_x).expect("the ring about X dragged");
    driver.settle().expect("settled");
    let after = crate::asm_rules::solved(&driver, second).expect("the block placed").rotation;
    driver.quit();
    let added = after.after(before.inverse());
    let x_kept = (added.apply_unit(Unit3::X).get() - Unit3::X.get()).length();
    let turned = (added.apply_unit(Unit3::Y).get() - Unit3::Y.get()).length();
    // the fields hold the turns rounded to the decimals they show: a hundredth of a degree leaves X off by 1.2e-4 at
    // most here, against 0.54 for a turn about the axis of the part turned
    assert!(
        !before.is_identity() && turned > 0.01 && x_kept < 1e-3,
        "turned about Y first {}, then the turn added moves X by {x_kept} and Y by {turned}",
        !before.is_identity()
    );
}
