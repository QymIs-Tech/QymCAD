//! Mechanisms moved by hand in real frames: a chain of parts dragged by its middle part follows the hand on every frame
//! of the drag, the assembly solved in each frame as the released window solved it (`joint_console_settle`), the drag
//! one step of undo; a slider with no limits played from its reopened joint runs the length of
//! its part there and back, and its stop puts everything back as it stood. The gizmo of a part is drawn in the colours
//! of its axes; a drive typed at the gizmo of a limited joint past a limit is refused, a drag of it stops there.

use qymcad_doc::{AnyId, ComponentRec, Id};
use qymcad_harness::{Button, DragPath, Driver, Fixture, SCREEN};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_tool::{Aim, Lit, SwitchKey, code};

use crate::assembly::{FIRST_RIGHT, SECOND_FRONT, SECOND_RIGHT, SECOND_TOP, THIRD_FRONT, parts};
use crate::start;
use crate::{
    asm_rules::{joint, reopen_joint, row_in_panel, said_on_row, solved},
    undo_steps,
};

mod gizmo;

/// The origin of a part where the last solve left it.
pub(crate) fn origin(driver: &Driver, part: Id<ComponentRec>) -> Option<Point3> {
    solved(driver, part).map(|placement| placement.point(Point3::ORIGIN))
}

/// Whether the data drawn is the solve of the revision shown: no frame draws a solve a step behind the hand.
fn drawn_is_shown(driver: &Driver) -> bool {
    driver.harness().read(|read| read.derived().for_doc() == Some(read.state().rev)).unwrap_or(false)
}

#[test]
fn a_chain_of_parts_dragged_by_its_middle_follows_the_hand_on_every_frame_in_one_step() {
    let mut driver = start("asm-chain-drag");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let all = parts(&driver);
    let (second, third) = (all[1], all[2]);
    // the first block grounded by its joint, a slider along X to the second, a slider along Y from it to the third
    joint(&mut driver, code!("slider"), [FIRST_RIGHT, SECOND_RIGHT], &[code!("as-built")]);
    joint(&mut driver, code!("slider"), [SECOND_FRONT, THIRD_FRONT], &[code!("as-built")]);
    driver.settle().expect("the program settles");
    let offset = |driver: &Driver| match (origin(driver, second), origin(driver, third)) {
        (Some(b), Some(c)) => Some(c.x - b.x),
        _ => None,
    };
    let held = offset(&driver).expect("both parts are solved");
    let was = origin(&driver, second).expect("the second part is solved");
    let before = undo_steps(&driver);
    let from = driver.aim(&Aim::Face(SECOND_TOP)).expect("the second block is on screen");
    let to = egui::pos2((from.x + 120.0).min(SCREEN.width - 400.0), from.y);
    let mut faults: Vec<String> = Vec::new();
    let mut frame = 0;
    let mut went_by_frame: Vec<f64> = Vec::new();
    driver
        .drag_seen(&DragPath { from, to, button: Button::Primary, steps: Some(12) }, egui::Modifiers::SHIFT, |driver| {
            frame += 1;
            went_by_frame.push(origin(driver, second).map_or(0.0, |now| (now.x - was.x).abs()));
            if !drawn_is_shown(driver) {
                faults.push(format!("frame {frame}: the solve drawn is behind the revision shown"));
            }
            if let Some(now) = offset(driver)
                && (now - held).abs() > 1e-3
            {
                faults.push(format!("frame {frame}: the third part lags {:.3} mm behind the second", now - held));
            }
        })
        .expect("the drag");
    // the mechanism moves while the button is held, each frame solved in that frame, not only once it is let go
    let held_frames = &went_by_frame[..went_by_frame.len().saturating_sub(1)];
    if !held_frames.iter().any(|went| *went > 1.0) {
        faults.push(format!("the second part stood still while dragged: {held_frames:.3?} mm by frame"));
    }
    let went = origin(&driver, second).map_or(0.0, |now| (now.x - was.x).abs());
    if went < 1.0 {
        let told: Vec<String> = driver.harness().told().into_iter().rev().take(3).map(|told| told.words).collect();
        faults.push(format!("the second part was dragged and moved {went:.3} mm; told {told:?}"));
    }
    if offset(&driver).is_none_or(|now| (now - held).abs() > 1e-3) {
        faults
            .push(format!("let go, the third part stands {:?} off the second", offset(&driver).map(|now| now - held)));
    }
    if undo_steps(&driver) != before + 1 {
        faults.push(format!("the drag made {} steps of undo", undo_steps(&driver) - before));
    }
    driver.quit();
    assert!(faults.is_empty(), "a chain dragged by hand: {faults:#?}");
}

