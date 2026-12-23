//! TEMPLATES OF OPERATIONS, from the click: the row of a contour of one block kept as a template by "Save as template"
//! of its menu - a library of templates in the person's folder; "Apply template" taken on the top of a second block
//! set up on its own, the template chosen on its bar - its path drawn before Enter; Enter lays a contour of the same
//! values on the second block in its setup, as one step, which undo takes out and redo lays again alike; a template
//! laid on a deeper window, or on a taller part, goes as deep as the tool offers there; a fresh program lists the
//! starting set and lays one of it.

use qymcad_cam::{ContourRecord, OperationKind};
use qymcad_harness::{Against, Driver, RunEnds, RunOn, plan_row_words};
use qymcad_home::ResourceKind;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{ModeKey, code};
use qymcad_view::StandardView;

use crate::machining::{cam_section, enter, two_blocks_brought_in};

/// What a contour laid by the template keeps of the one it was saved from, and where it lies.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Laid {
    /// The setup it is cut in, by its place among the setups from 0.
    setup: Option<usize>,
    /// The part its curves lie on, by its place among the parts brought in from 0.
    part: Option<usize>,
    /// The values the template carries.
    values: Values,
}

/// The values of a contour a template carries.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Values {
    side: qymcad_cam::ContourSide,
    heights: qymcad_cam::OpHeights,
    step_down: qymcad_math::Length,
    rates: qymcad_cam::OpRates,
}

impl Values {
    /// Of `contour`.
    fn of(contour: &ContourRecord) -> Values {
        Values { side: contour.side, heights: contour.heights, step_down: contour.step_down, rates: contour.rates }
    }
}

