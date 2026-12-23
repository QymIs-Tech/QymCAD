//! TEMPLATES OF OPERATIONS, from the click: the row of a contour of one block kept as a template by "Save as template"
//! of its menu - a library of templates in the person's folder; "Apply template" taken on the top of a second block
//! set up on its own, the template chosen on its bar - its path drawn before Enter; Enter lays a contour of the same
//! values on the second block in its setup, as one step, which undo takes out and redo lays again alike.

use qymcad_cam::{ContourRecord, OperationKind};
use qymcad_harness::{Against, Driver, RunEnds, RunOn, plan_row_words};
use qymcad_home::ResourceKind;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{ModeKey, code};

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
    let name =
        Phrase::new(key!("cam-template-named")).with("first", Arg::Text(contour)).with("count", Arg::count(1_u32));
    let name = driver.harness().say(&name);
    let template = driver.mode_named(&ModeKey::of(code!("template")), &name);
    let template = template.unwrap_or_else(|| panic!("the bar does not list the template `{name}`"));
    driver.set_mode(&template).expect("the template chosen");
    driver.settle().expect("the program comes to rest");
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
