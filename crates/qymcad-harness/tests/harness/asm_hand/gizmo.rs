//! The gizmo of a part dragged by hand in real frames: the handle under the pointer lit, the arrow taken over the ring,
//! the gizmo standing on its part and going with it as it is dragged, reading where it stands, and a drag of it
//! waiting for Enter while Esc takes it back.

use super::*;

/// THE HANDLE OF A FREEDOM UNDER THE POINTER IS LIT BEFORE ANYTHING IS DRAGGED, as the released view lit the handle of
/// a freedom of a joint under the pointer while nothing was dragged (`giz_handle`, "it shows what to grab"): the
/// second block of a slider clicked, the pointer resting on the middle of the arrow of its travel with no button down -
/// the picture of the window changes about the middle of that arrow, and goes back once the pointer leaves.
#[test]
fn the_handle_of_a_freedom_under_the_pointer_is_lit_before_anything_is_dragged() {
    use qymcad_tool::FieldKey;
    let mut driver = limited_slider("asm-freedom-hover");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("the program settles");
    let number = (1..=3u8)
        .find(|n| {
            let travel = FieldKey::new(&format!("joint-{n}-travel")).expect("a field");
            driver.harness().held(|tool| tool.shown_fields().iter().any(|f| f.key == travel)).unwrap_or(false)
        })
        .expect("GUARD: the gizmo shows the travel of the slider");
    let handles = crate::laid_handles(&mut driver).expect("GUARD: the gizmo is in hand");
    let arrow = crate::arrow_on_screen(&handles, &format!("joint-{number}-travel-handle"))
        .expect("GUARD: the arrow of the travel is laid");
    let middle = qymcad_ui::pos_of(arrow.from).lerp(qymcad_ui::pos_of(arrow.to), 0.5);
    // away: 120 points below the arrow, on empty view
    let away = middle + egui::vec2(0.0, 120.0);
    let mut shots = Vec::new();
    for at in [away, middle, away] {
        driver.rest_over(at);
        driver.settle().expect("settled");
        shots.push(driver.harness().window_picture().expect("a picture of the window").picture);
    }
    driver.quit();
    let lit = crate::sketch::changed_near(&crate::sketch::Shots { before: &shots[0], after: &shots[1] }, middle, 8.0);
    let back = crate::sketch::changed_near(&crate::sketch::Shots { before: &shots[0], after: &shots[2] }, middle, 8.0);
    assert!(
        lit >= 20 && back == 0,
        "about the middle of the arrow: {lit} pixels changed under the pointer, {back} after"
    );
}

/// AN ARROW IS TAKEN BEFORE A RING, as the released gizmo took the arrows of a body before its rings (`gizmo_hit`,
/// "the arrows first"): the second block clicked, a press on the rim of a ring where an arrow passes within reach but
/// farther than the rim, dragged on - the arrow is the one drawn dragged, no ring.
#[test]
fn a_press_where_an_arrow_and_a_ring_both_reach_drags_the_arrow() {
    use qymcad_pick::{HitLayout as _, HitShape};
    let mut driver = start("asm-arrow-before-ring");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("the program settles");
    let handles = crate::laid_handles(&mut driver).expect("GUARD: the gizmo is in hand");
    let shapes: Vec<&HitShape> = handles.elements().iter().map(|element| &element.shape).collect();
    let arrows: Vec<&HitShape> = shapes.iter().copied().filter(|shape| matches!(shape, HitShape::Segment(_))).collect();
    // a vertex of a rim 2 to 12 points off an arrow: inside the 13 points of a handle's reach, the rim nearer
    let press = shapes
        .iter()
        .filter_map(|shape| match shape {
            HitShape::Polyline(rim) => Some(rim),
            HitShape::Dot(_) | HitShape::Segment(_) | HitShape::Box(_) | HitShape::Label(_) => None,
        })
        .flatten()
        .copied()
        .find(|at| arrows.iter().any(|arrow| (2.0..=12.0).contains(&arrow.distance(*at))))
        .expect("GUARD: a rim passes near an arrow");
    let camera = driver.view().expect("the view").camera;
    let from = qymcad_ui::pos_of(press);
    let path = DragPath { from, to: from + egui::vec2(25.0, 25.0), button: Button::Primary, steps: Some(8) };
    let mut dragged: Vec<Drawn> = Vec::new();
    driver
        .drag_seen(&path, egui::Modifiers::NONE, |driver| {
            let lines =
                driver.harness().tool_handles(&camera).map(|handles| handle_lines(&handles)).unwrap_or_default();
            let rest = |line: &Drawn| if line.arrow { 2.5 } else { 1.3 };
            dragged.extend(lines.into_iter().filter(|line| (line.width - rest(line)).abs() > 1e-9));
        })
        .expect("the press dragged");
    driver.quit();
    let rings = dragged.iter().filter(|line| !line.arrow).count();
    assert!(!dragged.is_empty() && rings == 0, "drawn dragged at {press:?}: {dragged:?}");
}