/// Every contour of the section as it lies, in the order of the plan.
fn laid(driver: &Driver) -> Vec<Laid> {
    let section = cam_section(driver);
    let setups: Vec<_> = section.setups().map(|entry| entry.id).collect();
    let parts: Vec<_> = section.parts().map(|entry| entry.id).collect();
    section
        .operations()
        .filter_map(|entry| match &entry.op.kind {
            OperationKind::Contour(contour) => Some(Laid {
                setup: setups.iter().position(|id| *id == entry.op.setup),
                part: contour.curves.first().and_then(|curves| parts.iter().position(|id| *id == curves.part)),
                values: Values::of(contour),
            }),
            OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Drill(_)
            | OperationKind::Slot(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Surface(_)
            | OperationKind::Chamfer(_)
            | OperationKind::Bore(_)
            | OperationKind::Thread(_) => None,
        })
        .collect()
}

/// THE ROW OF A CONTOUR KEPT AS A TEMPLATE AND LAID ON ANOTHER PART: two blocks brought in, the first set up and its
/// top contoured; "Save as template" of the menu of the contour's row writes one library of templates and changes no
/// step of the document; the second block set up and "Apply template" taken on its top, the template chosen on the bar
/// by its name - the view changes before Enter; Enter lays one contour more, on the second block in the second setup,
/// with the values of the first, as one step; undo takes it out, redo lays it again alike.
#[test]
fn a_contour_saved_as_a_template_is_laid_on_a_second_part_with_its_values_in_one_step() {
    let mut driver = crate::start("machining-templates");
    let tops = two_blocks_brought_in(&mut driver);
    for command in [code!("setup"), code!("contour")] {
        qymcad_harness::run_on(&mut driver, RunOn { aim: &tops[0], command, ends: RunEnds::Applied })
            .expect("the first block set up and contoured");
    }
    let first = laid(&driver);
    assert_eq!(first.len(), 1, "GUARD: one contour");
    assert!(crate::resource_files(&driver, ResourceKind::OpTemplate).is_empty(), "GUARD: no template yet");

    let contour = plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    let steps = crate::undo_steps(&driver);
    crate::of_the_row(&mut driver, &contour, key!("cam-menu-save-template"));
    driver.settle().expect("the template written");
    let libraries = crate::resource_files(&driver, ResourceKind::OpTemplate);
    assert_eq!(libraries.len(), 1, "the template is not kept in a library of the person's: {libraries:?}");
    assert_eq!(crate::undo_steps(&driver), steps, "keeping a template wrote a step of the document");

    qymcad_harness::run_on(&mut driver, RunOn { aim: &tops[1], command: code!("setup"), ends: RunEnds::Applied })
        .expect("the second block set up");
    let apply = RunOn { aim: &tops[1], command: code!("apply-template"), ends: RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, apply).expect("Apply template taken on the second block");
    let bare = driver.picture(qymcad_harness::CHECK_PICTURE).expect("a picture of the view");
    choose_the_template_of(&mut driver, contour);
    let previewed = driver.picture(qymcad_harness::CHECK_PICTURE).expect("a picture of the view");
    let apart = crate::pictures_apart(Against { want: &bare, got: &previewed });
    assert!(apart > crate::SAME_SHARE, "the path of the template is not drawn before Enter: {apart}");

    let steps = crate::undo_steps(&driver);
    enter(&mut driver);
    assert_eq!(crate::undo_steps(&driver), steps + 1, "laying the template is not one step");
    let after = laid(&driver);
    let want = Laid { setup: Some(1), part: Some(1), values: first[0].values };
    assert_eq!(after, vec![first[0], want], "the template is not laid on the second block with its values");

    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(laid(&driver), first, "undo does not take the contour laid out");
    driver.redo().expect("redo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(laid(&driver), after, "redo does not lay the contour again alike");
    driver.quit();
}

/// How far under its curves the bottom of every pocket of the section stands, in the order of the plan.
fn pocket_depths(driver: &Driver) -> Vec<f64> {
    crate::machining::cam_operations(driver, |kind| {
        let OperationKind::Pocket(pocket) = kind else { return None };
        Some(-pocket.heights.bottom.offset.mm)
    })
}

/// A pocket made by hand: the depth typed for it, how deep it goes, how deep the one of its template must.
struct Case {
    typed: Option<&'static str>,
    first: f64,
    laid: f64,
}

/// A TEMPLATE LAID ON NEW CURVES GOES AS DEEP AS THE TOOL OFFERS THERE: a pocket of a recess taken by its rim, no depth
/// typed, kept as a template and laid on the window through the block goes through the block and not to the depth of
/// the recess; the depth typed on the first is the depth of the second.
#[test]
fn a_template_laid_on_new_curves_cuts_to_the_bottom_the_tool_offers_there_and_keeps_a_depth_typed() {
    let up = qymcad_tool::kit::BLOCK.height;
    let rim = |x| qymcad_tool::Aim::Edge(qymcad_math::Point3 { x, y: 22.0, z: up });
    let recess = crate::machining_windows::RECESS;
    // a depth is typed under the top of the stock, 1 over the part, and the bottom is kept under the curves
    let cases = [Case { typed: None, first: recess, laid: up }, Case { typed: Some("3"), first: 2.0, laid: 2.0 }];
    for Case { typed, first, laid } in cases {
        let mut driver = crate::machining_windows::windowed("machining-templates-depth");
        let pocket = RunOn { aim: &rim(30.0), command: code!("pocket"), ends: RunEnds::InHand };
        qymcad_harness::run_on(&mut driver, pocket).expect("Pocket taken on the rim of the recess");
        if let Some(depth) = typed {
            driver.type_field(&qymcad_tool::FieldKey::of(code!("depth")), depth).expect("the depth typed");
        }
        enter(&mut driver);
        let made = pocket_depths(&driver);
        assert!(
            matches!(made.as_slice(), [one] if (one - first).abs() < 1e-6),
            "GUARD: the pocket of the recess, {typed:?} typed: {made:?}"
        );

        let row = plan_row_words(&driver, key!("cam-plan-pocket-row"), 1);
        crate::of_the_row(&mut driver, &row, key!("cam-menu-save-template"));
        driver.settle().expect("the template written");
        let apply = RunOn { aim: &rim(10.0), command: code!("apply-template"), ends: RunEnds::InHand };
        qymcad_harness::run_on(&mut driver, apply).expect("Apply template taken on the rim of the window");
        choose_the_template_of(&mut driver, row);
        enter(&mut driver);
        let made = pocket_depths(&driver);
        assert!(
            matches!(made.as_slice(), [_, two] if (two - laid).abs() < 1e-6),
            "the template with {typed:?} typed goes {made:?} deep, not {laid}"
        );
        driver.quit();
    }
}

/// A CUT OVER A SURFACE LAID BY A TEMPLATE GOES TO THE FOOT OF THE PART AS IT IS THERE: the block roughed by layers, no
/// depth typed, kept as a template; the block made taller in the CAD and brought in again, the template laid on it goes
/// down the whole of its new height.
#[test]
fn a_roughing_laid_by_a_template_on_a_taller_part_goes_down_to_its_foot() {
    let height = qymcad_tool::kit::BLOCK.height;
    let mut driver = crate::start("machining-templates-foot");
    qymcad_harness::Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("rough-3d"));
    let feet = |driver: &Driver| -> Vec<f64> {
        crate::machining::cam_operations(driver, |kind| {
            let OperationKind::Surface(surface) = kind else { return None };
            Some(-surface.heights.bottom.offset.mm)
        })
    };
    let made = feet(&driver);
    assert!(matches!(made.as_slice(), [one] if (one - height).abs() < 1e-6), "GUARD: not to the foot: {made:?}");
    let row = plan_row_words(&driver, key!("cam-plan-rough-3d-row"), 1);
    crate::of_the_row(&mut driver, &row, key!("cam-menu-save-template"));
    driver.settle().expect("the template written");

    qymcad_harness::made_taller(&mut driver).expect("the block made taller in the CAD");
    let top = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("compare"), ends: RunEnds::Applied })
        .expect("the block brought in again");
    let up = height + qymcad_harness::TALLER;
    let top = qymcad_tool::Aim::Face(qymcad_math::Point3 { x: 3.0, y: 12.0, z: up });
    let apply = RunOn { aim: &top, command: code!("apply-template"), ends: RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, apply).expect("Apply template taken on the taller block");
    choose_the_template_of(&mut driver, row);
    enter(&mut driver);
    let made = feet(&driver);
    assert!(
        matches!(made.as_slice(), [_, two] if (two - up).abs() < 1e-6),
        "the roughing of the template does not go to the foot {up} under the top: {made:?}"
    );
    driver.quit();
}

