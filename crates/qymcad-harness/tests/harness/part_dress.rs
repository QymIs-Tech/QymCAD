//! THE PART'S TOOLS OF A BODY driven through the window and read against the released program: a pick clicked again
//! let go, the fields a choice of the bar brings, what Enter waits for.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::{Tone, key};
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, Gate, ModeIs, ModeKey, code};

use crate::start;

/// The top of the block 40 x 30 x 10 from the origin, its front, its top front edge.
pub(crate) const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };
pub(crate) const FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 5.0 };
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// A point of the top 5 right of and 5 behind its middle.
const OFF_MIDDLE: Point3 = Point3 { x: 25.0, y: 20.0, z: 10.0 };

/// A tool of the Part, the clicks before the one clicked twice, and the slot the second click empties.
struct Again {
    fixture: Fixture,
    tool: Code,
    before: Vec<Aim>,
    twice: Aim,
    slot: &'static str,
}

/// The tools of [`a_pick_clicked_again_is_let_go`], each with its fixture and the click made twice.
fn again_rows() -> Vec<Again> {
    vec![
        Again {
            fixture: Fixture::Block,
            tool: code!("split-body"),
            before: Vec::new(),
            twice: Aim::Face(TOP),
            slot: "plane",
        },
        Again {
            fixture: Fixture::Block,
            tool: code!("section"),
            before: Vec::new(),
            twice: Aim::Face(TOP),
            slot: "plane",
        },
        Again {
            fixture: Fixture::Block,
            tool: code!("array-linear"),
            before: Vec::new(),
            twice: Aim::Face(TOP),
            slot: "body",
        },
        Again {
            fixture: Fixture::Block,
            tool: code!("array-circular"),
            before: Vec::new(),
            twice: Aim::Face(TOP),
            slot: "body",
        },
        Again {
            fixture: Fixture::Block,
            tool: code!("mirror"),
            before: vec![Aim::Face(FRONT)],
            twice: Aim::Face(FRONT),
            slot: "plane",
        },
        Again {
            fixture: Fixture::Block,
            tool: code!("datum-axis"),
            before: Vec::new(),
            twice: Aim::Edge(TOP_FRONT),
            slot: "reference",
        },
        Again {
            fixture: Fixture::Block,
            tool: code!("datum-plane"),
            before: Vec::new(),
            twice: Aim::Face(TOP),
            slot: "base",
        },
        Again {
            fixture: Fixture::Block,
            tool: code!("push-face"),
            before: Vec::new(),
            twice: Aim::Face(TOP),
            slot: "face",
        },
        Again {
            fixture: Fixture::Block,
            tool: code!("thicken"),
            before: Vec::new(),
            twice: Aim::Face(TOP),
            slot: "face",
        },
        Again {
            fixture: Fixture::Block,
            tool: code!("shell"),
            before: Vec::new(),
            twice: Aim::Face(TOP),
            slot: "open",
        },
        Again {
            fixture: Fixture::Block,
            tool: code!("hole"),
            before: Vec::new(),
            twice: Aim::Face(OFF_MIDDLE),
            slot: "face",
        },
        Again {
            fixture: Fixture::BlockAndTwoSheets,
            tool: code!("stitch"),
            before: Vec::new(),
            twice: Aim::Face(TOP),
            slot: "sheets",
        },
    ]
}

/// A PICK CLICKED AGAIN IS LET GO, as the released Part let go every pick a second click landed on (`toggle_face`, the
/// plane of a split and of a section, the body of a pattern, the plane of a mirror, the reference of an axis, the
/// reference face of a chamfer, the sheets of a stitch): the slot is empty after the second click on the same face,
/// edge, sheet or body. Reported behaviour: the plane of a split clicked again went to the body, the body of a pattern
/// stood taken. The twelve tools run in two halves: one tool takes 7 to 15 s with a block built, and the twelve in one
/// check took 96 s at a load of 18 and 137 to 144 s at a load of 31 to 36, near the cap of 150 s of a part of the gate.
#[test]
fn a_pick_clicked_again_is_let_go() {
    let rows: Vec<Again> = again_rows().into_iter().take(AGAIN_HALF).collect();
    let_go_again(rows);
}

/// [`a_pick_clicked_again_is_let_go`] for the second half of the tools.
#[test]
fn a_pick_clicked_again_is_let_go_by_the_second_half_of_the_tools() {
    let rows: Vec<Again> = again_rows().into_iter().skip(AGAIN_HALF).collect();
    let_go_again(rows);
}

/// How many tools of [`again_rows`] the first half holds.
const AGAIN_HALF: usize = 6;