#[test]
fn a_slider_with_no_limits_plays_the_length_of_its_part_and_its_stop_puts_it_back() {
    let mut driver = start("asm-play");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let second = parts(&driver)[1];
    joint(&mut driver, code!("slider"), [FIRST_RIGHT, SECOND_RIGHT], &[code!("as-built")]);
    driver.settle().expect("the program settles");
    let key = driver.harness().read(|read| read.state().doc.authored_key()).expect("the document");
    let was = origin(&driver, second).expect("the second part is solved");
    let id = driver.harness().read(|read| read.doc().joints().iter().map(|j| j.id).next()).flatten().expect("a joint");
    let row = row_in_panel(&driver, AnyId::Joint(id)).expect("the joint has its row");
    // a double click, as the released row opened its joint for editing (`PropsAsk::EditJoint`)
    driver.double_click(row).expect("the row reopens the joint");
    driver.settle().expect("the program settles");
    let mut faults: Vec<String> = Vec::new();
    let play = driver.say(key!("j-anim-offset"));
    if let Err(error) = driver.press_words(&play) {
        driver.quit();
        panic!("the reopened slider offers {play:?}: {error}");
    }
    let mut seen: Vec<f64> = Vec::new();
    // a pass takes two seconds: five seconds of frames run there and back
    driver.frames_seen(300, |driver| {
        if let Some(now) = origin(driver, second) {
            seen.push(now.x - was.x);
        }
    });
    let low = seen.iter().copied().fold(f64::INFINITY, f64::min);
    let high = seen.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // the block is 40 along the travel: a slider with no limits runs the length of its part
    if ((high - low) - 40.0).abs() > 1.0 {
        faults.push(format!("the play ran {:.3} mm, the part is 40 long", high - low));
    }
    let turns = seen.windows(3).filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0).count();
    if turns == 0 {
        faults.push("the play never turned back at the end of its range".to_owned());
    }
    let jump = seen.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    if jump > 5.0 {
        faults.push(format!("the play leaps {jump:.3} mm in one frame"));
    }
    let stop = driver.say(key!("j-anim-stop"));
    driver.press_words(&stop).expect("the stop");
    driver.escape().expect("Esc");
    driver.settle().expect("the program settles");
    driver.put_down().expect("the joint is put down");
    driver.settle().expect("the program settles");
    if driver.harness().read(|read| read.state().doc.authored_key()) != Some(key) {
        faults.push("watching a play changed the document".to_owned());
    }
    if origin(&driver, second).is_none_or(|now| now.distance(was) > 1e-6) {
        faults.push(format!("the stop leaves the part at {:?}, it stood at {was:?}", origin(&driver, second)));
    }
    driver.quit();
    assert!(faults.is_empty(), "a mechanism played: {faults:#?}");
}

#[test]
fn a_component_stepped_into_is_drawn_as_it_is_not_lit() {
    let mut driver = start("asm-stepped-in");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let looks = |driver: &mut Driver| {
        let view = driver.view().expect("the view");
        view.scene.items().iter().map(|item| (item.owner(), item.look())).collect::<Vec<_>>()
    };
    let at_top = looks(&mut driver);
    let mut faults: Vec<String> = Vec::new();
    for part in parts(&driver) {
        driver.open_row(AnyId::Component(part)).expect("the part is stepped into");
        driver.settle().expect("the program settles");
        for (owner, look) in looks(&mut driver) {
            if look.paint != qymcad_scene::Paint::Plain {
                faults.push(format!("stepped into {part:?}, the body of {owner:?} is drawn lit"));
            }
            if owner == part
                && let Some((_, top)) = at_top.iter().find(|(o, _)| *o == owner)
                && top.tint != look.tint
            {
                faults.push(format!("stepped into {part:?}, its body changes colour"));
            }
        }
        driver.finish_open().expect("back to the assembly");
        driver.settle().expect("the program settles");
    }
    driver.quit();
    assert!(faults.is_empty(), "stepping in: {faults:#?}");
}

/// The lines of the handles of the tool in hand as drawn: the colour and the width of each, in the order drawn.
fn handle_lines(handles: &qymcad_viewport::ToolHandles) -> Vec<Drawn> {
    use qymcad_raster::{DrawLayout as _, Overlay};
    handles
        .marks()
        .into_iter()
        .filter_map(|mark| {
            let Overlay::ScreenLines { points, role, stroke } = mark else { return None };
            Some(Drawn { role, width: stroke.width, arrow: points.len() == 2 })
        })
        .collect()
}

/// A line of a handle as drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drawn {
    role: qymcad_raster::OverlayRole,
    width: f64,
    /// An arrow's stem; a ring otherwise.
    arrow: bool,
}

