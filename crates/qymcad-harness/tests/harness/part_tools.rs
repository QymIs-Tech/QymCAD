//! THE PART'S TOOLS driven through the window where their behaviour is read against the released program: what a tool
//! says on its plate and what it builds from the values a person types in its box.

use crate::selected;
use qymcad_doc::TopoKind;
use qymcad_harness::{Driver, Fixture, words_of};
use qymcad_math::Point3;
use qymcad_phrase::{MessageKey, Tone, key};
use qymcad_tool::{Aim, FieldKey, code};

use crate::{start, volume};

/// A THREAD WHOSE CLEARANCE THE PITCH HAS NO ROOM FOR IS CAPPED, SAID IN RED AND BUILT, as the released program did:
/// an outer M20 x 2.5 on the cylinder of 20 across and 10 high, cut its whole height from the top with no run-outs at
/// the fresh clearance of 0.2. The plate says in the tone of a refusal that 0.131 is used (shown by the one display
/// of a number at its factory two decimals, 0.13) and 0.24 is to come off the diameter; Enter builds the thread with the groove moved radially by the rest. The released program removed
/// 645.90 mm^3 so (464.77 at a clearance of 0, the stand `thread_fit`); within 1 % of it, as both are measured by
/// their display meshes. Reported behaviour: the clearance was refused at the click and nothing was built.
#[test]
fn a_thread_whose_clearance_the_pitch_has_no_room_for_is_capped_said_in_red_and_built_as_released() {
    const RELEASED_REMOVED: f64 = 645.90;
    let mut driver = start("thread-fit-capped");
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    let before = volume(&mut driver);
    let thread = driver.tool("part", code!("thread")).expect("the thread");
    driver.take(&thread).expect("the thread taken");
    let side = Point3 { x: 27.071, y: 7.929, z: 7.5 };
    driver.click_aim(&Aim::Face(side)).expect("the side of the cylinder clicked");
    for (field, value) in [("length", "10"), ("lead-in", "0"), ("lead-out", "0"), ("fit", "0.2")] {
        let key = FieldKey::new(field).expect("a field key");
        driver.type_field(&key, value).expect("a value typed");
    }
    driver.settle().expect("the box settled");
    let capped = MessageKey::Builtin(key!("cmd-thread-fit-capped"));
    let said = driver
        .harness()
        .held(|tool| tool.derived.says.iter().find(|notice| notice.phrase.key == capped).map(|notice| notice.tone));
    assert_eq!(said.flatten(), Some(Tone::Refusal), "the plate does not say in red that the clearance is capped");
    let used = qymcad_value::format_value(&qymcad_value::NumberStyle::default(), qymcad_value::Quantity::Length, 0.131)
        .expect("a finite number")
        .digits;
    let shown = driver.harness().seen().nodes.iter().any(|node| words_of(node).is_some_and(|w| w.contains(&used)));
    assert!(shown, "the plate does not show the clearance used, {used}");
    driver.enter().expect("Enter");
    driver.settle().expect("the thread built");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::Thread));
    assert!(made.is_ok(), "Enter built no thread: {made:?}");
    let removed = before - volume(&mut driver);
    assert!(
        (removed - RELEASED_REMOVED).abs() <= RELEASED_REMOVED * 0.01,
        "the thread removed {removed:.2} mm^3, the released one {RELEASED_REMOVED:.2}"
    );
    driver.quit();
}

/// A CLICK WITH NOTHING IN HAND ON THE SIDE OF A CYLINDER SELECTS IT, AND THE THREAD TAKEN AFTER HOLDS IT: in the view
/// of the bodies the released window picked a corner or an edge under the pointer, else the face, never a point of a
/// sketch drawn over the bodies; the thread took what was picked before it (`gsel.before`, by CLAUDE.md "Tools" rule
/// 2). Reported behaviour: the click selected the point of the sketch's circle under the pointer, the thread held
/// nothing.
#[test]
fn a_click_on_the_side_of_a_cylinder_selects_it_and_the_thread_taken_after_holds_it() {
    let mut driver = start("thread-taken-before");
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    let side = Point3 { x: 27.071, y: 7.929, z: 7.5 };
    driver.select(&[Aim::Face(side)]).expect("the side clicked with nothing in hand");
    let of_body = driver.harness().read(|read| {
        let kinds = [TopoKind::Face, TopoKind::Edge];
        read.selection()
            .items()
            .iter()
            .filter(|picked| picked.sub.is_some_and(|sub| kinds.contains(&sub.kind())))
            .count()
    });
    let picked = driver.harness().read(|read| format!("{:?}", read.selection().items()));
    assert_eq!(of_body, Some(1), "the click selected {picked:?}, not a face or an edge of the cylinder");
    let thread = driver.tool("part", code!("thread")).expect("the thread");
    driver.take(&thread).expect("the thread taken");
    let held = driver.values_held();
    assert_eq!(held, Some(1), "the thread taken after the click holds nothing");
    driver.quit();
}