/// Each tool of `rows` taken on its fixture, the aim clicked twice: the slot holds one pick after the first click and
/// none after the second.
fn let_go_again(rows: Vec<Again>) {
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("again-{}", row.tool));
        row.fixture.build(&mut driver).expect("the fixture");
        let tool = driver.tool("part", row.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        for aim in &row.before {
            driver.click_aim(aim).expect("a click before");
        }
        driver.click_aim(&row.twice).expect("the first click");
        let first = driver.held_count(row.slot);
        driver.settle().expect("settled");
        driver.calm_frames();
        driver.click_aim(&row.twice).expect("the second click");
        driver.settle().expect("settled");
        let second = driver.held_count(row.slot);
        if first != 1 || second != 0 {
            faults.push(format!(
                "{}: {} holds {first} after the first click, {second} after the second",
                row.tool, row.slot
            ));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The text a field of the tool in hand holds.
fn field_text(driver: &Driver, field: &str) -> Option<String> {
    let key = FieldKey::new(field).expect("a field key");
    driver
        .harness()
        .held(|tool| {
            tool.shown_fields().iter().any(|f| f.key == key).then(|| tool.state.entry(&key).map(|e| e.text.clone()))
        })
        .flatten()
        .flatten()
}

/// A mode chosen on the bar of the tool in hand.
pub(crate) fn choose(driver: &mut Driver, mode: &ModeIs) {
    driver.set_mode(mode).expect("the mode chosen");
    driver.settle().expect("settled");
}

/// THE CHOICES OF A BAR BRING THEIR FIELDS ON THE RELEASED NUMBERS AND ENTER WAITS FOR WHAT IS MISSING: the chamfer's
/// second size opens at 1.5 for two distances and at 45 deg for a distance and an angle (`chose`: the second size reset
/// with the mode); the counterbore of a hole brings a recess of twice the hole across, 4 deep (`sync_hole_params`); a
/// draft with its faces and no neutral face is refused at Enter "Pick the neutral face ..." (`msg-pick-neutral`); a
/// fillet with no edge stays in hand at Enter, saying what it asks for (`cmd_ready`); a custom thread on the cylinder
/// of 20 opens its profile at 60 deg and 1.5 deep, the depth the thread would cut (`sync_custom_params`, the stand
/// `thread_custom_depth`: 0.6 of the pitch 2.5), and its side clicked again lets the cylinder go (`thread_let_go`). THE
/// SIDE AND THE NOTE OF A CHAMFER ARE OFFERED OFF THE SYMMETRIC CHAMFER ONLY, as the released bar had them
/// (`chamfer_opts`: "Side" with its words under the pointer, the reference face, and "(asymmetry applies to the
/// selected edges)" said): symmetric, the bar holds no "Side" and says no note; two distances, it holds "Side" and the
/// note is said. The slot of the reference face holding none reads nothing in any mode: its condition is the spec's.
#[test]
fn the_side_and_the_note_of_a_chamfer_are_offered_off_the_symmetric_chamfer_only() {
    let mut faults = Vec::new();
    let mut driver = start("dress-chamfer-asymmetric");
    Fixture::Block.build(&mut driver).expect("the block");
    let chamfer = driver.tool("part", code!("chamfer")).expect("the chamfer");
    driver.take(&chamfer).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
    driver.settle().expect("settled");
    let side = driver.say(key!("cmd-side-btn"));
    let note = driver.say(key!("cmd-asym-note"));
    if driver.widget(&side).is_some() || driver.widget(&note).is_some() {
        faults.push(format!("symmetric, the bar offers {side:?} or says {note:?}"));
    }
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("size")), choice: ChoiceKey::of(code!("two-distances")) });
    if driver.widget(&side).is_none() || driver.widget(&note).is_none() {
        faults.push(format!("two distances, the bar does not offer {side:?} or say {note:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_choices_of_a_bar_bring_their_fields_and_enter_waits_for_what_is_missing() {
    let mut faults = Vec::new();
    let mut driver = start("dress-chamfer-modes");
    Fixture::Block.build(&mut driver).expect("the block");
    let chamfer = driver.tool("part", code!("chamfer")).expect("the chamfer");
    driver.take(&chamfer).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("size")), choice: ChoiceKey::of(code!("two-distances")) });
    let leg2 = field_text(&driver, "leg2");
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("size")), choice: ChoiceKey::of(code!("distance-angle")) });
    let angle = field_text(&driver, "angle");
    if leg2.as_deref() != Some("1.5") || angle.as_deref() != Some("45") {
        faults.push(format!("5.2.46: the second leg {leg2:?}, the angle {angle:?}"));
    }
    driver.quit();

    let mut driver = start("dress-counterbore");
    Fixture::Block.build(&mut driver).expect("the block");
    let hole = driver.tool("part", code!("hole")).expect("the hole");
    driver.take(&hole).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the top");
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("shape")), choice: ChoiceKey::of(code!("counterbore")) });
    let across = field_text(&driver, "recess-diameter");
    let deep = field_text(&driver, "recess-depth");
    if across.as_deref() != Some("12") || deep.as_deref() != Some("4") {
        faults.push(format!("5.2.54: the recess {across:?} across, {deep:?} deep"));
    }
    driver.quit();

    let mut driver = start("dress-thread-custom");
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    let thread = driver.tool("part", code!("thread")).expect("the thread");
    driver.take(&thread).expect("taken");
    driver.click_aim(&Aim::Face(Point3 { x: 27.071, y: 7.929, z: 7.5 })).expect("the side of the cylinder");
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("standard")), choice: ChoiceKey::of(code!("custom")) });
    let angle = field_text(&driver, "profile-angle");
    let depth = field_text(&driver, "profile-depth");
    if angle.as_deref() != Some("60") || depth.as_deref() != Some("1.5") {
        faults.push(format!("5.2.63: the custom profile of M20 opens at {angle:?} deg, {depth:?} deep"));
    }
    driver.calm_frames();
    driver.click_aim(&Aim::Face(Point3 { x: 27.071, y: 7.929, z: 7.5 })).expect("the side clicked again");
    driver.settle().expect("settled");
    if driver.held_count("cylinder") != 0 {
        let told: Vec<String> = driver.harness().told().into_iter().map(|t| t.words).collect();
        faults.push(format!(
            "5.2.64: the side clicked again after Custom held {}; told {told:?}",
            driver.held_count("cylinder")
        ));
    }
    driver.quit();

    let mut driver = start("dress-draft-neutral");
    Fixture::Block.build(&mut driver).expect("the block");
    let draft = driver.tool("part", code!("draft")).expect("the draft");
    driver.take(&draft).expect("taken");
    driver.click_aim(&Aim::Face(FRONT)).expect("the front");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let told = driver.harness().told().into_iter().filter(|t| t.tone == Tone::Refusal).map(|t| t.words).next_back();
    if told.as_deref() != Some(driver.say(key!("msg-pick-neutral")).as_str()) || driver.tool_in_hand().is_none() {
        faults.push(format!("5.2.59: Enter with no neutral face said {told:?}"));
    }
    driver.quit();

    let mut driver = start("dress-fillet-enter");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let waits = driver.harness().held(|tool| matches!(tool.gate(), Gate::Waiting(_))).unwrap_or(false);
    if !waits || driver.last_node(Some(qymcad_doc::FeatureCode::Fillet)).is_ok() {
        faults.push(format!("5.2.41: Enter with no edge: waits {waits}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The texts of the fields the tool in hand shows, in their order, each as `key=text`.
fn shown(driver: &Driver) -> Vec<String> {
    driver
        .harness()
        .held(|tool| {
            tool.shown_fields()
                .iter()
                .map(|f| format!("{}={}", f.key.as_str(), tool.state.entry(&f.key).map_or("", |e| e.text.as_str())))
                .collect()
        })
        .unwrap_or_default()
}

/// A tool of the Part, its clicks on the block, and the fields it then shows as the released program opened them.
struct Opens {
    tool: Code,
    picks: Vec<Aim>,
    fields: Vec<&'static str>,
}

/// THE TOOLS OF A BODY OPEN ON THE RELEASED FIELDS: a hole placed by a click 5 right of and 5 behind the middle of the
/// face stands shifted 5 and 5 (`place_hole_at`), the removal of a face has no field, a datum plane opens on an offset
/// of 10 with its two shifts, two tilts and turn at 0, a linear pattern on 3 copies 25 apart, a circular one on 6 over
/// a whole turn (`start_body_cmd`, `start_datum_cmd`, `start_array_cmd`). Coverage of an equal behaviour.
#[test]
fn the_tools_of_a_body_open_on_the_released_fields() {
    let rows = [
        Opens {
            tool: code!("hole"),
            picks: vec![Aim::Face(OFF_MIDDLE)],
            fields: vec!["diameter=6", "depth=15", "shift-u=5", "shift-v=5"],
        },
        Opens { tool: code!("remove-face"), picks: vec![Aim::Face(TOP)], fields: Vec::new() },
        Opens {
            tool: code!("datum-plane"),
            picks: vec![Aim::Face(TOP)],
            fields: vec!["offset=10", "shift-x=0", "shift-y=0", "tilt-x=0", "tilt-y=0", "turn=0"],
        },
        Opens { tool: code!("array-linear"), picks: vec![Aim::Face(TOP)], fields: vec!["copies=3", "step-x=25"] },
        Opens { tool: code!("array-circular"), picks: vec![Aim::Face(TOP)], fields: vec!["copies=6", "angle=360"] },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("opens-{}", row.tool));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", row.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        for aim in &row.picks {
            driver.click_aim(aim).expect("a click");
        }
        driver.settle().expect("settled");
        let now = shown(&driver);
        if now != row.fields {
            faults.push(format!("{}: {now:?}, released {:?}", row.tool, row.fields));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE MEASURE STEPS BACK BY ESC: the first Esc lets go what it took and keeps the tool, the second puts it down, as
/// the released measure did (`CommandTool::back` of the measure: the picks first, then the tool). Coverage of an equal
/// behaviour.
#[test]
fn the_measure_lets_go_what_it_took_then_is_put_down_by_esc() {
    let mut driver = start("measure-esc");
    Fixture::Block.build(&mut driver).expect("the block");
    let measure = driver.tool("part", code!("measure")).expect("the measure");
    driver.take(&measure).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the top");
    let took = driver.held_count("first");
    driver.escape().expect("Esc");
    driver.settle().expect("settled");
    let after_first = (driver.held_count("first"), driver.tool_in_hand().is_some());
    driver.escape().expect("Esc again");
    driver.settle().expect("settled");
    let after_second = driver.tool_in_hand();
    driver.quit();
    assert_eq!((took, after_first, after_second), (1, (0, true), None), "the measure by Esc");
}

/// A VERTEX CLICKED FOR A POINT AT COORDINATES TYPES ITS NUMBERS, A CLICK PAST EVERY VERTEX IS REFUSED, as the released
/// snap of a datum point did (`datum_point_snap`): the far top right corner of the block clicked writes 40.000, 30.000
/// and 10.000 into X, Y and Z, nothing is held, the tool stays at coordinates; a click on empty space is refused
/// "Missed - click a body vertex (or set X/Y/Z at the geometry)"; Enter makes the point there. Reported behaviour: the
/// click was answered "The tool does not take what was clicked", the vertex was never offered to the tool.
#[test]
fn a_vertex_clicked_for_a_point_at_coordinates_types_its_numbers() {
    let mut faults = Vec::new();
    let mut driver = start("datum-point-numbers");
    Fixture::Block.build(&mut driver).expect("the block");
    let point = driver.tool("part", code!("datum-point")).expect("the datum point");
    driver.take(&point).expect("taken");
    driver.click_aim(&Aim::Vertex(Point3 { x: 40.0, y: 30.0, z: 10.0 })).expect("the corner clicked");
    driver.settle().expect("settled");
    let typed: Vec<Option<String>> = ["at-x", "at-y", "at-z"].into_iter().map(|f| field_text(&driver, f)).collect();
    // the stored text of a number the program writes (`Formula::literal`): "40", not a caption's digits
    let expected = [40.0, 30.0, 10.0].map(|v| qymcad_value::Formula::literal(v).map(|stored| stored.text().to_owned()));
    if typed != expected || driver.held_count("vertex-numbers") != 0 {
        let refused: Vec<String> = driver.harness().told().into_iter().map(|t| t.words).collect();
        faults.push(format!(
            "5.2.84: the corner clicked typed {typed:?}, held {}; told {refused:?}",
            driver.held_count("vertex-numbers")
        ));
    }
    let bound = driver.say(key!("vp-point-bound"));
    if !driver.harness().told().iter().any(|t| t.tone == Tone::Info && t.words == bound) {
        let told: Vec<String> = driver.harness().told().into_iter().map(|t| t.words).collect();
        faults.push(format!("5.2.84: the corner clicked did not say the point is bound; told {told:?}"));
    }
    let before = driver.harness().told_count();
    driver.click_aim(&Aim::Space(Point3 { x: -80.0, y: -80.0, z: 0.0 })).expect("a click on nothing");
    driver.settle().expect("settled");
    let said: Vec<String> = driver.harness().words_since_in(before, Tone::Refusal);
    if said != [driver.say(key!("vp-miss-vertex-or-xyz"))] {
        faults.push(format!("5.2.84: a click on nothing said {said:?}"));
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    if driver.last_node(Some(qymcad_doc::FeatureCode::Point)).is_err() {
        faults.push("5.2.84: Enter made no point".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What a draft holds: the faces to tilt and the neutral face.
#[derive(Debug, PartialEq)]
struct DraftHeld {
    faces: usize,
    neutral: usize,
}

/// "Neutral face" pressed, then the face at `at` clicked; what the draft holds after.
fn neutral_clicked(driver: &mut Driver, at: Point3) -> DraftHeld {
    for aim in [Aim::Press(qymcad_tool::PressKey::of(code!("neutral"))), Aim::Face(at)] {
        driver.click_aim(&aim).expect("clicked");
        driver.settle().expect("settled");
        driver.calm_frames();
    }
    DraftHeld { faces: driver.held_count("faces"), neutral: driver.held_count("neutral") }
}

/// THE NEUTRAL FACE OF A DRAFT IS PICKED BY ITS BUTTON, LEAVES THE FACES TO TILT AND IS LET GO CLICKED AGAIN, as the
/// released draft did (`click_on_body` with `pick_neutral`): the front taken to tilt, "Neutral face" pressed and the
/// top clicked makes the top neutral; pressed again and the front clicked makes the front neutral and takes it out of
/// the faces to tilt; pressed again and the front clicked again lets the neutral face go.
#[test]
fn the_neutral_face_of_a_draft_leaves_the_faces_to_tilt_and_is_let_go_clicked_again() {
    let mut faults = Vec::new();
    let mut driver = start("draft-neutral");
    Fixture::Block.build(&mut driver).expect("the block");
    let draft = driver.tool("part", code!("draft")).expect("the draft");
    driver.take(&draft).expect("taken");
    driver.click_aim(&Aim::Face(FRONT)).expect("the front clicked");
    driver.settle().expect("settled");
    driver.calm_frames();
    let top = neutral_clicked(&mut driver, TOP);
    if top != (DraftHeld { faces: 1, neutral: 1 }) {
        faults.push(format!("5.2.58: the top made neutral: {top:?}"));
    }
    let front = neutral_clicked(&mut driver, FRONT);
    if front != (DraftHeld { faces: 0, neutral: 1 }) {
        faults.push(format!("5.2.58: the front made neutral: {front:?}"));
    }
    let again = neutral_clicked(&mut driver, FRONT);
    if again != (DraftHeld { faces: 0, neutral: 0 }) {
        faults.push(format!("5.2.58: the neutral front clicked again: {again:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The plane of the section the view shows: its point and its normal.
pub(crate) fn section_shown(driver: &mut Driver) -> Option<qymcad_math::Plane> {
    driver.view().ok().and_then(|view| view.scene.section()).map(|section| section.plane)
}

/// THE SECTION'S FLIP TURNS THE PLANE AND ITS OFFSET OVER, AND ENTER LEAVES THE SECTION ON WITH THE TOOL PUT DOWN, as
/// the released section did (`section_flip`: the normal and the offset change sign; `PlaneTools::put_down`: the section
/// stays on, no longer in hand): the top of the block clicked and the offset typed 2 shows the plane at 12 facing up;
/// "Flip" pressed shows the same plane facing down and the offset reading -2; Enter puts the tool down and the view
/// still shows the plane facing down.
#[test]
fn the_flip_of_a_section_turns_its_plane_and_offset_and_enter_leaves_it_on() {
    let mut faults = Vec::new();
    let mut driver = start("section-flip");
    Fixture::Block.build(&mut driver).expect("the block");
    let section = driver.tool("part", code!("section")).expect("the section");
    let using = qymcad_harness::ToolUse {
        end: qymcad_harness::End::InHand,
        ..qymcad_harness::ToolUse::of(
            section,
            vec![Aim::Face(TOP)],
            vec![qymcad_harness::Typed::number(code!("offset"), 2.0)],
        )
    };
    driver.use_tool(&using).expect("the section on the top, 2 up");
    let up = qymcad_math::Vec3 { x: 0.0, y: 0.0, z: 1.0 };
    let stands = |plane: Option<qymcad_math::Plane>, normal: qymcad_math::Vec3| {
        plane.is_some_and(|p| (p.origin.z - 12.0).abs() < 1e-6 && (p.normal.get() - normal).length() < 1e-9)
    };
    let before = section_shown(&mut driver);
    if !stands(before, up) {
        faults.push(format!("5.2.99: the section 2 over the top stands {before:?}"));
    }
    driver.click_aim(&Aim::Press(qymcad_tool::PressKey::of(code!("flip")))).expect("Flip pressed");
    driver.settle().expect("settled");
    let turned = section_shown(&mut driver);
    let offset = field_text(&driver, "offset");
    if !stands(turned, -up) || offset.as_deref() != Some("-2") {
        faults.push(format!("5.2.99: flipped, the section stands {turned:?}, the offset reads {offset:?}"));
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let left = section_shown(&mut driver);
    if driver.tool_in_hand().is_some() || !stands(left, -up) {
        faults.push(format!("5.2.104: after Enter in hand {:?}, the section stands {left:?}", driver.tool_in_hand()));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// ENTER WITH THE MEASURE IN HAND DOES NOTHING: the measure stays in hand with what it measures, as the released
/// measure stayed (`PlaneTools::apply`: what is pointed at is not applied; its head `AfterApply::Stays`).
#[test]
fn enter_with_the_measure_in_hand_does_nothing() {
    let mut driver = start("measure-enter");
    Fixture::Block.build(&mut driver).expect("the block");
    let measure = driver.tool("part", code!("measure")).expect("the measure");
    driver.take(&measure).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the top");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand();
    let first = driver.held_count("first");
    driver.quit();
    assert!(in_hand == Some(measure) && first == 1, "5.2.107: after Enter in hand {in_hand:?}, the top held {first}");
}

/// A PRIMITIVE MADE ON THE BLOCK GOES INTO THE ONE BODY OF THE PART, as the released primitive was merged into the
/// part's single body (`apply_prim_cmd`: `finish_base_body`): the box placed on the top and applied leaves the part one
/// body.
#[test]
fn a_primitive_made_on_a_body_goes_into_the_one_body_of_the_part() {
    let mut driver = start("box-merges");
    Fixture::Block.build(&mut driver).expect("the block");
    let bodies = |driver: &mut Driver| {
        driver.view().map_or(0, |view| {
            view.scene.items().iter().filter(|item| matches!(item.item(), qymcad_doc::ItemRef::Body(_))).count()
        })
    };
    let before = bodies(&mut driver);
    let cube = driver.tool("part", code!("box")).expect("the box");
    driver.take(&cube).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the top");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::Primitive)).is_ok();
    let after = bodies(&mut driver);
    driver.quit();
    assert!(made && before == 1 && after == 1, "5.2.82: made {made}, bodies {before} -> {after}");
}

/// A tool of a face, the size it opens at and the field its arrow drives.
struct FaceArrowCase {
    tool: Code,
    size: f64,
    field: &'static str,
    handle: &'static str,
}

/// THE TOOLS THAT SIZE A WALL FROM A FACE SHOW AN ARROW ON IT, as the released shell, thicken and push face drew one
/// (`face_arrow_geometry`, `cmd_arrow_ref`), and the split of a body the arrow of its offset from the plane taken
/// (`face_arrow_key`: `offset`): the top of the block clicked, the arrow stands over the middle of the top at the
/// size the tool opens at, pointing up; dragged up through the window's frames, it makes the size larger.
#[test]
fn the_tools_of_a_face_show_an_arrow_of_their_size_and_a_drag_sets_it() {
    let rows = [
        FaceArrowCase { tool: code!("shell"), size: 2.0, field: "thickness", handle: "size-arrow" },
        FaceArrowCase { tool: code!("thicken"), size: 2.0, field: "value", handle: "size-arrow" },
        FaceArrowCase { tool: code!("push-face"), size: 5.0, field: "value", handle: "size-arrow" },
        FaceArrowCase { tool: code!("split-body"), size: 0.0, field: "offset", handle: "offset-arrow" },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("face-arrow-{}", row.tool));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", row.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Face(TOP)).expect("the top");
        driver.settle().expect("settled");
        let arrow = driver
            .harness()
            .held(|tool| tool.derived.handles.iter().find(|h| h.handle.as_str() == row.handle).cloned())
            .flatten();
        let over = Point3 { x: TOP.x, y: TOP.y, z: TOP.z + row.size };
        let up = qymcad_math::Vec3 { x: 0.0, y: 0.0, z: 1.0 };
        let Some(arrow) = arrow.clone().filter(|a| a.at.distance(over) < 1e-6 && (a.dir.get() - up).length() < 1e-9)
        else {
            faults.push(format!("{}: the arrow stands {arrow:?}", row.tool));
            driver.quit();
            continue;
        };
        let from = driver.on_screen(arrow.at).expect("the arrow is seen");
        let ahead = driver.on_screen(arrow.at + arrow.dir.get()).expect("the arrow is seen");
        let way = (ahead - from).normalized();
        let path = qymcad_harness::DragPath {
            from: from + way * 30.0,
            to: from + way * 70.0,
            button: qymcad_harness::Button::Primary,
            steps: Some(8),
        };
        driver.drag(&path).expect("the arrow dragged");
        let dragged = field_text(&driver, row.field).and_then(|text| text.parse::<f64>().ok());
        if !dragged.is_some_and(|value| value > row.size + 0.5) {
            faults.push(format!("{}: the arrow dragged up 40 points, {} reads {dragged:?}", row.tool, row.field));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "5.2.51: {faults:#?}");
}

/// "Reference face" of the chamfer pressed, then the face at `at` clicked; how many reference faces the chamfer holds.
fn reference_clicked(driver: &mut Driver, at: Point3) -> usize {
    for aim in [Aim::Press(qymcad_tool::PressKey::of(code!("reference-face"))), Aim::Face(at)] {
        driver.click_aim(&aim).expect("clicked");
        driver.settle().expect("settled");
        driver.calm_frames();
    }
    driver.held_count("reference")
}

/// THE REFERENCE FACE OF A CHAMFER IS PICKED BY ITS BUTTON AND LET GO CLICKED AGAIN, as the released chamfer took it
/// (`take_reference_face`): the top front edge taken, two distances chosen, "Reference face" pressed and the front
/// clicked holds the front as the reference, the edge kept; pressed again and the front clicked again lets it go.
#[test]
fn the_reference_face_of_a_chamfer_is_picked_by_its_button_and_let_go_clicked_again() {
    let mut driver = start("chamfer-reference");
    Fixture::Block.build(&mut driver).expect("the block");
    let chamfer = driver.tool("part", code!("chamfer")).expect("the chamfer");
    driver.take(&chamfer).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the top front edge");
    driver.settle().expect("settled");
    driver.calm_frames();
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("size")), choice: ChoiceKey::of(code!("two-distances")) });
    let before = driver.harness().told_count();
    let taken = reference_clicked(&mut driver, FRONT);
    let edges = driver.held_count("edges");
    let again = reference_clicked(&mut driver, FRONT);
    let said: Vec<String> = driver.harness().words_since_in(before, Tone::Info);
    let expected = [driver.say(key!("vp-chamfer-ref-set")), driver.say(key!("vp-chamfer-ref-cleared"))];
    driver.quit();
    assert!(taken == 1 && edges == 1 && again == 0, "5.2.47: reference {taken} with {edges} edges, then {again}");
    assert_eq!(said, expected, "5.2.47: the words of the reference set and let go");
}

/// A CORNER CLICKED WITH THE FILLET IN HAND TAKES AN EDGE UNTIL AN EDGE IS PICKED, as the released `pick_edge_3d` did:
/// a corner outranked an edge only among the ends of the edges selected (`fillet_vertex_at` answered nothing while no
/// edge was selected), so the right end of the top front edge clicked first takes an edge there and no corner; with the
/// top front edge picked, the same corner takes a radius of its own.
#[test]
fn a_corner_clicked_with_the_fillet_takes_an_edge_until_an_edge_is_picked() {
    let corner = Aim::Vertex(Point3 { x: 40.0, y: 0.0, z: 10.0 });
    let mut driver = start("fillet-corner-first");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&corner).expect("the corner clicked");
    driver.settle().expect("settled");
    let first = (driver.held_count("edges"), driver.held_count("vertices"));
    driver.quit();
    let mut driver = start("fillet-corner-after");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the top front edge clicked");
    driver.settle().expect("settled");
    driver.calm_frames();
    driver.click_aim(&corner).expect("the corner clicked");
    driver.settle().expect("settled");
    let after = (driver.held_count("edges"), driver.held_count("vertices"));
    driver.quit();
    assert_eq!((first, after), ((1, 0), (1, 1)), "5.2.42: (edges, corners) with no edge picked, then with one");
}

/// THE SECTION HAS AN ARROW OF ITS OFFSET, AND DRAGGING IT SHIFTS THE PLANE, as the released section drew the normal
/// arrow of its plane and dragged it (`draw_section_gizmo`, `section.drag`): the top of the block clicked, the arrow
/// stands on the plane pointing up; dragged up, the offset reads more than zero and the plane shown stands over the
/// top. Reported behaviour: the offset could only be typed, no arrow stood on the plane.
#[test]
fn the_section_has_an_arrow_of_its_offset_and_dragging_it_shifts_the_plane() {
    let mut driver = start("section-arrow");
    Fixture::Block.build(&mut driver).expect("the block");
    let section = driver.tool("part", code!("section")).expect("the section");
    driver.take(&section).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the top");
    driver.settle().expect("settled");
    let handles = crate::laid_handles(&mut driver).expect("GUARD: the section is in hand");
    let Some(arrow) = crate::arrow_on_screen(&handles, "offset-arrow") else {
        driver.quit();
        panic!("no arrow of the offset stands on the plane of the section");
    };
    driver.drag(&crate::along_arrow(arrow, 40.0)).expect("the arrow dragged up");
    driver.settle().expect("settled");
    let offset = field_text(&driver, "offset");
    let shown = section_shown(&mut driver);
    driver.quit();
    let shifted = offset.as_deref().and_then(|text| text.parse::<f64>().ok()).is_some_and(|mm| mm > 0.0);
    let over = shown.is_some_and(|plane| plane.origin.z > 10.0 + 1e-6);
    assert!(shifted && over, "the arrow dragged up: the offset reads {offset:?}, the section stands {shown:?}");
}

/// THE MEASURE OF TWO VERTICES NAMES THEM AND SAYS THE RUN ALONG X, Y AND Z, as the released readout did
/// (`measure_text`: "vertex - vertex", the distance, then the run "dx / dy / dz"): the two ends of the front top edge of
/// the block, 40 apart along X. Reported behaviour: the readout gave the distance alone, neither the names nor the run
/// along each axis.
#[test]
fn the_measure_of_two_vertices_names_them_and_says_the_run_along_each_axis() {
    use qymcad_phrase::{Arg, Phrase};
    let mut driver = start("measure-words");
    Fixture::Block.build(&mut driver).expect("the block");
    let measure = driver.tool("part", code!("measure")).expect("the measure");
    driver.take(&measure).expect("taken");
    for corner in [Point3 { x: 0.0, y: 0.0, z: 10.0 }, Point3 { x: 40.0, y: 0.0, z: 10.0 }] {
        driver.click_aim(&Aim::Vertex(corner)).expect("a corner of the front top edge");
        driver.settle().expect("settled");
    }
    let said: Vec<String> = driver
        .harness()
        .held(|tool| tool.derived.says.iter().map(|notice| driver.harness().say(&notice.phrase)).collect())
        .unwrap_or_default();
    let vertex = || Arg::Phrase(Box::new(Phrase::new(key!("m3-vertex"))));
    let names = driver.harness().say(&Phrase::new(key!("m3-pair")).with("first", vertex()).with("second", vertex()));
    let run = driver.harness().say(
        &Phrase::new(key!("m3-delta"))
            .with("dx", Arg::length_digits(40.0))
            .with("dy", Arg::length_digits(0.0))
            .with("dz", Arg::length_digits(0.0)),
    );
    driver.quit();
    assert!(said.contains(&names) && said.contains(&run), "the measure of two vertices says {said:?}");
}

/// A RECESS NOT WIDER THAN ITS HOLE IS REFUSED AT ITS OWN FIELD, as the released check of the hole
/// (`hole-recess-not-wider` at the diameter of the recess): a counterbore on the top of the block, its recess typed as
/// wide as the hole (6) - that refusal stands at the field of the recess, its words shown, and Enter makes no step.
#[test]
fn a_recess_not_wider_than_its_hole_is_refused_at_its_own_field() {
    use qymcad_tool::InputRef;
    let mut driver = start("dress-recess-not-wider");
    Fixture::Block.build(&mut driver).expect("the block");
    let hole = driver.tool("part", code!("hole")).expect("the hole");
    driver.take(&hole).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the top");
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("shape")), choice: ChoiceKey::of(code!("counterbore")) });
    let recess = FieldKey::new("recess-diameter").expect("a field key");
    let across = field_text(&driver, "diameter").expect("the diameter of the hole");
    driver.type_field(&recess, &across).expect("the recess typed as wide as the hole");
    driver.settle().expect("settled");
    let at = InputRef::Field(recess.clone());
    let refused = driver
        .harness()
        .held(|tool| tool.refusal_at(&at).map(|refusal| qymcad_notice::Notice::of(refusal)))
        .flatten()
        .filter(|notice| notice.phrase.key == qymcad_phrase::MessageKey::Builtin(key!("hole-recess-not-wider")));
    let words = refused.as_ref().map(|notice| driver.harness().say(&notice.phrase));
    let shown = words.as_deref().is_some_and(|words| driver.widget(words).is_some());
    let nodes = crate::undo_steps(&driver);
    let _enter = driver.enter();
    driver.settle().expect("settled");
    let made = crate::undo_steps(&driver) - nodes;
    driver.quit();
    assert!(
        shown && made == 0,
        "a recess of {across} on a hole of {across}: refused {words:?}, shown {shown}, {made} steps"
    );
}