/// THE GIZMO OF A PART IS DRAWN IN THE COLOURS OF ITS AXES, THE ARROW DRAGGED THICKER, as the released gizmo
/// (`gizmo_at`): each arrow and ring in the colour of its axis (`pal.axis(0..2)`), an arrow 2.5 points wide and 4 while
/// dragged, a ring 1.3 points. Reported behaviour: every arrow and ring of the gizmo was drawn in the one colour of a
/// handle on a face, and the arrow dragged as thin as the others.
#[test]
fn the_gizmo_of_a_part_is_drawn_in_the_colours_of_its_axes_and_the_arrow_dragged_thicker() {
    use qymcad_raster::OverlayRole;
    let mut driver = start("asm-gizmo-look");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("the program settles");
    let handles = crate::laid_handles(&mut driver).expect("GUARD: the gizmo is in hand");
    let at_rest = handle_lines(&handles);
    let mut faults: Vec<String> = Vec::new();
    for role in [OverlayRole::AxisX, OverlayRole::AxisY, OverlayRole::AxisZ] {
        let arrows = at_rest.iter().filter(|line| line.role == role && line.arrow).count();
        let rings = at_rest.iter().filter(|line| line.role == role && !line.arrow).count();
        if arrows != 1 || rings != 1 {
            faults.push(format!("{role:?}: {arrows} arrows and {rings} rings, one of each wanted"));
        }
    }
    let wide = |line: &Drawn, points: f64| (line.width - points).abs() > 1e-9;
    if at_rest.iter().any(|line| (line.arrow && wide(line, 2.5)) || (!line.arrow && wide(line, 1.3))) {
        faults.push(format!("at rest an arrow is 2.5 points and a ring 1.3: {at_rest:?}"));
    }
    let x = crate::arrow_on_screen(&handles, "move-x-handle").expect("GUARD: the arrow along X is laid");
    let camera = driver.view().expect("the view").camera;
    let mut widest: f64 = 0.0;
    driver
        .drag_seen(&crate::along_arrow(x, 40.0), egui::Modifiers::NONE, |driver| {
            let lines =
                driver.harness().tool_handles(&camera).map(|handles| handle_lines(&handles)).unwrap_or_default();
            for line in lines.iter().filter(|line| line.role == OverlayRole::AxisX && line.arrow) {
                widest = widest.max(line.width);
            }
        })
        .expect("the arrow along X dragged");
    if (widest - 4.0).abs() > 1e-9 {
        faults.push(format!("the arrow along X dragged is drawn {widest} points wide, 4 wanted"));
    }
    driver.quit();
    assert!(faults.is_empty(), "the gizmo of a part: {faults:#?}");
}

/// Every freedom field of the gizmo but `kept` that holds nothing typed `0`.
fn fill_freedoms(driver: &mut Driver, kept: &qymcad_tool::FieldKey) {
    let empty: Vec<qymcad_tool::FieldKey> = driver
        .harness()
        .held(|tool| {
            let fields = tool.shown_fields().into_iter().map(|spec| spec.key.clone());
            fields.filter(|key| key != kept && tool.state.input(key).is_none()).collect()
        })
        .unwrap_or_default();
    for field in empty {
        driver.type_field(&field, "0").expect("a freedom given its rest");
    }
}

/// The drive of the travel of the first joint, as the document holds it.
pub(crate) fn drive_held(driver: &Driver, slot: qymcad_doc::JointSlot) -> Option<qymcad_doc::ValueInput> {
    driver
        .harness()
        .read(|read| {
            let joint = read.doc().joints().iter().next()?;
            joint.slots.get(slot).drive.as_ref().map(|value| value.input().clone())
        })
        .flatten()
}

/// Two blocks of an assembly joined by a slider held as built, every limit of it set from -10 to 10 and the tool put
/// down.
pub(crate) fn limited_slider(name: &str) -> Driver {
    use qymcad_harness::{End, ToolUse};
    use qymcad_tool::{ChoiceKey, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey};
    let mut driver = start(name);
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let using = ToolUse {
        modes: vec![ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(code!("slider")) }],
        switches: vec![SwitchIs { key: SwitchKey::of(code!("as-built")), is: Lit::On }],
        end: End::InHand,
        ..ToolUse::of(
            crate::asm_rules::tool(&driver, code!("joint")),
            vec![Aim::Face(FIRST_RIGHT), Aim::Face(SECOND_RIGHT)],
            Vec::new(),
        )
    };
    driver.use_tool(&using).expect("the slider is laid");
    limit_every_freedom(&mut driver);
    driver
}

/// The switch of the lock of a freedom and its words.
struct LockOf {
    key: qymcad_tool::Code,
    words: qymcad_phrase::Key,
}