/// A COMMAND OF THE PART APPLIED LEAVES NOTHING SELECTED, A BOOLEAN ITS BODY: the released Part put a command down
/// after its Apply with the selection emptied (`put_down_command`: `Sel::None`), and the boolean selected the body it
/// made (`apply_boolean`: `select_body`). A pick left selected is taken by the next tool as picked before it.
/// Reported behaviour: a split of faces applied stood selected, and a fillet taken after it rounded the four edges of
/// the top face its plane was taken from.
#[test]
fn a_command_of_the_part_applied_leaves_nothing_selected_and_a_boolean_its_body() {
    let mut driver = start("selection-after-apply");
    Fixture::Block.build(&mut driver).expect("the block");
    let chamfer = driver.tool("part", code!("chamfer")).expect("the chamfer");
    driver.take(&chamfer).expect("the chamfer taken");
    driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the top front edge clicked");
    driver.enter().expect("Enter");
    driver.settle().expect("the chamfer built");
    assert!(driver.last_node(Some(qymcad_doc::FeatureCode::Chamfer)).is_ok(), "Enter built no chamfer");
    assert_eq!(selected(&driver), Vec::new(), "the chamfer applied left something selected");
    driver.quit();

    let mut driver = start("selection-after-boolean");
    Fixture::OverlappingPiecesUpperPicked.build(&mut driver).expect("the two pieces");
    let boolean = driver.tool("part", code!("boolean")).expect("the boolean");
    driver.take(&boolean).expect("the boolean taken");
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 0.0, z: 2.5 })).expect("the lower piece clicked");
    driver.enter().expect("Enter");
    driver.settle().expect("the boolean built");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::BodyBoolean)).expect("Enter built no boolean");
    let qymcad_doc::AnyId::Node(node) = made else { panic!("the boolean is no node: {made:?}") };
    assert_eq!(
        selected(&driver),
        vec![qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Node(node))],
        "the boolean applied does not leave its body selected"
    );
    driver.quit();
}

/// A TOOL THAT WORKS A BODY, TAKEN IN A PART WITH NO BODY, IS REFUSED IN WORDS AND NOTHING IS IN HAND: the released
/// Part refused the commands on a body before opening them (`start_body_cmd`, `start_draft_cmd` and their kin:
/// `msg-no-body`; the thread `msg-no-cylinder`), so no box of values stood with nothing to stand by. The stitch, the
/// trim and the recognition of a mesh opened. Reported behaviour: a hole taken in a new part showed its diameter but
/// its depth could not be reached.
#[test]
fn a_tool_that_works_a_body_taken_in_a_part_with_no_body_is_refused_in_words() {
    let no_body = MessageKey::Builtin(key!("msg-no-body"));
    let no_cylinder = MessageKey::Builtin(key!("msg-no-cylinder"));
    let refused = [
        "fillet",
        "chamfer",
        "shell",
        "hole",
        "draft",
        "push-face",
        "remove-face",
        "thicken",
        "face-copy",
        "offset-surface",
        "surface-replace",
        "patch",
        "split-body",
        "split-face",
        "mirror",
        "thread",
    ];
    let mut driver = start("no-body-refused");
    let mut faults = Vec::new();
    for name in refused {
        let tool = driver.tool("part", qymcad_tool::Code::new(name).expect("a code")).expect("the tool");
        let taken = driver.take(&tool);
        let said = driver
            .harness()
            .read(|read| read.board().history().last().map(|told| (told.notice.phrase.key.clone(), told.notice.tone)))
            .flatten();
        let word = if name == "thread" { no_cylinder.clone() } else { no_body.clone() };
        if taken.is_ok() || said != Some((word.clone(), Tone::Refusal)) {
            faults.push(format!("{name}: taken {:?}, said {said:?}, expected {word:?} as a refusal", taken.is_ok()));
        }
        driver.put_down().expect("put down");
    }
    for name in ["stitch", "trim", "recognise"] {
        let tool = driver.tool("part", qymcad_tool::Code::new(name).expect("a code")).expect("the tool");
        if driver.take(&tool).is_err() {
            faults.push(format!("{name}: not taken in a part with no body"));
        }
        driver.put_down().expect("put down");
    }
    assert!(faults.is_empty(), "{faults:#?}");
    driver.quit();
}

