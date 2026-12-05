//! A BODY OF THE PART MOVED BY ITS GIZMO: on the block, a click on the body with nothing in hand, or "Move" taken and
//! the body clicked after it, lays the arrows and rings of a gizmo at the body - at the middle of its box, whatever face
//! was clicked; 10 typed along X
//! moves the block 10 along X, its volume kept, one step of undo; a move with every number at zero stands unrefused,
//! changes nothing and makes no step.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_tool::{Aim, FieldKey, code};

use crate::{body_measured, start};

/// The middle of the top of the block 40 x 30 x 10.
const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// How far a bound may stand from the one worked out, mm: the display mesh of a block has its corners exact.
const WITHIN: f64 = 1e-6;

/// How far a point taken by a click stands from the point aimed at, mm: the pointer stands on a pixel of the view,
/// 1.2e-5 mm off measured.
const CLICKED: f64 = 1e-3;

/// The middle of the block of the fixture, 40 x 30 x 10 from the origin.
const MIDDLE: Point3 = Point3 { x: 20.0, y: 15.0, z: 5.0 };

/// The middle of its front face.
const FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 5.0 };

/// How the body comes into the tool.
#[derive(Clone, Copy, Debug)]
enum Given {
    /// Clicked with nothing in hand, which takes the move.
    Before,
    /// Clicked with the tool in hand.
    After,
}

/// The block built and "Move" taken on its body as `given`, `along_x` typed and applied; the faults.
fn moved(given: Given, along_x: f64) -> Vec<String> {
    let mut driver = start(&format!("move-body-{given:?}-{along_x}"));
    Fixture::Block.build(&mut driver).expect("the block");
    let before = body_measured(&mut driver);
    let steps = crate::undo_steps(&driver);
    let tool = driver.tool("part", code!("gizmo-step")).expect("the move");
    match given {
        // a click on the body with nothing in hand takes the move itself, its gizmo at the middle of the body
        Given::Before => {
            driver.click_aim(&Aim::Face(TOP)).expect("the body clicked");
        }
        Given::After => {
            driver.take(&tool).expect("taken");
            driver.click_aim(&Aim::Face(TOP)).expect("the body clicked");
        }
    }
    driver.settle().expect("settled");
    let mut faults = Vec::new();
    let handles = driver.harness().held(|tool| tool.derived.handles.len()).unwrap_or(0);
    if handles == 0 {
        faults.push(format!("{given:?}: no gizmo at the body"));
    }
    // the gizmo stands at the middle of the block, whichever way it was taken
    let at = driver.harness().held(|tool| tool.state.memo.numbers()).unwrap_or_default();
    let near = |got: f64, want: f64| (got - want).abs() <= CLICKED;
    let stands = matches!(at.as_slice(), [x, y, z] if near(*x, MIDDLE.x) && near(*y, MIDDLE.y) && near(*z, MIDDLE.z));
    if !stands {
        faults.push(format!("{given:?}: the gizmo stands at {at:?}, not at the middle of the block {MIDDLE:?}"));
    }
    driver.type_field(&FieldKey::of(code!("move-x")), &format!("{along_x}")).expect("the shift typed");
    driver.settle().expect("settled");
    // a move of nothing is no fault: the tool stands unrefused, as any tool with nothing to apply
    let refused = driver.harness().held(|tool| matches!(tool.stage, qymcad_tool::Stage::Refused { .. }));
    if refused != Some(false) {
        faults.push(format!("{given:?} {along_x}: the tool stands refused before Enter: {refused:?}"));
    }
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let after = body_measured(&mut driver);
    let made = crate::undo_steps(&driver) - steps;
    let steps_want = usize::from(along_x.abs() > WITHIN);
    let was = before.bounds.centre();
    let now = after.bounds.centre();
    let shifted_right = if let Some(was) = was
        && let Some(now) = now
    {
        (now.x - was.x - along_x).abs() <= WITHIN && (now.y - was.y).abs() <= WITHIN
    } else {
        false
    };
    if !shifted_right {
        faults.push(format!("{given:?} {along_x}: the middle of the block from {was:?} to {now:?}"));
    }
    if (after.volume - before.volume).abs() > WITHIN * before.volume || made != steps_want {
        faults.push(format!("{given:?} {along_x}: volume {} -> {}, {made} steps of undo", before.volume, after.volume));
    }
    driver.quit();
    faults
}