/// THE LOCK OF A FREEDOM IS A GLYPH THAT STAYS PRESSED, as the released lock of a degree (closed `ph::LOCK` while the
/// value is set and held, open `ph::LOCK_OPEN` while free, its words under the pointer by its state): the slider
/// reopened by a double click on its row, the lock of its travel is a button named by its words, not a tick
/// box; pressed, it turns, and its words under the pointer are those of its new state.
#[test]
fn the_lock_of_a_freedom_is_a_glyph_that_stays_pressed_and_says_its_state() {
    let mut driver = limited_slider("asm-lock-glyph");
    let joint = driver.harness().read(|read| read.doc().joints().iter().map(|j| j.id).next()).flatten();
    let row = joint.and_then(|joint| row_in_panel(&driver, AnyId::Joint(joint))).expect("the slider has its row");
    driver.double_click(row).expect("the slider reopened");
    driver.settle().expect("the program settles");
    // the lock of the freedom the slider shows: the travel, whichever place among the three it takes
    let locks = [
        LockOf { key: code!("lock1"), words: key!("j-lock-first") },
        LockOf { key: code!("lock2"), words: key!("j-lock-second") },
        LockOf { key: code!("lock3"), words: key!("j-lock-third") },
    ];
    let shown = locks.iter().find(|lock| driver.widget(&driver.say(lock.words)).is_some());
    let Some(shown) = shown else {
        driver.quit();
        panic!("the reopened slider shows no lock of a freedom");
    };
    let lock = SwitchKey::of(shown.key.clone());
    let words = driver.say(shown.words);
    let mut faults = Vec::new();
    match driver.widget(&words) {
        Some(node) if node.role == "Button" => {
            let was = driver.harness().held(|tool| tool.lit(&lock));
            let at = node.bounds.expect("the lock is on screen").center();
            driver.click(at).expect("the lock pressed");
            driver.settle().expect("the program settles");
            let now = driver.harness().held(|tool| tool.lit(&lock));
            if now == was {
                faults.push(format!("the lock pressed stays {now:?}"));
            }
            // pressed on, the box shows the value the lock holds and the lock may stand elsewhere; the toolkit hides a
            // tip after a press until the pointer moves: off the lock, then onto where it stands now
            let now_at = driver.widget(&words).and_then(|node| node.bounds).map_or(at, |rect| rect.center());
            driver.rest_over(now_at + egui::vec2(0.0, 40.0));
            driver.rest_over(now_at);
            driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
            let tip = match now {
                Some(Lit::On) => driver.say(key!("j-value-set")),
                Some(Lit::Off) | None => driver.say(key!("j-value-free")),
            };
            if driver.widget(&tip).is_none() {
                faults.push(format!("the lock {now:?} does not say {tip:?} under the pointer"));
            }
        }
        other => faults.push(format!("the lock {words:?} is not a glyph button: {other:?}")),
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE STOPS OF A JOINT ARE ONE MENU ON ITS ROW, AND AN ENTRY DRIVES IT THERE, as the released row offered them (a
/// button with the stop arrows, `jp-apply-limit` under the pointer; an entry per stop of a freedom with a limit): the
/// menu opened, "to the upper stop" picked, the freedom driven to its upper limit, 10.
#[test]
fn the_stops_of_a_joint_are_one_menu_on_its_row_and_an_entry_drives_it_there() {
    let mut driver = limited_slider("asm-stop-menu");
    let joint = driver.harness().read(|read| read.doc().joints().iter().map(|j| j.id).next()).flatten();
    let joint = joint.expect("GUARD: the slider is made");
    let row = row_in_panel(&driver, AnyId::Joint(joint)).expect("the slider has its row");
    let glyph = egui_phosphor::regular::ARROWS_IN_LINE_HORIZONTAL;
    let button = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.label.as_deref() == Some(glyph))
        .filter_map(|node| node.bounds)
        .find(|rect| (rect.center().y - row.y).abs() < 4.0);
    let Some(button) = button else {
        driver.quit();
        panic!("the row of the slider has no button of its stops");
    };
    driver.click(button.center()).expect("the menu of the stops opened");
    driver.settle().expect("the program settles");
    let upper = driver.say(key!("jp-limit-upper"));
    let entry = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.label.as_deref().is_some_and(|label| label.contains(&upper)))
        .find_map(|node| node.bounds);
    let Some(entry) = entry else {
        driver.quit();
        panic!("the menu of the stops has no entry {upper:?}");
    };
    driver.click(entry.center()).expect("the upper stop picked");
    driver.settle().expect("the program settles");
    let held: Vec<qymcad_doc::ValueInput> = driver
        .harness()
        .read(|read| {
            let record = read.doc().joint(joint)?;
            Some(
                qymcad_doc::JointSlot::ALL
                    .into_iter()
                    .filter_map(|slot| record.slots.get(slot).drive.as_ref().map(|value| value.input().clone()))
                    .collect(),
            )
        })
        .flatten()
        .unwrap_or_default();
    let at_ten = driver
        .harness()
        .read(|read| {
            let record = read.doc().joint(joint)?;
            Some(qymcad_doc::JointSlot::ALL.into_iter().any(|slot| {
                record.slots.get(slot).drive.as_ref().map(qymcad_doc::Value::input)
                    == Some(&qymcad_doc::ValueInput::Literal(10.0))
            }))
        })
        .flatten();
    driver.quit();
    assert_eq!(at_ten, Some(true), "the upper stop picked drives no freedom to 10: the drives {held:?}");
}

/// Every limit of the joint in hand switched on in its box and typed -10 (the lower) and 10 (the upper), Enter pressed
/// and the joint put down. The
/// limits stand folded under their title, as the released box laid them: each switch's words stand in the row of each
/// freedom, and the field a switch brings stands after it in the same row, so the rows keep their height.
fn limit_every_freedom(driver: &mut Driver) {
    use qymcad_tool::FieldKey;
    let field = |code: String| FieldKey::new(&code).expect("a field");
    let limits = driver.say(key!("box-limits"));
    driver.press_words(&limits).expect("the title of the limits pressed");
    driver.settle().expect("the program settles");
    // the switch of the lower limit is captioned by what the freedom is, the travel of a slider an offset
    let what = Arg::Phrase(Box::new(Phrase::new(key!("j-row-offset"))));
    let lower = driver.harness().say(&Phrase::new(key!("j-limit-of")).with("what", what));
    for words in [lower, driver.say(key!("j-max"))] {
        let rows = driver.widgets(&words).len();
        for row in 0..rows {
            let mut boxes: Vec<egui::Rect> =
                driver.widgets(&words).into_iter().filter_map(|node| node.bounds).collect();
            boxes.sort_by(|a, b| a.center().y.total_cmp(&b.center().y));
            let at = boxes.get(row).expect("GUARD: the switch of a limit stands in its row").center();
            driver.click(at).expect("a limit switched on");
            driver.settle().expect("the program settles");
        }
    }
    let shown: Vec<FieldKey> =
        driver.harness().held(|tool| tool.shown_fields().iter().map(|f| f.key.clone()).collect()).unwrap_or_default();
    for n in 1..=3u8 {
        for (at, text) in [("min", "-10"), ("max", "10")] {
            let limit = field(format!("{at}{n}"));
            if shown.contains(&limit) {
                driver.type_field(&limit, text).expect("a limit typed");
            }
        }
    }
    driver.enter().expect("Enter");
    driver.settle().expect("the program settles");
    driver.put_down().expect("the slider is put down");
    driver.settle().expect("the program settles");
}

/// A DRIVE TYPED AT THE GIZMO OF A JOINT PAST A LIMIT IS REFUSED, A DRAG OF ITS ARROW STOPS AT THE LIMIT: a slider whose
/// travel is limited, its part clicked, a number 20 mm past a limit typed at the arrow of its travel is refused with the
/// range and writes nothing, as the joint's own field and the panel refuse it; the arrow dragged far
/// along stops the part at a limit, as the released gizmo of a joint held a drive it set within them. Reported behaviour: a number typed at the
/// gizmo past a limit was written as the limit without a word.
#[test]
fn a_drive_typed_at_the_gizmo_past_a_limit_is_refused_and_a_drag_stops_at_the_limit() {
    use qymcad_doc::JointSlot;
    use qymcad_tool::FieldKey;
    let mut driver = limited_slider("asm-gizmo-limits");
    let field = |code: String| FieldKey::new(&code).expect("a field");
    let mut faults: Vec<String> = Vec::new();
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("the program settles");
    // the arrow of the travel, by the slot its field names
    let number = (1..=3u8)
        .find(|n| {
            let travel = field(format!("joint-{n}-travel"));
            driver.harness().held(|tool| tool.shown_fields().iter().any(|f| f.key == travel)).unwrap_or(false)
        })
        .expect("GUARD: the gizmo shows the travel of the slider");
    let slot = JointSlot::at(number - 1).expect("a slot");
    let limited = driver
        .harness()
        .read(|read| read.doc().joints().iter().next().map(|joint| joint.slots.get(slot).limits.clone()))
        .flatten();
    assert!(
        limited.as_ref().is_some_and(|limits| limits.min.is_some() && limits.max.is_some()),
        "GUARD: the travel of the slider is limited: {limited:?}"
    );
    let number_of = |value: Option<&qymcad_doc::Value>| match value.map(qymcad_doc::Value::input) {
        Some(qymcad_doc::ValueInput::Literal(mm)) => Some(*mm),
        _ => None,
    };
    let (low, high) = limited
        .as_ref()
        .and_then(|limits| Some((number_of(limits.min.as_ref())?, number_of(limits.max.as_ref())?)))
        .expect("GUARD: the limits are numbers");
    // past the end of the range the slider does not stand at, by 20 mm; dragged the same way
    let (past, way) = if high > 0.0 { (high + 20.0, 300.0) } else { (low - 20.0, -300.0) };
    let was = drive_held(&driver, slot);
    let told_before = driver.harness().told_count();
    let travel = field(format!("joint-{number}-travel"));
    // the other freedom of the slider holds no reading to start from: it is given its rest, so Enter asks for nothing
    fill_freedoms(&mut driver, &travel);
    driver.type_field(&travel, &past.to_string()).expect("a number past a limit typed at the arrow of the travel");
    driver.enter().expect("Enter");
    driver.settle().expect("the program settles");
    let told: Vec<_> = driver.harness().told_since(told_before).into_iter().collect();
    let refused = told.iter().any(|told| told.tone == Tone::Refusal);
    let typed = drive_held(&driver, slot);
    if !refused || typed != was {
        faults.push(format!("{past} typed past {low}..{high}: told {told:?}, the drive {typed:?}, it was {was:?}"));
    }
    driver.escape().expect("Esc");
    driver.put_down().expect("nothing in hand");
    driver.settle().expect("the program settles");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked again");
    driver.settle().expect("the program settles");
    fill_freedoms(&mut driver, &travel);
    let handles = crate::laid_handles(&mut driver).expect("GUARD: the gizmo is in hand");
    let arrow = crate::arrow_on_screen(&handles, &format!("joint-{number}-travel-handle"))
        .expect("GUARD: the arrow of the travel is laid");
    driver.drag(&crate::along_arrow(arrow, way)).expect("the arrow dragged far along");
    driver.settle().expect("the program settles");
    let dragged = drive_held(&driver, slot);
    let ends = limited.map(|limits| [limits.min, limits.max].map(|end| end.map(|value| value.input().clone())));
    let at_limit = dragged.is_some() && ends.as_ref().is_some_and(|ends| ends.contains(&dragged));
    if !at_limit {
        faults
            .push(format!("the arrow dragged past the limit leaves the drive {dragged:?}, at a limit {ends:?} wanted"));
    }
    // at its stop the row of the joint says so, as the released row did ("at the limit")
    driver.enter().expect("Enter");
    driver.put_down().expect("nothing in hand");
    driver.settle().expect("the program settles");
    let joint = driver.harness().read(|read| read.doc().joints().iter().map(|j| j.id).next()).flatten();
    let stopped = driver.say(key!("jp-at-limit"));
    if joint.and_then(|joint| said_on_row(&driver, AnyId::Joint(joint), &stopped)).is_none() {
        faults.push(format!("the row of the joint at its stop does not say {stopped:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "the gizmo of a limited slider: {faults:#?}");
}

/// A FORMULA OF A JOINT THAT READS ITS OWN VALUE IS REFUSED AND NOT WRITTEN, as the released field said why and wrote
/// nothing (`expr_error_text`): a revolute of the two blocks reopened, the lock of its turn on, the turn named "a" and
/// given "a+1", Enter - "The formula comes back to itself: a -> a" is said as a refusal, and no step is written. The
/// value is checked before the write, at Enter; the released field wrote as it was typed.
#[test]
fn a_formula_of_a_joint_that_reads_its_own_value_is_refused_and_not_written() {
    let mut driver = start("asm-drive-self");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("revolute"), [crate::assembly::FIRST_TOP, SECOND_TOP], &[]);
    let id = driver.harness().read(|read| read.doc().joints().iter().next().map(|joint| joint.id)).flatten();
    let row = row_in_panel(&driver, AnyId::Joint(id.expect("the joint")));
    driver.double_click(row.expect("the joint has its row")).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    driver.set_switch(&qymcad_tool::SwitchIs { key: SwitchKey::of(code!("lock1")), is: Lit::On }).expect("the lock");
    driver.settle().expect("settled");
    let drive = qymcad_tool::FieldKey::of(code!("drive1"));
    driver.type_field(&drive, "a+1").expect("the formula typed");
    driver.name_field(&drive, "a").expect("the name given");
    driver.settle().expect("settled");
    let steps = undo_steps(&driver);
    let before = driver.harness().told_count();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let refused: Vec<String> = driver
        .harness()
        .told_since(before)
        .into_iter()
        .filter(|told| told.tone == Tone::Refusal)
        .map(|told| told.words)
        .collect();
    let written = undo_steps(&driver) != steps;
    let circle = Phrase::new(key!("value-reads-itself")).with("chain", Arg::Text("a -> a".to_owned()));
    let circle = driver.harness().say(&circle);
    driver.quit();
    assert!(
        !written && refused.iter().any(|words| words.contains(&circle)),
        "written {written}, refused {refused:?}, wanted {circle:?}"
    );
}

/// The value a name holds, and the number it comes to.
#[derive(Debug)]
struct NamedNumber {
    key: qymcad_doc::ValueKey,
    number: f64,
}

/// A DRIVE SET AND NAMED FOR THE FIRST TIME TAKES ITS NAME WITH IT, in the one step of the editing: a revolute of the
/// two blocks reopened, the lock of its turn on, the turn given 30 and named "turn", Enter - the document names the
/// drive "turn" and holds 30 under it.
#[test]
fn a_drive_set_and_named_for_the_first_time_takes_its_name() {
    let mut driver = start("asm-drive-named");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("revolute"), [crate::assembly::FIRST_TOP, SECOND_TOP], &[]);
    let id = driver.harness().read(|read| read.doc().joints().iter().next().map(|joint| joint.id)).flatten();
    let joint_id = id.expect("the joint");
    let row = row_in_panel(&driver, AnyId::Joint(joint_id));
    driver.double_click(row.expect("the joint has its row")).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    driver.set_switch(&qymcad_tool::SwitchIs { key: SwitchKey::of(code!("lock1")), is: Lit::On }).expect("the lock");
    driver.settle().expect("settled");
    let drive = qymcad_tool::FieldKey::of(code!("drive1"));
    driver.type_field(&drive, "30").expect("the drive typed");
    driver.name_field(&drive, "turn").expect("the name given");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let held = driver
        .harness()
        .read(|read| {
            let name = qymcad_value::Ident::new("turn").ok()?;
            let key = read.doc().names().key_of(&name).cloned()?;
            let number = read.state().evaluation.number(&key).ok()?;
            Some(NamedNumber { key, number })
        })
        .flatten();
    driver.quit();
    let drive_key = qymcad_doc::ValueKey::Joint(qymcad_doc::JointValue {
        joint: joint_id,
        slot: qymcad_doc::JointSlot::First,
        role: qymcad_doc::SlotRole::Drive,
    });
    assert!(
        held.as_ref().is_some_and(|held| held.key == drive_key && (held.number - 30.0).abs() < 1e-9),
        "the name turn holds {held:?}"
    );
}

/// THE LOCK OF A FREEDOM LAYS ITS DRIVE AT THE VALUE TYPED, AND LET GO TAKES IT AWAY, as the released lock (the drive
/// set at the value, or taken off and the part free): a revolute of the two blocks reopened, its turn locked at 30 and
/// Enter - the document drives the turn at 30 and the second block stands turned (its origin off x -60); reopened, the
/// lock let go and Enter - the turn has no drive.
#[test]
fn the_lock_of_a_freedom_lays_its_drive_at_the_value_typed_and_let_go_takes_it_away() {
    use qymcad_doc::{JointSlot, ValueInput};
    use qymcad_tool::SwitchIs;
    let lock = SwitchKey::of(code!("lock1"));
    let drive = qymcad_tool::FieldKey::of(code!("drive1"));
    let mut driver = start("asm-lock-drives");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("revolute"), [crate::assembly::FIRST_TOP, SECOND_TOP], &[]);
    let second = parts(&driver)[1];
    let made = origin(&driver, second).expect("the second block placed");
    let mut faults = Vec::new();
    let set = |driver: &mut Driver, is: Lit| {
        driver.set_switch(&SwitchIs { key: lock.clone(), is }).expect("the lock set");
        driver.settle().expect("settled");
    };
    let entered = |driver: &mut Driver| {
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
    };
    reopen_joint(&mut driver);
    set(&mut driver, Lit::On);
    driver.type_field(&drive, "30").expect("the turn typed");
    entered(&mut driver);
    // turned 30 deg about the middle of the top of the second block its origin moves 18.2 along X and 38 along Y
    let turned = origin(&driver, second).is_some_and(|at| (at.x - made.x).abs() > 1.0);
    match drive_held(&driver, JointSlot::First) {
        Some(ValueInput::Literal(held)) if (held - 30.0).abs() < 1e-9 && turned => {}
        other => faults.push(format!("locked at 30: the drive held {other:?}, the block turned {turned}")),
    }
    reopen_joint(&mut driver);
    set(&mut driver, Lit::Off);
    entered(&mut driver);
    if let Some(held) = drive_held(&driver, JointSlot::First) {
        faults.push(format!("let go: the turn still driven at {held:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A NAME TAKEN GIVEN TO A VALUE OF A JOINT IS REFUSED AT ITS ROW AND KEEPS THE BOX, as the released row of a value of
/// a joint refused it and kept the box as for a value it cannot take: the two blocks built after a dimension named
/// "lever", a revolute of them reopened, its turn locked at 30 and named "lever" - the name row is framed, the value
/// is not, the words stand under the row, and Enter keeps the joint in hand and writes no step.
#[test]
fn a_name_taken_given_to_a_value_of_a_joint_is_refused_at_its_row_and_keeps_the_box() {
    use qymcad_harness::{PARAMETER, Parameter, Place, Setup};
    use qymcad_tool::{FieldKey, SwitchIs};
    let mut driver = start("asm-joint-name-taken");
    let setup = Setup { place: Place::Root, parameter: Parameter::Named };
    Fixture::TwoBlocksInAssembly.build_in(&mut driver, setup).expect("two blocks after a named dimension");
    joint(&mut driver, code!("revolute"), [crate::assembly::FIRST_TOP, SECOND_TOP], &[]);
    reopen_joint(&mut driver);
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("lock1")), is: Lit::On }).expect("the lock");
    driver.settle().expect("settled");
    let drive = FieldKey::of(code!("drive1"));
    driver.type_field(&drive, "30").expect("the turn typed");
    driver.name_field(&drive, PARAMETER).expect("the turn given the name taken");
    driver.settle().expect("settled");
    driver.calm_frames();
    let lacks = crate::name_row_lacks(&mut driver, PARAMETER);
    let steps = undo_steps(&driver);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let kept = driver.tool_in_hand().is_some();
    let written = undo_steps(&driver) != steps;
    driver.quit();
    assert_eq!(lacks, None, "the name taken does not stand refused on its row");
    assert!(kept && !written, "Enter on the taken name: in hand {kept}, step written {written}");
}

/// A TOOL IN HAND IS PUT DOWN WHEN A SUBASSEMBLY IS STEPPED INTO: the two blocks in a subassembly, the root worked in,
/// the mirror taken from the bar of the assembly, the subassembly's row double-clicked - the subassembly is worked in
/// and nothing is in hand. Reported behaviour: the mirror taken, the subassembly stepped into by a double click, the
/// mirror stayed in hand.
#[test]
fn a_tool_in_hand_is_put_down_when_a_subassembly_is_stepped_into() {
    let mut driver = start("tool-down-on-subassembly");
    let setup =
        qymcad_harness::Setup { place: qymcad_harness::Place::Subassembly, parameter: qymcad_harness::Parameter::None };
    Fixture::TwoBlocksInAssembly.build_in(&mut driver, setup).expect("two blocks in a subassembly");
    let sub = driver.harness().read(|read| read.context().active()).flatten().expect("the subassembly is worked in");
    driver.finish_open().expect("the root worked in again");
    let mirror = driver.tool("assembly", code!("mirror-part")).expect("the mirror");
    driver.take(&mirror).expect("the mirror taken");
    driver.settle().expect("settled");
    let held_before = driver.tool_in_hand();
    // a double click of the person on the row, the mirror still in hand (the driver's door to a row puts it down)
    let row = crate::row_rect(&driver, AnyId::Component(sub)).center();
    driver.double_click(row).expect("the subassembly row double-clicked");
    driver.settle().expect("settled");
    let worked_in = driver.harness().read(|read| read.context().active()).flatten();
    let held = driver.tool_in_hand();
    driver.quit();
    assert_eq!(held_before, Some(mirror), "GUARD: the mirror in hand before the double click");
    assert_eq!(worked_in, Some(sub), "GUARD: the subassembly worked in");
    assert_eq!(held, None, "the tool in hand once the subassembly is stepped into");
}

/// A TOOL IN HAND IS PUT DOWN WHEN ANOTHER PROJECT IS OPENED: a block, the fillet taken, an example project opened by
/// File, Open with the fillet still in hand - the project is open and no tool is in hand. Reported behaviour: a fillet
/// taken in a part of one project stood in hand at the root of the assembly of the project opened after it, saying its
/// picks were gone.
#[test]
fn a_tool_in_hand_is_put_down_when_another_project_is_opened() {
    let mut driver = start("tool-down-on-open");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("the fillet taken");
    driver.settle().expect("settled");
    let held_before = driver.tool_in_hand();
    let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/cooler.qcad");
    driver.open(&example).expect("the example opened");
    driver.settle().expect("settled");
    let held_after = driver.tool_in_hand();
    let opened = driver.harness().read(|read| read.file().path.clone()).flatten();
    driver.quit();
    assert!(
        held_before.is_some() && held_after.is_none() && opened.is_some(),
        "in hand before {held_before:?}, after {held_after:?}, the file open {opened:?}"
    );
}