/// The template of one step named by the row `first` chosen on the bar of "Apply template".
fn choose_the_template_of(driver: &mut Driver, first: String) {
    let name = Phrase::new(key!("cam-template-named")).with("first", Arg::Text(first)).with("count", Arg::count(1_u32));
    let name = driver.harness().say(&name);
    let template = driver.mode_named(&ModeKey::of(code!("template")), &name);
    let template = template.unwrap_or_else(|| panic!("the bar does not list the template `{name}`"));
    driver.set_mode(&template).expect("the template chosen");
    driver.settle().expect("the program comes to rest");
}

/// THE STARTING SET IS THERE BEFORE THE PERSON KEEPS ANY: with no library of their own the bar lists every built-in
/// template by its name; the facing with the contour laid on the lower face of a block set up makes its three
/// operations in one step - the facing to the top of the part, the contour with 0.3 mm left, the contour to size, both
/// down to the face picked.
#[test]
fn a_fresh_program_offers_the_starting_templates_and_lays_one_in_a_step() {
    let mut driver = crate::start("machining-templates-built-in");
    qymcad_harness::Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    assert!(crate::resource_files(&driver, ResourceKind::OpTemplate).is_empty(), "GUARD: no template of the person's");
    let under = qymcad_tool::Aim::Face(qymcad_math::Point3 { x: 20.0, y: 15.0, z: 0.0 });
    let apply = RunOn { aim: &under, command: code!("apply-template"), ends: RunEnds::InHand };
    // the lower face is clicked from below, where a person sees it
    let from_below = driver.looking_from(StandardView::Bottom, |driver| qymcad_harness::run_on(driver, apply));
    from_below.expect("Apply template taken on the lower face");
    let group = ModeKey::of(code!("template"));
    let names = [
        key!("cam-template-pocket-finish"),
        key!("cam-template-flats-outline"),
        key!("cam-template-thread-m6"),
        key!("cam-template-thread-m8"),
        key!("cam-template-face-contour"),
    ];
    let listed: Vec<_> = names.iter().map(|name| driver.mode_named(&group, &driver.say(*name))).collect();
    assert!(listed.iter().all(Option::is_some), "the bar does not list every starting template: {listed:?}");
    let chosen = listed.into_iter().flatten().next_back().expect("the facing with the contour");
    driver.set_mode(&chosen).expect("the template chosen");
    let steps = crate::undo_steps(&driver);
    enter(&mut driver);
    assert_eq!(crate::undo_steps(&driver), steps + 1, "laying the template is not one step");
    let kinds = crate::machining::cam_operations(&driver, |kind| Some(kind.clone()));
    let [OperationKind::Face(facing), OperationKind::Contour(rough), OperationKind::Contour(fine)] = kinds.as_slice()
    else {
        panic!("not a facing and two contours: {kinds:?}");
    };
    assert!(matches!(facing.to, qymcad_cam::FaceTo::TopOf(_)), "the facing does not go down to the top of the part");
    for contour in [rough, fine] {
        let level = contour.curves[0].plane.origin.z + contour.heights.bottom.offset.mm;
        assert!(level.abs() < 1e-6, "the contour stops at {level}, not at the face picked");
    }
    assert!((rough.stock_to_leave.mm - 0.3).abs() < 1e-9 && fine.stock_to_leave.mm.abs() < 1e-9, "the stock left");
    driver.quit();
}