/// THE GIZMO STAYS ON ITS PART AFTER A DRAG, its numbers back at the start, as the released gizmo stood while the part
/// stayed selected: the second block clicked and its arrow along X dragged 40, the gizmo is still in hand, its arrows
/// laid, and the part still selected. Reported behaviour: after a drag the gizmo vanished as if the selection was
/// dropped.
#[test]
fn the_gizmo_stays_on_its_part_after_a_drag() {
    let mut driver = start("asm-gizmo-stays");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("the program settles");
    let handles = crate::laid_handles(&mut driver).expect("GUARD: the gizmo is in hand");
    let x = crate::arrow_on_screen(&handles, "move-x-handle").expect("GUARD: the arrow along X is laid");
    driver.drag(&crate::along_arrow(x, 40.0)).expect("the arrow along X dragged");
    driver.settle().expect("the drag applied");
    let in_hand = driver.tool_in_hand().is_some();
    let laid = crate::laid_handles(&mut driver)
        .is_some_and(|handles| crate::arrow_on_screen(&handles, "move-x-handle").is_some());
    let selected = driver.harness().read(|read| !read.selection().is_empty()).unwrap_or_default();
    driver.quit();
    assert!(
        in_hand && laid && selected,
        "after the drag: a tool in hand {in_hand}, its arrows laid {laid}, the part selected {selected}"
    );
}

/// THE GIZMO OF A PART STANDS ON THE PART, its arrows and rings at the middle of what it shows: of two blocks in an
/// assembly, the second - built 60 along X from the zero of its part, 40 x 30 x 10 - clicked: its gizmo stands at
/// (80, 15, 5), not at the zero of the part. Reported behaviour: the gizmo of a part dragged stood elsewhere, away from
/// the part.
#[test]
fn the_gizmo_of_a_part_stands_on_the_part() {
    let mut driver = start("asm-gizmo-on-the-part");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("settled");
    let at = driver
        .harness()
        .held(|tool| tool.derived.handles.iter().find(|h| h.handle.as_str() == "move-x-handle").map(|h| h.at))
        .flatten();
    driver.quit();
    let want = Point3 { x: 80.0, y: 15.0, z: 5.0 };
    assert!(at.is_some_and(|at| at.distance(want) < 1e-6), "the gizmo stands at {at:?}, not at {want:?}");
}