/// A tool of the bodies and the words it says when Esc puts it down.
struct PutDownWords {
    tool: qymcad_tool::Code,
    said: qymcad_phrase::Key,
}

/// THE TOOLS OF THE BODIES PUT DOWN BY ESC SAY WHAT THE RELEASED ONES SAID: the mirror "Cancelled" (`msg-cancelled`),
/// the boolean being made "The body boolean is cancelled" (`in-bool-cancelled`), the measure "Measuring is off"
/// (`in-measure-off`); each taken over a block, Esc until it is out of hand; a boolean reopened says "Cancelled".
#[test]
fn the_tools_of_the_bodies_put_down_by_esc_say_what_the_released_ones_said() {
    let cases = [
        PutDownWords { tool: code!("mirror"), said: key!("msg-cancelled") },
        PutDownWords { tool: code!("boolean"), said: key!("in-bool-cancelled") },
        PutDownWords { tool: code!("measure"), said: key!("in-measure-off") },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut driver = start(&format!("put-down-{}", case.tool.as_str()));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", case.tool.clone()).expect("the tool");
        driver.take(&tool).expect("the tool taken");
        driver.settle().expect("settled");
        let before = driver.harness().told_count();
        for _ in 0..4 {
            if driver.tool_in_hand().is_none() {
                break;
            }
            driver.escape().expect("Esc");
            driver.settle().expect("settled");
        }
        let said = driver.say(case.said);
        let told: Vec<String> = driver.harness().words_since(before);
        if !told.contains(&said) {
            faults.push(format!("{}: put down by Esc told {told:?}, not {said:?}", case.tool.as_str()));
        }
        driver.quit();
    }
    // a boolean reopened from its row of the tree and put down by Esc says "Cancelled", as the released edit did
    // (`bool_edit_cancel`)
    let mut driver = start("put-down-boolean-edited");
    Fixture::OverlappingPiecesUpperPicked.build(&mut driver).expect("the two pieces");
    let boolean = driver.tool("part", code!("boolean")).expect("the boolean");
    let made = driver.use_tool(&qymcad_harness::ToolUse::of(
        boolean,
        vec![Aim::Face(Point3 { x: 20.0, y: 0.0, z: 2.5 })],
        Vec::new(),
    ));
    driver.settle().expect("settled");
    let node = driver.last_node(Some(qymcad_doc::FeatureCode::BodyBoolean));
    match (made, node) {
        (Ok(()), Ok(node)) => {
            driver.open_row(node).expect("the boolean reopened");
            driver.settle().expect("settled");
            let before = driver.harness().told_count();
            for _ in 0..4 {
                if driver.tool_in_hand().is_none() {
                    break;
                }
                driver.escape().expect("Esc");
                driver.settle().expect("settled");
            }
            let said = driver.say(key!("msg-cancelled"));
            let told: Vec<String> = driver.harness().words_since(before);
            if !told.contains(&said) {
                faults.push(format!("the boolean reopened, put down by Esc told {told:?}, not {said:?}"));
            }
        }
        (made, node) => faults.push(format!("GUARD: the boolean made {made:?}, its node {node:?}")),
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE AUGER SAYS WHERE ITS FIELDS ARE, as the released bar said once the auger was chosen (`cmd-auger-fields-hint`):
/// the thread taken on the side of the cylinder says nothing of it; turned to the auger, its plate says it.
#[test]
fn the_auger_says_where_its_fields_are() {
    use qymcad_tool::{ChoiceKey, ModeIs, ModeKey};
    let mut driver = start("thread-auger-says");
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    let thread = driver.tool("part", code!("thread")).expect("the thread");
    driver.take(&thread).expect("the thread taken");
    driver.click_aim(&Aim::Face(Point3 { x: 27.071, y: 7.929, z: 7.5 })).expect("the side of the cylinder clicked");
    driver.settle().expect("settled");
    let words = driver.say(key!("cmd-auger-fields-hint"));
    let as_thread = driver.widget(&words).is_some();
    driver
        .set_mode(&ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(code!("auger")) })
        .expect("the auger chosen");
    driver.settle().expect("settled");
    let as_auger = driver.widget(&words).is_some();
    driver.quit();
    assert!(!as_thread && as_auger, "{words:?} said as a thread {as_thread}, as an auger {as_auger}");
}

/// The choices of the bar of the thread the released bar laid: the kind (outer and inner), the hand, thread or auger,
/// and the six standards (M, Tr, ACME, Rd, buttress, custom).
const THREAD_BAR: [qymcad_phrase::Key; 11] = [
    key!("cmd-thread-external"),
    key!("cmd-thread-internal"),
    key!("cmd-left-thread"),
    key!("cmd-thread-btn"),
    key!("cmd-auger-btn"),
    key!("thread-std-short-metric"),
    key!("thread-std-short-trapezoidal"),
    key!("thread-std-short-acme"),
    key!("thread-std-short-round"),
    key!("cmd-stop"),
    key!("cmd-custom"),
];

/// THE BAR OF THE THREAD HOLDS WHAT THE RELEASED BAR HELD AND ITS STARTS STAND AT THE GEOMETRY, as the released
/// `thread_opts` laid them: the thread taken on the side of the cylinder - the bar shows its kind, its hand, thread or
/// auger and the six standards, and the number of starts is a field at the geometry (the released bar kept it on the
/// bar and sent it to the box: here every number stands at the geometry).
#[test]
fn the_bar_of_the_thread_holds_what_the_released_bar_held() {
    let mut driver = start("thread-bar-words");
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    let thread = driver.tool("part", code!("thread")).expect("the thread");
    driver.take(&thread).expect("the thread taken");
    driver.click_aim(&Aim::Face(Point3 { x: 27.071, y: 7.929, z: 7.5 })).expect("the side of the cylinder clicked");
    driver.settle().expect("settled");
    // the words are read off the bar of the tools, whose button of the command is "Thread" too,
    let tools = driver.harness().tools_bar_laid().expect("the bar of the tools");
    // and off the head of the bar of the thread, a label "Thread" too: what the bar lays is a widget the person presses
    let off_tools = |driver: &Driver, words: &str| {
        driver
            .widgets(words)
            .iter()
            .any(|node| node.role != "Label" && node.bounds.is_some_and(|at| !tools.contains(at.center())))
    };
    // a choice of a group is offered in its drop-down list
    let mut missing: Vec<String> =
        THREAD_BAR.iter().map(|key| driver.say(*key)).filter(|words| !off_tools(&driver, words)).collect();
    let listed = driver.listed_choices().expect("the lists read");
    missing.retain(|words| !listed.contains(words));
    // the captions of the kind and of the standard are words, not choices
    for caption in [key!("cmd-kind"), key!("cmd-standard")] {
        let words = driver.say(caption);
        if driver.widget(&words).is_none() {
            missing.push(words);
        }
    }
    let starts = driver.say(key!("cmd-starts"));
    let at_geometry = driver.field_at_geometry(&starts).is_some();
    driver.quit();
    assert!(missing.is_empty(), "the bar of the thread does not show {missing:?}");
    assert!(at_geometry, "the starts {starts:?} have no field at the geometry");
}

/// THE BOX OF THE THREAD LAYS ITS FIELDS AS THE RELEASED BOX DID, its ends open and its roundings folded:
/// the thread taken on the side of the
/// cylinder - the fields of the nominal, the pitch, the length and the fit stand top to bottom in that order, the
/// lead-in under them in the open section of the ends, the titles of the ends and of the fillets are shown, and the
/// field of the rounding of the crest is not.
#[test]
fn the_box_of_the_thread_lays_its_fields_as_the_released_box_did() {
    let mut driver = start("thread-box-layout");
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    let thread = driver.tool("part", code!("thread")).expect("the thread");
    driver.take(&thread).expect("the thread taken");
    driver.click_aim(&Aim::Face(Point3 { x: 27.071, y: 7.929, z: 7.5 })).expect("the side of the cylinder clicked");
    driver.settle().expect("settled");
    let caption = |driver: &Driver, field: &str| {
        let key = FieldKey::new(field).expect("a field key");
        driver
            .harness()
            .held(|tool| tool.spec.field(&key).map(|spec| tool.derived.field_words(spec)))
            .flatten()
            .map(|caption| driver.harness().say(&caption))
            .unwrap_or_default()
    };
    let mut tops = Vec::new();
    // the lead-in stands open under the fit, the ends being open
    for field in ["nominal", "pitch", "length", "fit", "lead-in"] {
        let words = caption(&driver, field);
        tops.push(driver.field_at_geometry(&words).and_then(|node| node.bounds).map(|at| at.top()));
    }
    let crest = caption(&driver, "crest");
    let crest_shown = driver.field_at_geometry(&crest).is_some();
    let titles: Vec<bool> =
        [key!("box-ends"), key!("box-fillets")].iter().map(|key| driver.widget(&driver.say(*key)).is_some()).collect();
    driver.quit();
    let ordered = tops.iter().all(Option::is_some) && tops.windows(2).all(|pair| pair[0] < pair[1]);
    assert!(ordered, "the fields of the nominal, the pitch, the length, the fit and the lead-in stand at {tops:?}");
    assert_eq!(titles, [true, true], "the titles of the ends and the fillets shown");
    assert!(!crest_shown, "the rounding of the crest stands open, its section not folded");
}

/// EVERY CHOICE OF A LIST OF THE BAR STANDS IN SIGHT WHEN THE LIST OPENS, no scroll: in every workbench, on its
/// fixture, each tool its commands take, one after another in one program, each group of its bar opened in its
/// drop-down list - the list holds no scroll bar, and every choice of the group stands under the button of the list,
/// none past the bottom of the view. A list of one group key in two tools (the result of an extrusion of three choices,
/// of a loft of four) opens at its own size.
///
/// Reported behaviour: the list of the loft opened on three of its four choices with a scroll bar, after the list of
/// the extrusion of three had been opened.
#[test]
fn every_choice_of_a_list_of_the_bar_stands_in_sight_when_the_list_opens() {
    let mut faults = Vec::new();
    let mut lists = 0_usize;
    for fixture in [Fixture::RectangleSketch, Fixture::RectangleInSketch, Fixture::TwoBlocksInAssembly] {
        let mut driver = start(&format!("bar-lists-in-sight-{}", fixture.code()));
        fixture.build(&mut driver).expect("the fixture");
        lists += lists_in_sight(&mut driver, &mut faults);
        driver.quit();
    }
    assert!(lists > 0, "no list of a bar was opened");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Every list of the bar of every tool of the workbench open now opened in turn; the faults of what it shows written
/// to `faults`; how many lists were opened.
fn lists_in_sight(driver: &mut Driver, faults: &mut Vec<String>) -> usize {
    let bench = driver.harness().bench();
    let tools: Vec<qymcad_tool::ToolId> = driver
        .harness()
        .contracts()
        .into_iter()
        .map(|contract| contract.tool)
        .filter(|tool| Some(&tool.bench) == bench.as_ref())
        .collect();
    let bottom = driver.view().expect("the view").clear.max.y;
    let mut lists = 0_usize;
    for tool in tools {
        if driver.take(&tool).is_err() {
            continue;
        }
        for words in group_words(driver) {
            let Some(shown) = words.first() else { continue };
            let choices = words.get(1..).unwrap_or_default();
            let Some(list) = driver.list_showing(shown) else { continue };
            lists += 1;
            let opened = driver.popup_opened(list.center()).expect("the list opened");
            if opened.iter().any(|node| node.role == "ScrollBar") {
                faults.push(format!("{:?}: the list showing {shown:?} scrolls", tool.tool));
            }
            for choice in choices {
                let item = opened.iter().filter(|node| words_of(node) == Some(choice.as_str())).find_map(|n| n.bounds);
                match item {
                    None => faults.push(format!("{:?}: {choice:?} not in the open list", tool.tool)),
                    Some(at) if at.top() < list.bottom() - 1.0 || f64::from(at.bottom()) > bottom => {
                        faults.push(format!("{:?}: {choice:?} out of sight at {at:?}", tool.tool));
                    }
                    Some(_) => {}
                }
            }
            driver.click(list.center()).expect("the list closed");
        }
        driver.put_down().expect("put down");
    }
    lists
}

/// The words of each group the tool in hand shows: the choice in force first, then every choice of the group.
fn group_words(driver: &Driver) -> Vec<Vec<String>> {
    let phrases = driver
        .harness()
        .held(|held| {
            held.spec
                .modes
                .iter()
                .filter(|group| group.shown.holds(held.state))
                .map(|group| {
                    let words = |key: &qymcad_tool::ChoiceKey| held.choice_word(group, key);
                    std::iter::once(words(held.chosen(group)))
                        .chain(group.choices.iter().map(|choice| words(&choice.key)))
                        .flatten()
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    phrases.into_iter().map(|group| group.iter().map(|phrase| driver.harness().say(phrase)).collect()).collect()
}