/// A TEMPLATE IS RENAMED ON ITS CARD AND LISTED BY THE NEW NAME: a contour kept as a template, the window of the
/// libraries on its tab showing its one step with its cutter, a name typed and written; "Apply template" lists it by
/// that name and by the old one no more, and "Take for the operation" of the window chooses it on the bar.
#[test]
fn a_template_renamed_on_its_card_is_listed_by_the_new_name_and_taken_from_the_window() {
    let mut driver = crate::start("machining-templates-renamed");
    qymcad_harness::Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    let row = plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    crate::of_the_row(&mut driver, &row, key!("cam-menu-save-template"));
    driver.settle().expect("the template written");
    let old = Phrase::new(key!("cam-template-named")).with("first", Arg::Text(row)).with("count", Arg::count(1_u32));
    let old = driver.harness().say(&old);

    let top = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top());
    let apply = RunOn { aim: &top, command: code!("apply-template"), ends: RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, apply).expect("Apply template taken on the top");
    let group = ModeKey::of(code!("template"));
    assert!(driver.mode_named(&group, &old).is_some(), "GUARD: the template is not listed by its first name");

    crate::machining_library::open(&mut driver, key!("cam-lib-templates"));
    // the row of the plan behind the window shows the same words: the one in the window is clicked
    let window = driver.window(&driver.say(key!("cam-kits-title"))).expect("the window");
    let shown = driver.widgets(&old).into_iter().filter_map(|node| node.bounds);
    let row = shown.filter(|rect| window.contains_rect(*rect)).max_by(|a, b| a.top().total_cmp(&b.top()));
    driver.click(row.expect("the row of the template").center()).expect("the template picked in the table");
    driver.settle().expect("the program comes to rest");
    let takes = driver.say(key!("cam-template-takes-picked"));
    let nodes = &driver.harness().seen().nodes;
    let said = nodes.iter().filter_map(qymcad_harness::words_of).any(|words| words.contains(&takes));
    assert!(said, "the card does not say what its step is cut on");
    crate::machining_library::typed(&mut driver, key!("cam-lib-field-name"), "Outline of a tray");
    crate::machining_library::pressed(&mut driver, key!("cam-kit-save"));
    crate::machining_library::pressed(&mut driver, key!("cam-lib-take"));
    crate::windows::close_libraries(&mut driver);

    assert!(driver.mode_named(&group, &old).is_none(), "the template is still listed by its first name");
    let renamed = driver.mode_named(&group, "Outline of a tray").expect("listed by the name typed");
    let steps = crate::undo_steps(&driver);
    enter(&mut driver);
    assert_eq!(crate::undo_steps(&driver), steps + 1, "the template taken in the window is not the one laid");
    assert_eq!(laid(&driver).len(), 2, "one contour more, by {renamed:?}");
    driver.quit();
}

/// "APPLY TEMPLATE" WITH NO TEMPLATE CHOSEN SAYS SO AND ENTER LAYS NOTHING: the block on its setup with a contour,
/// the tool taken on its top - the bar asks for a template; Enter changes nothing and writes no step.
#[test]
fn apply_template_with_none_chosen_asks_for_one_and_enter_lays_nothing() {
    let mut driver = crate::start("machining-templates-none");
    qymcad_harness::Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    let before = cam_section(&driver);
    let top = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top());
    let apply = RunOn { aim: &top, command: code!("apply-template"), ends: RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, apply).expect("Apply template taken on the top");
    let asked = driver.say(key!("cam-template-none-chosen"));
    assert!(!driver.widgets(&asked).is_empty(), "the bar does not ask for a template");
    let steps = crate::undo_steps(&driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(crate::undo_steps(&driver), steps, "Enter with no template wrote a step");
    assert_eq!(cam_section(&driver), before, "Enter with no template changed the section");
    driver.quit();
}