/// A DRAG OF THE GIZMO LEAVES ITS NUMBER IN THE BOX UNTIL ENTER, AND ESC TAKES IT BACK: the second block clicked and
/// its arrow along X dragged - the number of X stays in the box, not 0; Esc puts the part back where it stood; dragged
/// again and Enter pressed, the part stands moved. Reported behaviour: the numbers fell back to zero when the handle
/// was let go, as if the step had applied.
#[test]
fn a_drag_of_the_gizmo_leaves_its_number_until_enter_and_esc_takes_it_back() {
    let mut driver = start("asm-gizmo-number-kept");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let second = *parts(&driver).get(1).expect("the second block");
    let start_at = origin(&driver, second).expect("GUARD: the second block is solved");
    let mut faults = Vec::new();
    let dragged = |driver: &mut Driver| {
        driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
        driver.settle().expect("settled");
        let handles = crate::laid_handles(driver).expect("GUARD: the gizmo is in hand");
        let x = crate::arrow_on_screen(&handles, "move-x-handle").expect("GUARD: the arrow along X is laid");
        driver.drag(&crate::along_arrow(x, 40.0)).expect("the arrow along X dragged");
        driver.settle().expect("settled");
    };
    dragged(&mut driver);
    let kept = driver.field_text("move-x").and_then(|text| text.trim().parse::<f64>().ok());
    if !kept.is_some_and(|x| x.abs() > 0.5) {
        faults.push(format!("the number of X after the drag is {kept:?}, not the step dragged"));
    }
    while driver.tool_in_hand().is_some() {
        driver.escape().expect("Esc");
    }
    driver.settle().expect("settled");
    let after_esc = origin(&driver, second).map_or(f64::INFINITY, |at| at.distance(start_at));
    if after_esc > 1e-6 {
        faults.push(format!("Esc left the part {after_esc} mm from where it stood"));
    }
    dragged(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let after_enter = origin(&driver, second).map_or(0.0, |at| at.distance(start_at));
    if after_enter < 0.5 {
        faults.push(format!("Enter moved the part {after_enter} mm"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PART PICKED IN THE TREE TAKES ITS GIZMO, as a click on its body in the view does: of two blocks in an assembly,
/// nothing in hand, the second part's row clicked - the gizmo is in hand on the part. Reported behaviour: a part or a
/// sub-assembly picked in the tree was selected, but no gizmo came up.
#[test]
fn a_part_picked_in_the_tree_takes_its_gizmo() {
    let mut driver = start("asm-gizmo-by-row");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.clear_selection().expect("nothing selected");
    driver.select_row(AnyId::Component(second)).expect("the second part's row clicked");
    driver.settle().expect("settled");
    let laid = crate::laid_handles(&mut driver)
        .is_some_and(|handles| crate::arrow_on_screen(&handles, "move-x-handle").is_some());
    // the first part's row clicked with the gizmo in hand: the gizmo goes over to it
    let first = *parts(&driver).first().expect("the first block");
    let row = driver.tree_row_of(AnyId::Component(first)).expect("the first part's row").center();
    driver.click(row).expect("the first part's row clicked");
    driver.settle().expect("settled");
    let at = driver
        .harness()
        .held(|tool| tool.derived.handles.iter().find(|h| h.handle.as_str() == "move-x-handle").map(|h| h.at))
        .flatten();
    driver.quit();
    assert!(laid, "no gizmo in hand after the part's row was clicked");
    let on_first = Point3 { x: 20.0, y: 15.0, z: 5.0 };
    assert!(at.is_some_and(|at| at.distance(on_first) < 1e-6), "the gizmo stands at {at:?}, not on the first part");
}

/// Where the arrow along X of the gizmo in hand stands, in the world.
fn x_arrow_at(driver: &Driver) -> Option<Point3> {
    driver
        .harness()
        .held(|tool| tool.derived.handles.iter().find(|h| h.handle.as_str() == "move-x-handle").map(|h| h.at))
        .flatten()
}

/// The number of a field of the gizmo in hand as it reads.
fn number_in(driver: &Driver, field: &str) -> Option<f64> {
    driver.field_text(field).and_then(|text| text.trim().parse::<f64>().ok())
}

/// One frame of a drag of the arrow along X: where the arrow stood and what "Move X" read.
#[derive(Debug)]
struct ArrowSeen {
    at: Point3,
    x: f64,
}

/// THE GIZMO GOES WITH ITS PART AS AN ARROW IS DRAGGED: the second block clicked, its arrow along X dragged 40 in eight
/// frames - in every frame the arrow stands as far along X from where the press found it as "Move X" reads from where
/// it read at the press, and the drag carried it more than half a millimetre. Reported behaviour: the part moved under
/// the dragged arrow while the arrows and rings stood where the press found them.
#[test]
fn the_gizmo_goes_with_its_part_as_an_arrow_is_dragged() {
    let mut driver = start("asm-gizmo-follows");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("settled");
    let start_at = x_arrow_at(&driver).expect("GUARD: the arrow along X stands");
    let start_x = number_in(&driver, "move-x").expect("GUARD: Move X reads a number");
    let handles = crate::laid_handles(&mut driver).expect("GUARD: the gizmo is in hand");
    let x = crate::arrow_on_screen(&handles, "move-x-handle").expect("GUARD: the arrow along X is laid");
    let mut seen: Vec<ArrowSeen> = Vec::new();
    driver
        .drag_seen(&crate::along_arrow(x, 40.0), egui::Modifiers::NONE, |driver| {
            if let Some(at) = x_arrow_at(driver)
                && let Some(x) = number_in(driver, "move-x")
            {
                seen.push(ArrowSeen { at, x });
            }
        })
        .expect("the arrow along X dragged");
    driver.quit();
    let astray: Vec<&ArrowSeen> =
        seen.iter().filter(|one| ((one.at.x - start_at.x) - (one.x - start_x)).abs() > 1e-6).collect();
    let carried = seen.iter().any(|one| (one.at.x - start_at.x).abs() > 0.5);
    assert!(
        !seen.is_empty() && astray.is_empty() && carried,
        "the arrow did not go with the part: {astray:?} of {} frames, carried {carried}",
        seen.len()
    );
}

/// THE GIZMO TAKEN AGAIN READS WHERE ITS PART STANDS: the second block clicked, "Move X" given 25 and "Turn Z" 30,
/// Enter - the gizmo stays on the part and its fields read 25 and 30, where the part now stands in the assembly, not
/// zeros. Reported behaviour: the gizmo of a moved part always opened with 0 in every field.
#[test]
fn the_gizmo_taken_again_reads_where_its_part_stands() {
    let mut driver = start("asm-gizmo-reads-where");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::of(qymcad_tool::code!("move-x")), "25").expect("Move X 25");
    driver.type_field(&qymcad_tool::FieldKey::of(qymcad_tool::code!("turn-z")), "30").expect("Turn Z 30");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("applied");
    let x = number_in(&driver, "move-x");
    let turn = number_in(&driver, "turn-z");
    driver.quit();
    let near = |read: Option<f64>, want: f64| read.is_some_and(|read| (read - want).abs() < 1e-6);
    assert!(near(x, 25.0) && near(turn, 30.0), "the gizmo taken again reads Move X {x:?}, Turn Z {turn:?}");
}

/// A DRAG OF A FREEDOM OF THE GIZMO WAITS FOR ENTER, AND ESC TAKES IT BACK, as the gizmo of a free part does: a
/// limited slider, its part clicked, the arrow of its travel dragged a little - no step yet and the drive as it was;
/// Esc - the drive as it was, no step; dragged again and Enter - one step, the drive changed.
#[test]
fn a_drag_of_a_freedom_of_the_gizmo_waits_for_enter_and_esc_takes_it_back() {
    use qymcad_doc::JointSlot;
    use qymcad_tool::FieldKey;
    let mut driver = limited_slider("asm-gizmo-joint-enter");
    let field = |code: String| FieldKey::new(&code).expect("a field");
    let take = |driver: &mut Driver| {
        driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
        driver.settle().expect("settled");
    };
    take(&mut driver);
    let number = (1..=3u8)
        .find(|n| {
            let travel = field(format!("joint-{n}-travel"));
            driver.harness().held(|tool| tool.shown_fields().iter().any(|f| f.key == travel)).unwrap_or(false)
        })
        .expect("GUARD: the gizmo shows the travel of the slider");
    let slot = JointSlot::at(number - 1).expect("a slot");
    let travel = field(format!("joint-{number}-travel"));
    let was = drive_held(&driver, slot);
    let steps = undo_steps(&driver);
    let drag = |driver: &mut Driver| {
        fill_freedoms(driver, &travel);
        let handles = crate::laid_handles(driver).expect("GUARD: the gizmo is in hand");
        let arrow = crate::arrow_on_screen(&handles, &format!("joint-{number}-travel-handle"))
            .expect("GUARD: the arrow of the travel is laid");
        driver.drag(&crate::along_arrow(arrow, 15.0)).expect("the arrow of the travel dragged");
        driver.settle().expect("settled");
    };
    let mut faults = Vec::new();
    drag(&mut driver);
    if undo_steps(&driver) != steps {
        faults.push("the drag made a step before Enter".to_owned());
    }
    while driver.tool_in_hand().is_some() {
        driver.escape().expect("Esc");
    }
    driver.settle().expect("settled");
    if drive_held(&driver, slot) != was || undo_steps(&driver) != steps {
        faults.push(format!("Esc left the drive {:?}, it was {was:?}", drive_held(&driver, slot)));
    }
    take(&mut driver);
    drag(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let after = drive_held(&driver, slot);
    let made = undo_steps(&driver) - steps;
    driver.quit();
    if made != 1 || after == was {
        faults.push(format!("Enter made {made} steps, the drive {after:?}, it was {was:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE HANDLES OF THE GIZMO STAY WHERE THE LAST NUMBER READ PUT THEM WHILE THE TEXT TYPED DOES NOT READ: the second
/// block picked, 40 typed for X - the arrow along X stands 40 along; then "40+", "1/0" and a name of nothing typed in
/// turn, the arrow stands where 40 put it, as a person mending a number sees the part keep its place. Reported
/// behaviour: an X dragged to 40 and "40+" typed, the handles jumped back to the part's own place.
#[test]
fn the_handles_of_the_gizmo_stay_while_the_number_typed_does_not_read() {
    let mut driver = start("gizmo-unreadable-number");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.clear_selection().expect("nothing selected");
    driver.select_row(AnyId::Component(second)).expect("the second part's row clicked");
    driver.settle().expect("settled");
    let x = qymcad_tool::FieldKey::new("move-x").expect("a key");
    driver.type_field(&x, "40").expect("40 typed");
    driver.settle().expect("settled");
    let at_forty = x_arrow_at(&driver);
    let mut faults = Vec::new();
    for text in ["40+", "1/0", "nosuchname"] {
        driver.type_field(&x, text).expect("typed");
        driver.settle().expect("settled");
        let at = x_arrow_at(&driver);
        if at != at_forty {
            faults.push(format!("{text:?}: the arrow stands at {at:?}, where 40 put it {at_forty:?}"));
        }
    }
    driver.quit();
    let moved = at_forty.is_some_and(|at| (at.x - 120.0).abs() < 1e-6);
    assert!(moved && faults.is_empty(), "40 typed put the arrow at {at_forty:?}; {faults:#?}");
}

/// Where the box of the gizmo in hand stands on the screen against its arrow along X: how far the field of X stands
/// from the foot of the arrow, in points; `None` while either is not on screen.
fn box_from_arrow(driver: &mut Driver) -> Option<f32> {
    let key = qymcad_tool::FieldKey::new("move-x").ok()?;
    let caption = driver.harness().held(|tool| tool.spec.field(&key).map(|spec| tool.derived.field_words(spec)))??;
    let caption = driver.harness().say(&caption);
    let field = driver.field_at_geometry(&caption).and_then(|node| node.bounds)?;
    let handles = crate::laid_handles(driver)?;
    let arrow = crate::arrow_on_screen(&handles, "move-x-handle")?;
    let foot = qymcad_ui::pos_of(arrow.from);
    Some(field.center().distance(foot))
}

/// THE BOX OF THE GIZMO STANDS BY ITS ARROWS, NOT IN THE CORNER OF THE VIEW: the second block picked, moved 25 along X
/// with Enter, and the move undone - in each the field of X stands within 200 points of the foot of the arrow along X
/// (measured 110, 110 and 78; in the corner it stands 350 to 393 away). Reported behaviour: the box of the gizmo went
/// to the top left corner of the view.
#[test]
fn the_box_of_the_gizmo_stands_by_its_arrows() {
    let mut faults = Vec::new();
    let mut driver = start("gizmo-box-by-the-block");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.clear_selection().expect("nothing selected");
    driver.select_row(AnyId::Component(second)).expect("the second part's row clicked");
    driver.settle().expect("settled");
    match box_from_arrow(&mut driver) {
        Some(apart) if apart < 200.0 => {}
        other => faults.push(format!("the block: the box stands {other:?} points from the arrow")),
    }
    let x = qymcad_tool::FieldKey::new("move-x").expect("a key");
    driver.type_field(&x, "25").expect("25 typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    match box_from_arrow(&mut driver) {
        Some(apart) if apart < 200.0 => {}
        other => faults.push(format!("moved 25 and Enter: the box stands {other:?} points from the arrow")),
    }
    driver.undo().expect("Ctrl+Z");
    driver.settle().expect("settled");
    match box_from_arrow(&mut driver) {
        Some(apart) if apart < 200.0 => {}
        other => faults.push(format!("the move undone: the box stands {other:?} points from the arrow")),
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How the part is selected before it is deleted.
#[derive(Clone, Copy, Debug)]
enum SelectedBy {
    /// A click on its top in the view.
    Click,
    /// A click on its row in the tree.
    Row,
}

/// A PART DELETED PUTS ITS GIZMO DOWN AND NO BOX OF IT STAYS: the gizmo stands on the component selected and on nothing
/// once it is deleted (`gizmo_component`): of two blocks in an assembly, the second block's part
/// selected by a click on its top or by its row, Delete, the question answered yes - the part is gone, no tool is in
/// hand and no field of the gizmo is drawn. Reported behaviour: a part deleted, the box of its gizmo hung in the top
/// left corner of the window.
#[test]
fn a_part_deleted_puts_its_gizmo_down_and_no_box_of_it_stays() {
    let mut faults = Vec::new();
    for by in [SelectedBy::Click, SelectedBy::Row] {
        let mut driver = start("asm-gizmo-of-a-part-deleted");
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        let doomed = driver
            .harness()
            .read(|read| {
                let doc = read.doc();
                doc.components().children(doc.root()).map(|c| c.id).last()
            })
            .flatten()
            .expect("a component under the root");
        match by {
            SelectedBy::Click => driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked"),
            SelectedBy::Row => driver.select_row(AnyId::Component(doomed)).expect("its row clicked"),
        }
        driver.settle().expect("settled");
        let caption = driver.say(key!("f-move-x"));
        let drawn = |driver: &Driver| driver.widgets(&caption).iter().any(|node| node.bounds.is_some());
        let before = driver.tool_in_hand().is_some() && drawn(&driver);
        driver.key(egui::Key::Delete).expect("Delete");
        driver.settle().expect("settled");
        driver.press(key!("confirm-yes")).expect("the question answered yes");
        driver.settle().expect("settled");
        driver.calm_frames();
        let gone = driver.harness().read(|read| !read.doc().holds(AnyId::Component(doomed))).unwrap_or(false);
        let in_hand = driver.tool_in_hand();
        let boxed = drawn(&driver);
        driver.quit();
        if !before {
            faults.push(format!("GUARD {by:?}: the gizmo and its box do not stand before the delete"));
        }
        if !gone || in_hand.is_some() || boxed {
            faults.push(format!("{by:?}: deleted {gone}, in hand {in_hand:?}, its box drawn {boxed}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE HANDLES OF THE GIZMO STAND AS LARGE AS THE SETTINGS ASK: the program started with the handles of each size of
/// the settings, the second block clicked - its arrow along X stands as long, 1.4 and 1.8 times as long on the screen.
/// Reported behaviour: the handles were hard to hit, and their size was nowhere to set.
#[test]
fn the_handles_of_the_gizmo_stand_as_large_as_the_settings_ask() {
    use qymcad_settings::{Choice as _, GizmoSize};
    let mut measured = Vec::new();
    for size in GizmoSize::ALL.iter().copied() {
        let mut driver = crate::start_with_settings(&format!("gizmo-size-{size:?}"), |settings| {
            settings.viewport.gizmo = size;
        });
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
        driver.settle().expect("settled");
        // the whole arrow, its foot to its tip: the part that is hit starts past a gap off its foot
        let handles = crate::laid_handles(&mut driver);
        let foot = handles.as_ref().and_then(|handles| crate::foot_on_screen(handles, "move-x-handle"));
        let tip = handles.as_ref().and_then(|handles| crate::arrow_on_screen(handles, "move-x-handle")).map(|a| a.to);
        measured.push(Measured { size, length: foot.and_then(|foot| tip.map(|tip| foot.distance(tip))) });
        driver.quit();
    }
    let small = measured.iter().find(|one| one.size == GizmoSize::Small).and_then(|one| one.length);
    let Some(small) = small else { panic!("GUARD: the arrow along X laid small") };
    // each size against the small one: as long, two fifths longer, four fifths longer
    let off: Vec<String> = measured
        .iter()
        .filter(|one| {
            let wanted = match one.size {
                GizmoSize::Small => 1.0,
                GizmoSize::Medium => 1.4,
                GizmoSize::Large => 1.8,
            };
            one.length.is_none_or(|length| (length / small - wanted).abs() > 0.02)
        })
        .map(|one| format!("{:?}: {:?} points", one.size, one.length))
        .collect();
    assert!(off.is_empty(), "the arrow along X, small {small} points: {off:?}");
}

/// The arrow along X measured at one size of the handles.
struct Measured {
    size: qymcad_settings::GizmoSize,
    length: Option<f64>,
}

/// THE NUMBERS OF THE GIZMO ARE CAPTIONED IN THE COLOURS OF THEIR AXES: the second block clicked, its gizmo's box shows
/// the moves and the turns along and about X, Y and Z - the caption of each is drawn in the colour the scheme gives
/// its axis, as its arrow and its ring are: pixels of the caption stand within a step of that colour. Reported
/// behaviour: the captions of the box were all one grey, nothing telling which way the number typed went.
#[test]
fn the_numbers_of_the_gizmo_are_captioned_in_the_colours_of_their_axes() {
    use qymcad_doc::Axis3;
    let mut driver = start("asm-gizmo-captions");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("settled");
    let shot = driver.harness().window_picture().expect("a picture of the window").picture;
    let fields = [
        AxisField { field: "move-x", axis: Axis3::X },
        AxisField { field: "move-y", axis: Axis3::Y },
        AxisField { field: "move-z", axis: Axis3::Z },
        AxisField { field: "turn-x", axis: Axis3::X },
        AxisField { field: "turn-y", axis: Axis3::Y },
        AxisField { field: "turn-z", axis: Axis3::Z },
    ];
    let mut faults = Vec::new();
    for AxisField { field, axis } in fields {
        let Some(want) = driver
            .harness()
            .palette()
            .map(|palette| qymcad_raster::role_colour(qymcad_raster::OverlayRole::of_axis(axis), palette))
        else {
            faults.push("no palette".to_owned());
            break;
        };
        let key = qymcad_tool::FieldKey::new(field).expect("a key");
        let phrase = driver
            .harness()
            .held(|tool| tool.shown_fields().iter().find(|f| f.key == key).map(|f| tool.derived.field_words(f)))
            .flatten();
        let Some(phrase) = phrase else {
            faults.push(format!("{field}: not shown"));
            continue;
        };
        let words = driver.harness().say(&phrase);
        let Some(rect) = driver.widgets(&words).into_iter().find_map(|node| node.bounds) else {
            faults.push(format!("{field}: no caption {words:?} on the screen"));
            continue;
        };
        let Some(cells) = PixelSpan::of(rect) else {
            faults.push(format!("{field}: its caption stands off the picture at {rect:?}"));
            continue;
        };
        let mut tinted = 0u32;
        for row in cells.top..cells.bottom {
            for column in cells.left..cells.right {
                let Some(pixel) = shot.at(qymcad_raster::PixelAt { column, row }) else { continue };
                let near = |got: u8, wanted: u8| (i32::from(got) - i32::from(wanted)).abs() <= 40;
                tinted += u32::from(near(pixel.r, want.r) && near(pixel.g, want.g) && near(pixel.b, want.b));
            }
        }
        if tinted < 5 {
            faults.push(format!("{field} ({words}): {tinted} pixels near {want:?}"));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A number of the gizmo and the axis it goes along or turns about.
struct AxisField {
    field: &'static str,
    axis: qymcad_doc::Axis3,
}

/// The pixels a rectangle of the screen covers, edge to edge.
struct PixelSpan {
    top: u32,
    bottom: u32,
    left: u32,
    right: u32,
}

impl PixelSpan {
    /// The pixels `rect` covers; `None` where an edge stands off the picture.
    fn of(rect: egui::Rect) -> Option<PixelSpan> {
        let edge = |v: f32| {
            qymcad_value::grid_cell(f64::from(v), qymcad_value::CellSide::UNIT).and_then(|n| u32::try_from(n).ok())
        };
        Some(PixelSpan {
            top: edge(rect.top())?,
            bottom: edge(rect.bottom())?,
            left: edge(rect.left())?,
            right: edge(rect.right())?,
        })
    }
}
