//! What every command of a profile does alike: the wheel over its box, Esc, the keyboard taken into its first field.

use super::*;

/// THE WHEEL HOLDS THE BOX OF THE COMMAND STILL WHILE THE COMMAND IS OPEN, as the released view zoomed about the place
/// the box stood by (`zoom_anchor` with `cmd_spot`, the setting "while editing: the part stays"): the ring taken and
/// Enter, the box at the tip of the arrow of the length, a turn of the wheel far from it leaves the place of the length -
/// the arrow's foot, the released world tip of the command - where it stood on the screen, within 2 points; zoomed about
/// the pointer it would travel.
#[test]
fn the_wheel_holds_the_box_of_the_command_still_while_the_command_is_open() {
    let mut driver = plate_and_line("extrude-zoom-holds-box");
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    driver.enter().expect("Enter with the ring taken");
    driver.settle().expect("settled");
    // the foot itself, where the arrow is drawn from: the part of it that is hit starts 16 points along
    let tip = |driver: &mut Driver| {
        crate::laid_handles(driver)
            .and_then(|handles| crate::foot_on_screen(&handles, "length-arrow"))
            .map(qymcad_ui::pos_of)
    };
    let before = tip(&mut driver).expect("GUARD: the arrow of the length is laid");
    let corner = Point3 { x: 0.0, y: 0.0, z: 0.0 };
    let corner_before = driver.on_screen(corner).expect("the plate's corner is seen");
    let view = driver.view().expect("the view").clear;
    let far = egui::pos2(qymcad_math::single(view.min.x) + 80.0, qymcad_math::single(view.centre().y));
    driver.wheel(far, 3.0).expect("the wheel turned far from the box");
    driver.settle().expect("settled");
    let after = tip(&mut driver).expect("the arrow of the length is laid");
    let corner_after = driver.on_screen(corner).expect("the plate's corner is seen");
    driver.quit();
    assert!(
        corner_before.distance(corner_after) > 5.0,
        "GUARD: the wheel zoomed nothing: the corner at {corner_after:?}"
    );
    assert!(before.distance(after) <= 2.0, "the foot of the arrow went from {before:?} to {after:?}");
}

/// A COMMAND OF THE PART PUT DOWN BY ESC SAYS "CANCELLED", as the released command did (`msg-cancelled`): the plate's
/// ring taken and Enter, Esc until the extrusion is out of hand, the status line says it.
#[test]
fn a_command_of_the_part_put_down_by_esc_says_cancelled() {
    let mut driver = plate_and_line("extrude-cancelled");
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    driver.enter().expect("Enter with the ring taken");
    driver.settle().expect("settled");
    let before = driver.harness().told_count();
    for _ in 0..4 {
        if driver.tool_in_hand().is_none() {
            break;
        }
        driver.escape().expect("Esc");
        driver.settle().expect("settled");
    }
    let cancelled = words(&driver, key!("msg-cancelled"));
    let told: Vec<String> = driver.harness().words_since(before);
    let down = driver.tool_in_hand().is_none();
    driver.quit();
    assert!(down && told.contains(&cancelled), "out of hand {down}, told {told:?}");
}

/// The field of the tool in hand holding the keyboard, if one does.
fn keyboard(driver: &Driver) -> Option<String> {
    driver
        .harness()
        .held(|tool| match tool.keyboard {
            qymcad_tool::Keyboard::InField(field) => Some(field.as_str().to_owned()),
            qymcad_tool::Keyboard::Free => None,
        })
        .flatten()
}