#[test]
fn a_body_of_the_part_moves_by_its_gizmo_taken_before_or_after_it_is_picked_and_a_move_of_nothing_makes_no_step() {
    let mut faults = Vec::new();
    for given in [Given::Before, Given::After] {
        for along_x in [10.0, 0.0] {
            faults.extend(moved(given, along_x));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The middles of the boxes of the bodies of the document no node took in.
fn middles_standing(driver: &Driver) -> Vec<Point3> {
    driver
        .harness()
        .read(|read| {
            read.derived()
                .bodies()
                .values()
                .filter(|body| body.consumed_by.is_none())
                .filter_map(|body| body.built.mesh().bounds().centre())
                .collect()
        })
        .unwrap_or_default()
}

/// A COPY OF A BODY MOVED BY ITS GIZMO: on the block, "Move" taken on its body with "Create a copy" ticked and 50 typed
/// along X leaves the block where it was and a copy of it 50 along X - two bodies standing, one at the block's middle
/// and one 50 along X, of the same volume, one step of undo; the copy reopened by its row opens with "Create a copy"
/// ticked.
#[test]
fn a_copy_of_a_body_moved_by_its_gizmo_leaves_the_body_where_it_was() {
    let mut driver = start("move-body-copy");
    Fixture::Block.build(&mut driver).expect("the block");
    let before = body_measured(&mut driver);
    let standing = crate::bodies_standing(&driver);
    let steps = crate::undo_steps(&driver);
    let tool = driver.tool("part", code!("gizmo-step")).expect("the move");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the body clicked");
    let copy = qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code!("move-copy")), is: qymcad_tool::Lit::On };
    driver.set_switch(&copy).expect("a copy asked");
    driver.type_field(&FieldKey::of(code!("move-x")), "50").expect("the shift typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let mut faults = Vec::new();
    let now = crate::bodies_standing(&driver);
    if now != standing + 1 {
        faults.push(format!("{standing} bodies before, {now} after: the copy did not stand beside the block"));
    }
    let made = crate::undo_steps(&driver) - steps;
    if made != 1 {
        faults.push(format!("{made} steps of undo"));
    }
    let after = body_measured(&mut driver);
    if (after.volume - before.volume).abs() > WITHIN * before.volume {
        faults.push(format!("volume {} -> {}", before.volume, after.volume));
    }
    // the block where it was and the copy 50 along X: the middles of the bodies standing
    let middles = middles_standing(&driver);
    let was = before.bounds.centre();
    let at = |shift: f64| {
        was.is_some_and(|was| {
            middles.iter().any(|m| (m.x - was.x - shift).abs() <= WITHIN && (m.y - was.y).abs() <= WITHIN)
        })
    };
    if !at(0.0) || !at(50.0) {
        faults.push(format!("the block stood at {was:?}, the bodies stand at {middles:?}"));
    }
    let node = driver.last_node(Some(qymcad_doc::FeatureCode::Move)).expect("the move");
    driver.open_row(node).expect("reopened");
    driver.settle().expect("settled");
    let ticked = driver.harness().held(|tool| tool.state.lit(&copy.key));
    if ticked != Some(qymcad_tool::Lit::On) {
        faults.push(format!("reopened with the copy {ticked:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The middle of the block as the view holds it now.
fn middle_now(driver: &mut Driver) -> Option<Point3> {
    body_measured(driver).bounds.centre()
}

/// A BODY GOES WITH ITS GIZMO BEFORE ENTER, AS A PART IN AN ASSEMBLY DOES: on the block, "Move" taken on its body and
/// 10 typed along X - the block stands 10 along X at once, before Enter; Esc, until the tool is let go, puts it back
/// where it was with no step of undo; taken again, 10 typed and Enter, it stays there in one step. Reported behaviour: the gizmo moved and the body
/// stood still until Apply.
#[test]
fn a_body_goes_with_its_gizmo_before_enter_as_a_part_in_an_assembly_does() {
    let mut driver = start("move-body-live");
    Fixture::Block.build(&mut driver).expect("the block");
    let was = middle_now(&mut driver).expect("the middle of the block");
    let steps = crate::undo_steps(&driver);
    let tool = driver.tool("part", code!("gizmo-step")).expect("the move");
    let shifted = |driver: &mut Driver| {
        driver.click_aim(&Aim::Face(TOP)).expect("the body selected");
        driver.take(&tool).expect("taken");
        driver.settle().expect("settled");
        driver.type_field(&FieldKey::of(code!("move-x")), "10").expect("the shift typed");
        driver.settle().expect("settled");
    };
    let mut faults = Vec::new();
    let near =
        |a: Option<Point3>, x: f64| a.is_some_and(|a| (a.x - x).abs() <= WITHIN && (a.y - was.y).abs() <= WITHIN);
    shifted(&mut driver);
    let live = middle_now(&mut driver);
    if !near(live, was.x + 10.0) {
        faults.push(format!("before Enter the block stands at {live:?}, not 10 along X from {was:?}"));
    }
    // Esc leaves the field first, then lets the tool go, as in an assembly
    for _ in 0..2 {
        if driver.tool_in_hand().is_some() {
            driver.escape().expect("Esc");
        }
    }
    driver.settle().expect("settled");
    let back = middle_now(&mut driver);
    if !near(back, was.x) || crate::undo_steps(&driver) != steps {
        faults.push(format!("after Esc the block stands at {back:?}, {} steps of undo", crate::undo_steps(&driver)));
    }
    shifted(&mut driver);
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    driver.settle().expect("settled");
    let kept = middle_now(&mut driver);
    if !near(kept, was.x + 10.0) || crate::undo_steps(&driver) != steps + 1 {
        faults.push(format!("after Enter the block stands at {kept:?}, {} steps", crate::undo_steps(&driver) - steps));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SKETCH MOVES ON ITS PLANE FROM THE MENU OF ITS ROW, THE BLOCK ON IT FOLLOWING AT ENTER, AND ITS NUMBERS READ
/// WHERE IT STANDS: on the block, "Move (on its plane)" chosen from the menu of the row of its sketch, 10 typed along X -
/// before Enter the document stands at its revision, the block where it was and the origin of the sketch drawn 10 along
/// X; after Enter the block stands 10 along X in one step. Taken again, Move X reads 10; 15 typed and Enter - the block
/// stands 15 along X, not 25; taken again, 90 typed as the turn, the block turns about the sketch's origin in its plane:
/// 40 x 30 becomes 30 x 40, still on the table. Reported behaviour: while the sketch was dragged the operations built
/// on it rebuilt at every frame; the numbers of the move came back at zero at every take, and a number typed again
/// moved the sketch past where it stood.
#[test]
fn a_sketch_moves_on_its_plane_from_the_menu_of_its_row_its_block_following_at_enter_its_numbers_where_it_stands() {
    let mut driver = start("sketch-shift");
    Fixture::Block.build(&mut driver).expect("the block");
    let was = middle_now(&mut driver).expect("the middle of the block");
    let steps = crate::undo_steps(&driver);
    let tool = driver.tool("part", code!("sketch-shift")).expect("the move on its plane");
    let rev = |driver: &Driver| driver.harness().read(|read| read.state().rev);
    let sketch_x = |driver: &mut Driver| {
        let id = driver.harness().read(|read| read.doc().sketches().iter().next().map(|s| s.id)).flatten()?;
        let view = driver.view().ok()?;
        view.scene.sketches().iter().find(|s| s.sketch == id).map(|s| s.frame.origin.x)
    };
    let move_x = |driver: &Driver| {
        driver
            .harness()
            .held(|tool| tool.state.input(&FieldKey::of(code!("move-x"))).cloned())
            .flatten()
            .and_then(|input| if let qymcad_doc::ValueInput::Literal(x) = input { Some(x) } else { None })
    };
    let mut faults = Vec::new();
    let taken = driver.take_by(&tool, qymcad_tool::EntryDoor::RowMenu).expect("taken from the menu of the row");
    driver.settle().expect("settled");
    let handles = driver.harness().held(|tool| tool.derived.handles.len()).unwrap_or(0);
    if taken != qymcad_harness::DoorTaken::Taken || handles != 3 {
        faults.push(format!("the menu of the row: {taken:?}, {handles} handles"));
    }
    let rev_before = rev(&driver);
    let origin_before = sketch_x(&mut driver);
    driver.type_field(&FieldKey::of(code!("move-x")), "10").expect("the shift typed");
    driver.settle().expect("settled");
    let live = middle_now(&mut driver);
    if live.is_none_or(|at| (at.x - was.x).abs() > WITHIN) || rev(&driver) != rev_before {
        faults.push(format!(
            "before Enter the block stands at {live:?}, not where it was at {was:?}, or a step was laid"
        ));
    }
    let origin_live = sketch_x(&mut driver);
    let carried =
        origin_before.is_some_and(|before| origin_live.is_some_and(|live| (live - before - 10.0).abs() < WITHIN));
    if !carried {
        faults.push(format!(
            "before Enter the origin of the sketch is drawn at {origin_live:?}, not 10 from {origin_before:?}"
        ));
    }
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    driver.settle().expect("settled");
    let kept = middle_now(&mut driver);
    if kept.is_none_or(|at| (at.x - was.x - 10.0).abs() > WITHIN) || crate::undo_steps(&driver) != steps + 1 {
        faults.push(format!("after Enter the block stands at {kept:?}, {} steps", crate::undo_steps(&driver) - steps));
    }
    let _again = driver.take_by(&tool, qymcad_tool::EntryDoor::RowMenu).expect("taken again");
    driver.settle().expect("settled");
    if move_x(&driver).is_none_or(|x| (x - 10.0).abs() > WITHIN) {
        faults.push(format!("taken again, Move X reads {:?}, not 10", move_x(&driver)));
    }
    driver.type_field(&FieldKey::of(code!("move-x")), "15").expect("the shift typed again");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    driver.settle().expect("settled");
    let retyped = middle_now(&mut driver);
    if retyped.is_none_or(|at| (at.x - was.x - 15.0).abs() > WITHIN) {
        faults.push(format!("15 typed again, the block stands at {retyped:?}, not 15 along X from {was:?}"));
    }
    let _turn = driver.take_by(&tool, qymcad_tool::EntryDoor::RowMenu).expect("taken again");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("turn-z")), "90").expect("the turn typed");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    driver.settle().expect("settled");
    let turned = body_measured(&mut driver).bounds;
    let size = match turned {
        qymcad_math::Box3::Spanned(span) => Some(span.max - span.min),
        qymcad_math::Box3::Empty => None,
    };
    let stands =
        size.is_some_and(|s| (s.x - 30.0).abs() < 1e-3 && (s.y - 40.0).abs() < 1e-3 && (s.z - 10.0).abs() < 1e-3);
    if !stands {
        faults.push(format!("turned 90 the block spans {size:?}, not 30 x 40 x 10"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How far the box of a tool may stand from where it stood, points, frame to frame: still is still.
const BOX_STILL: f32 = 0.5;

/// THE GIZMO OF A BODY STANDS AT ITS MIDDLE, ITS BOX STILL WHILE ITS ARROW IS DRAGGED, AND A MOVE REOPENED STANDS ITS
/// GIZMO ON THE BODY: on the block, a click on its front and then on its top takes the gizmo at the middle of the block
/// (20, 15, 5) both times; its arrow along X dragged 40 points a frame at a time - the
/// button Apply of its box stands at one place on every frame of the drag; Enter, then the move reopened from its row -
/// the foot of the arrow along X stands at the middle of the block where it now stands, not at the origin of the part.
/// Reported behaviour: the box flew about while the arrow was dragged, and a move showed its gizmo at the origin while
/// the body stood 25 along X.
#[test]
fn the_gizmo_of_a_body_stands_at_its_middle_its_box_still_while_dragged_and_on_the_body_reopened() {
    let mut driver = start("move-box-still");
    Fixture::Block.build(&mut driver).expect("the block");
    // clicked on its front, then on its top: the gizmo stands at the middle of the block both times
    let mut faults = Vec::new();
    for face in [FRONT, TOP] {
        driver.escape().expect("let go");
        driver.click_aim(&Aim::Face(face)).expect("the block clicked");
        driver.settle().expect("settled");
        let at = driver.harness().held(|tool| tool.state.memo.numbers()).unwrap_or_default();
        let near = |got: f64, want: f64| (got - want).abs() <= CLICKED;
        if !matches!(at.as_slice(), [x, y, z] if near(*x, MIDDLE.x) && near(*y, MIDDLE.y) && near(*z, MIDDLE.z)) {
            faults.push(format!("clicked at {face:?}: the gizmo stands at {at:?}, not at {MIDDLE:?}"));
        }
    }
    let handles = crate::laid_handles(&mut driver).expect("GUARD: the gizmo is in hand");
    let x = crate::arrow_on_screen(&handles, "move-x-handle").expect("GUARD: the arrow along X is laid");
    let apply = driver.say(qymcad_phrase::key!("cmd-apply-enter"));
    let mut stood: Vec<Option<egui::Pos2>> = Vec::new();
    driver
        .drag_seen(&crate::along_arrow(x, 40.0), egui::Modifiers::NONE, |driver| {
            stood.push(driver.widget(&apply).and_then(|node| node.bounds).map(|rect| rect.min));
        })
        .expect("the arrow dragged");
    let first = stood.first().copied().flatten();
    let moved = stood.iter().any(|at| match (at, first) {
        (Some(at), Some(first)) => at.distance(first) > BOX_STILL,
        _ => true,
    });
    if first.is_none() || moved {
        faults.push(format!("the box stood at {stood:?} over the drag"));
    }
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    driver.settle().expect("settled");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::Move)).expect("a move made");
    driver.open_row(made).expect("the move reopened");
    driver.settle().expect("settled");
    let middle = middle_now(&mut driver).expect("the middle of the block");
    let foot = crate::laid_handles(&mut driver).and_then(|handles| crate::foot_on_screen(&handles, "move-x-handle"));
    let seen = driver.on_screen(middle);
    let near = |foot: qymcad_view::ScreenPoint, seen: egui::Pos2| {
        (foot.x - f64::from(seen.x)).abs() <= 2.0 && (foot.y - f64::from(seen.y)).abs() <= 2.0
    };
    let stands = if let Some(foot) = foot
        && let Some(seen) = seen
    {
        near(foot, seen)
    } else {
        false
    };
    if !stands {
        faults.push(format!("the gizmo of the move reopened at {foot:?}, the middle of the block on screen {seen:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A BODY GOES WITH ITS GIZMO WHILE ITS ARROW IS DRAGGED BY THE HAND, AS A PART IN AN ASSEMBLY DOES: on the block, a
/// click on its top takes the gizmo, and its arrow along X dragged 40 points a frame at a time - on every frame of the
/// drag the scene draws the block shifted along X by what the field Move X reads that frame, the arrow and the block
/// together. Reported behaviour: dragged 15 along Y, the gizmo went and the block stood where it was.
#[test]
fn a_body_goes_with_its_gizmo_while_its_arrow_is_dragged_by_the_hand() {
    let mut driver = start("move-body-dragged");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.click_aim(&Aim::Face(TOP)).expect("the block clicked");
    driver.settle().expect("settled");
    let body = driver
        .harness()
        .held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("body"))).first().copied())
        .flatten();
    let Some(qymcad_tool::SlotValue::Item(picked)) = body else { panic!("GUARD: the gizmo holds the block: {body:?}") };
    let drawn_x = |driver: &mut Driver| {
        let view = driver.view().ok()?;
        view.scene.items().iter().find(|item| item.item() == picked.item).map(|item| item.world().shift.x)
    };
    let at_rest = drawn_x(&mut driver).expect("GUARD: the block is drawn");
    let handles = crate::laid_handles(&mut driver).expect("GUARD: the gizmo is in hand");
    let x = crate::arrow_on_screen(&handles, "move-x-handle").expect("GUARD: the arrow along X is laid");
    let mut astray = Vec::new();
    let mut moved = false;
    driver
        .drag_seen(&crate::along_arrow(x, 40.0), egui::Modifiers::NONE, |driver| {
            // the number the gizmo holds this frame, as the scene is laid from it
            let typed = driver
                .harness()
                .held(|tool| tool.state.input(&FieldKey::of(code!("move-x"))).cloned())
                .flatten()
                .and_then(|input| if let qymcad_doc::ValueInput::Literal(x) = input { Some(x) } else { None });
            let drawn = drawn_x(driver);
            let Some(typed) = typed else { return astray.push("Move X reads no number".to_owned()) };
            let Some(drawn) = drawn else { return astray.push(format!("Move X {typed}, the block not drawn")) };
            moved = moved || typed.abs() > 0.5;
            if (drawn - at_rest - typed).abs() > 1e-3 {
                astray.push(format!("Move X {typed}, the block drawn {} along X", drawn - at_rest));
            }
        })
        .expect("the arrow dragged");
    driver.quit();
    assert!(moved && astray.is_empty(), "moved {moved}; {astray:#?}");
}