/// A COMMAND OF THE PART TAKES THE KEYBOARD INTO ITS FIRST FIELD ONCE ITS BOX SHOWS, as the released command box took
/// the focus once with the value selected (`cmd.focus` set by `open`, `Focus::take` in `command_box`): the extrusion of
/// one contour opens with the keyboard in the length, a number typed at once stands instead of the value, the first Esc
/// gives the keyboard up and keeps the command; the extrusion of the plate laid flat for its contours owes nothing
/// after the view is given back (`enter_contour_pick` dropped the focus); a hole takes the keyboard into its diameter
/// only once the face clicked brings its box (`command_box` waits for the pick of a tool that sizes what is picked).
#[test]
fn a_command_of_the_part_takes_the_keyboard_into_its_first_field_once_its_box_shows() {
    let mut faults = Vec::new();
    let mut driver = block_with_circle_on_top("keyboard-first-field");
    let circle = *sketches(&driver).last().expect("the sketch on the top");
    driver.select_row(circle).expect("the sketch on the top selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    if keyboard(&driver).as_deref() != Some("length") {
        faults.push(format!("2.3.12: the extrusion of one contour opens with the keyboard in {:?}", keyboard(&driver)));
    }
    driver.type_text("7").expect("typed at once");
    if driver.field_text("length").as_deref() != Some("7") {
        faults.push(format!("2.3.12: 7 typed at once leaves the length {:?}", driver.field_text("length")));
    }
    driver.escape().expect("Esc");
    driver.settle().expect("settled");
    if keyboard(&driver).is_some() || driver.tool_in_hand() != Some(extrude.clone()) {
        faults.push(format!(
            "2.3.12: the first Esc leaves the keyboard in {:?}, in hand {:?}",
            keyboard(&driver),
            driver.tool_in_hand()
        ));
    }
    driver.put_down().expect("put down");
    let hole = driver.tool("part", code!("hole")).expect("the hole");
    driver.take(&hole).expect("the hole taken");
    driver.settle().expect("settled");
    let before = keyboard(&driver);
    driver.click_aim(&Aim::Face(Point3 { x: 32.0, y: 24.0, z: 10.0 })).expect("the top clicked");
    driver.settle().expect("settled");
    if before.is_some() || keyboard(&driver).as_deref() != Some("diameter") {
        faults
            .push(format!("5.2.80: the hole holds the keyboard in {before:?}, after the face {:?}", keyboard(&driver)));
    }
    driver.quit();
    let mut driver = plate_and_line("keyboard-plate");
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    driver.enter().expect("Enter with the ring taken");
    driver.settle().expect("settled");
    if flat(&driver) || keyboard(&driver).is_some() {
        faults.push(format!(
            "2.3.12: the plate given back, flat {}, keyboard in {:?}",
            flat(&driver),
            keyboard(&driver)
        ));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A COMMAND OF THE PART APPLIED SAYS WHAT IT MADE BY THE NAME OF ITS NODE: the plate's ring extruded at the factory
/// length, Enter says "Done: {name}" with the name the new node took in the step, as the released command said it
/// (`f-done-what`). Red before: the line said the kind of step alone ("Done: Extrusion").
#[test]
fn a_command_of_the_part_applied_says_what_it_made_by_the_name_of_its_node() {
    let mut driver = plate_and_line("extrude-done");
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    driver.enter().expect("Enter with the ring taken");
    driver.settle().expect("settled");
    let before = driver.harness().told_count();
    driver.enter().expect("Enter applies");
    driver.settle().expect("settled");
    let told: Vec<String> = driver.harness().words_since(before);
    let node = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion made");
    let name = driver.harness().read(|read| qymcad_doc::display_name(&read.doc(), node)).expect("the program runs");
    let done = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("f-done-what")).with("what", qymcad_phrase::Arg::from(name)));
    driver.quit();
    assert!(told.contains(&done), "told {told:?}, wanted {done:?}");
}

/// CTRL+ENTER LEAVES NO CONTEXT UNDER A COMMAND OF THE PART, as the released key did only with no Part command armed
/// (`exit_context` behind `part_tool().is_none()`): the extrusion in hand, Ctrl+Enter keeps the part worked in and the
/// tool in hand, the part of the assembly stepped into, its field let go by Esc so the key reaches the rows of keys.
/// Red before: the part was left under the command.
#[test]
fn ctrl_enter_leaves_no_context_under_a_command_of_the_part() {
    let mut driver = start("ctrl-enter-under-a-command");
    qymcad_harness::Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let part = driver
        .harness()
        .read(|read| read.doc().components().store().iter().find(|c| c.parent.is_some()).map(|c| c.id))
        .flatten()
        .expect("a part of the assembly");
    driver.open_row(AnyId::Component(part)).expect("the part is stepped into");
    let context = |driver: &Driver| driver.harness().read(|read| read.context().components().to_vec());
    let before = context(&driver);
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    // the first Esc gives the keyboard up from the field the take gave it to; the tool stays in hand
    driver.escape().expect("Esc");
    let kept = driver.tool_in_hand().is_some();
    driver.key_with(egui::Key::Enter, egui::Modifiers::COMMAND).expect("Ctrl+Enter");
    let after = context(&driver);
    let held = driver.tool_in_hand().is_some();
    driver.quit();
    assert!(kept, "the first Esc put the extrusion down");
    assert_eq!(after, before, "the context under the extrusion");
    assert!(held, "the extrusion was put down");
}

/// A COMMAND OF THE PART REOPENED SAYS IT EDITS A FEATURE, once, as the released reopen said at its end
/// (`msg-edit-feature`): the block's extrusion reopened by its row - the status line says the feature is being edited,
/// once, and not again while its box stands. Red before: the reopen said nothing.
#[test]
fn a_command_of_the_part_reopened_says_it_edits_a_feature() {
    let mut driver = start("part-reopen-said");
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    let node = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
    let before = driver.harness().told_count();
    driver.open_row(node).expect("the extrusion reopened");
    driver.settle().expect("settled");
    driver.calm_frames();
    // a value typed changes the box; the words are not said again
    driver.type_field(&qymcad_tool::FieldKey::of(code!("length")), "25").expect("the length typed");
    driver.settle().expect("settled");
    let told: Vec<String> = driver.harness().words_since(before);
    let wanted = driver.say(key!("msg-edit-feature"));
    driver.quit();
    assert_eq!(told.iter().filter(|words| **words == wanted).count(), 1, "said {told:?}, wanted {wanted:?} once");
}

/// A PRESS ON A HANDLE TAKES THE KEYBOARD FROM THE FIELD, as the released press on a handle stopped the text input
/// (`grab_handle`, "the field lets go of the keyboard"): the plate's ring taken and Enter, `12` typed into the length,
/// the arrow of the length dragged, `7` typed - the field of the length reads the length dragged, and still reads it
/// after the `7`.
#[test]
fn a_press_on_a_handle_takes_the_keyboard_from_the_field() {
    let mut driver = plate_and_line("extrude-handle-keyboard");
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    driver.enter().expect("Enter with the ring taken");
    driver.settle().expect("settled");
    let caption = words(&driver, key!("f-length"));
    let field =
        driver.field_at_geometry(&caption).and_then(|node| node.bounds).expect("GUARD: the field of the length");
    driver.click(field.center()).expect("the field of the length clicked");
    driver.replace_text("12").expect("12 typed");
    let arrow = crate::laid_handles(&mut driver)
        .and_then(|handles| crate::arrow_on_screen(&handles, "length-arrow"))
        .expect("GUARD: the arrow of the length is laid");
    driver.drag(&crate::along_arrow(arrow, 20.0)).expect("the arrow dragged");
    let dragged = driver.field_at_geometry(&caption).and_then(|node| node.value);
    driver.type_text("7").expect("7 typed");
    let typed = driver.field_at_geometry(&caption).and_then(|node| node.value);
    driver.quit();
    assert!(
        dragged.is_some() && dragged.as_deref() != Some("12") && typed == dragged,
        "the length read {dragged:?} after the drag and {typed:?} after 7"
    );
}
