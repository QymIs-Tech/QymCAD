//! AN EDGE OF A CHAMFER FLIPPED IN THE WINDOW: the chamfer of two distances on the top front edge of the block, the
//! arrow of its first leg clicked - the edge stays picked, lies among the edges flipped, and both legs take what is
//! typed at it; the arrow clicked again it lies as asked once more; and the edge let go from the chamfer after it was
//! flipped takes its flip with it. THE ARROW OF THE FIRST LEG: the preview of the chamfer lays a handle from the
//! middle of the edge into the face its first leg lies on - the top, by the axes - and flipped, into the front; it
//! stands laid where the kernel refuses the chamfer too, and flips the edge there.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, Lit, ModeIs, ModeKey, SlotKey, SwitchIs, SwitchKey, code};

use crate::part_dress::choose;
use crate::part_refused::{ScreenLine, pixels_along};
use crate::start;

/// The top front edge of the block 40 x 30 x 10.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };

/// A row: the clicks after the edge is picked, the edges picked and flipped after them.
struct Row {
    what: &'static str,
    clicks: Vec<Aim>,
    picked: usize,
    flipped: usize,
}

/// What the tool holds after the clicks: the edges picked and the edges flipped.
#[derive(Debug, PartialEq)]
struct Held {
    picked: usize,
    flipped: usize,
}

/// The arrow of the first leg of the top front edge, clicked to flip it.
fn flip() -> Aim {
    Aim::Handle { handle: qymcad_tool::HandleKey::of(code!("first-leg")), near: TOP_FRONT }
}

/// The chamfer taken on the block, two distances chosen, not along tangent edges, one size, its edge picked.
fn chamfer_picked(name: &str) -> Driver {
    let mut driver = start(name);
    Fixture::Block.build(&mut driver).expect("the block");
    let chamfer = driver.tool("part", code!("chamfer")).expect("the chamfer");
    driver.take(&chamfer).expect("taken");
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("size")), choice: ChoiceKey::of(code!("two-distances")) });
    for switch in [code!("tangent"), code!("size-per-edge")] {
        driver.set_switch(&SwitchIs { key: SwitchKey::of(switch), is: Lit::Off }).expect("the switch set");
    }
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
    driver
}

#[test]
fn an_edge_of_a_chamfer_flipped_stays_picked_with_its_legs_and_goes_unflipped_when_clicked_again_or_let_go() {
    let edge = || Aim::Edge(TOP_FRONT);
    let rows = [
        Row { what: "flipped", clicks: vec![flip()], picked: 1, flipped: 1 },
        Row { what: "flipped and its arrow clicked again", clicks: vec![flip(), flip()], picked: 1, flipped: 0 },
        Row { what: "flipped, then let go", clicks: vec![flip(), edge()], picked: 0, flipped: 0 },
    ];
    let edges = SlotKey::of(code!("edges"));
    let turned = SlotKey::of(code!("turned-edges"));
    let mut faults = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let mut driver = chamfer_picked(&format!("chamfer-flip-{at}"));
        for click in &row.clicks {
            driver.click_aim(click).expect("clicked");
        }
        driver.settle().expect("settled");
        if row.picked > 0 {
            let typed = driver
                .type_field(&FieldKey::of(code!("leg")), "1")
                .and_then(|()| driver.type_field(&FieldKey::of(code!("leg2")), "2"));
            if let Err(fault) = typed {
                faults.push(format!("{}: the legs not typed, {fault:?}", row.what));
            }
        }
        let got = driver
            .harness()
            .held(|held| Held { picked: held.state.values(&edges).len(), flipped: held.state.values(&turned).len() });
        if got != Some(Held { picked: row.picked, flipped: row.flipped }) {
            faults.push(format!("{}: {got:?}", row.what));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How many pixels of the colour of a handle along an arrow make it drawn: the shaft of 4 mm is some tens of points
/// long on the screen.
const ARROW_AT_LEAST: usize = 15;
/// How many frames are drawn after the trial answered before the window is looked at.
const FRAMES_AFTER: u32 = 4;

/// Which face an arrow is looked for on: where it runs from the middle of the top front edge, 1 to 4 mm along.
struct ArrowOn {
    what: &'static str,
    from: Point3,
    to: Point3,
}

/// The face an arrow is drawn on, and the face it is not.
struct Looked<'a> {
    on: &'a ArrowOn,
    off: &'a ArrowOn,
}

/// The pixels of the colour of a handle on a face along `on` on the screen.
fn arrow_pixels(driver: &mut Driver, on: &ArrowOn) -> usize {
    let colour = driver.role_colour(qymcad_scheme::Role::HandleFace).expect("the colours of the scheme");
    let from = driver.on_screen(on.from).expect("the arrow on the screen");
    let to = driver.on_screen(on.to).expect("the arrow on the screen");
    pixels_along(driver, ScreenLine { from, to }, colour)
}

#[test]
fn the_preview_of_a_chamfer_draws_the_arrow_of_the_first_leg_into_its_face_and_flipped_into_the_other() {
    let top = ArrowOn {
        what: "on the top",
        from: Point3 { x: 20.0, y: 1.0, z: 10.0 },
        to: Point3 { x: 20.0, y: 3.5, z: 10.0 },
    };
    let front = ArrowOn {
        what: "on the front",
        from: Point3 { x: 20.0, y: 0.0, z: 9.0 },
        to: Point3 { x: 20.0, y: 0.0, z: 6.5 },
    };
    let mut faults = Vec::new();
    for flipped in [Vec::new(), vec![flip()]] {
        let what = if flipped.is_empty() { "as asked" } else { "flipped" };
        let mut driver = chamfer_picked(&format!("chamfer-arrow-{what}"));
        for click in &flipped {
            driver.click_aim(click).expect("clicked");
        }
        driver.type_field(&FieldKey::of(code!("leg")), "1").expect("the leg typed");
        driver.type_field(&FieldKey::of(code!("leg2")), "2").expect("the second leg typed");
        driver.settle().expect("the trial answered");
        driver.frames_seen(FRAMES_AFTER, |_| {});
        let Looked { on, off } =
            if flipped.is_empty() { Looked { on: &top, off: &front } } else { Looked { on: &front, off: &top } };
        let drawn = arrow_pixels(&mut driver, on);
        let stray = arrow_pixels(&mut driver, off);
        if drawn < ARROW_AT_LEAST || stray >= ARROW_AT_LEAST {
            faults.push(format!("{what}: {drawn} pixels {}, {stray} {}", on.what, off.what));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The edges the chamfer in hand holds flipped.
fn flipped_now(driver: &Driver) -> Option<usize> {
    let turned = SlotKey::of(code!("turned-edges"));
    driver.harness().held(|held| held.state.values(&turned).len())
}

/// A click on the arrow of the first leg, at its tip: an arrow only clicked answers there, clear of the edge it stands
/// on and of the faces beside it.
fn click_the_arrow(driver: &mut Driver) -> Result<(), String> {
    let handles = crate::laid_handles(driver).ok_or("the chamfer is not in hand")?;
    let tip = crate::tip_on_screen(&handles, "first-leg").ok_or("no arrow of the first leg is laid")?;
    driver.click(qymcad_ui::pos_of(tip)).map_err(|fault| format!("{fault:?}"))?;
    driver.settle().map_err(|fault| format!("{fault:?}"))
}

/// A CLICK ON THE ARROW OF THE FIRST LEG FLIPS ITS EDGE: the chamfer of two distances on the top front edge, its legs
/// typed - the arrow stands in the preview; clicked, the edge lies among the edges flipped and the arrow stands into
/// the front; clicked again, the flip goes and the arrow stands into the top once more; a click on the middle of the
/// edge, under the arrow's foot, takes the edge and lets it go.
#[test]
fn a_click_on_the_arrow_of_the_first_leg_flips_its_edge_and_a_second_click_lets_the_flip_go() {
    let mut driver = chamfer_picked("chamfer-arrow-click");
    driver.type_field(&FieldKey::of(code!("leg")), "1").expect("the leg typed");
    driver.type_field(&FieldKey::of(code!("leg2")), "2").expect("the second leg typed");
    driver.settle().expect("the trial answered");
    driver.frames_seen(FRAMES_AFTER, |_| {});
    let front = ArrowOn {
        what: "on the front",
        from: Point3 { x: 20.0, y: 0.0, z: 9.0 },
        to: Point3 { x: 20.0, y: 0.0, z: 6.5 },
    };
    let mut faults = Vec::new();
    for (round, want) in [1, 0].into_iter().enumerate() {
        let clicked = click_the_arrow(&mut driver);
        driver.frames_seen(FRAMES_AFTER, |_| {});
        let on_front = arrow_pixels(&mut driver, &front);
        let flipped = flipped_now(&driver);
        // the arrow stands into the front only while the edge is flipped: the rebuild read the edge the click flipped
        let arrow_right = if want == 1 { on_front >= ARROW_AT_LEAST } else { on_front < ARROW_AT_LEAST };
        if clicked.is_err() || flipped != Some(want) || !arrow_right {
            faults.push(format!("click {round}: {clicked:?}, {flipped:?} flipped, {on_front} pixels {}", front.what));
        }
    }
    // a click on the middle of the edge itself, under the foot of the arrow, lets the edge go from the chamfer
    let middle = driver.on_screen(TOP_FRONT).expect("the edge on the screen");
    driver.click(middle).expect("the middle of the edge clicked");
    driver.settle().expect("settled");
    let edges = SlotKey::of(code!("edges"));
    let picked = driver.harness().held(|held| held.state.values(&edges).len());
    if picked != Some(0) {
        faults.push(format!("a click on the middle of the edge left {picked:?} edges picked, the arrow took it"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CHAMFER THE KERNEL REFUSES STILL SHOWS THE ARROW OF ITS FIRST LEG AND FLIPS BY IT: the top front edge of the block
/// bevelled 12 on both faces - 12 past the 10 of the front, as the refusal lighting its edge measures it - is refused
/// by the kernel, the arrow of the first leg stands laid at the refusal, and clicked it flips the edge, as it does on a
/// chamfer built; clicked again it sets it back.
#[test]
fn a_chamfer_the_kernel_refuses_still_shows_the_arrow_of_its_first_leg_and_flips_by_it() {
    let mut driver = chamfer_picked("chamfer-refused-arrow");
    driver.type_field(&FieldKey::of(code!("leg")), "12").expect("the leg typed");
    driver.type_field(&FieldKey::of(code!("leg2")), "12").expect("the second leg typed");
    driver.settle().expect("the trial answered");
    driver.frames_seen(FRAMES_AFTER, |_| {});
    let turned = SlotKey::of(code!("turned-edges"));
    let refused =
        driver.harness().held(|held| matches!(held.stage, qymcad_tool::Stage::Refused { .. })).unwrap_or(false);
    let arrows = crate::laid_handles(&mut driver).map_or(0, |handles| {
        use qymcad_pick::HitLayout as _;
        handles.elements().iter().filter(|e| handles.handle(e.id).is_some_and(|k| k.as_str() == "first-leg")).count()
    });
    driver.click_aim(&flip()).expect("the arrow clicked");
    driver.settle().expect("settled");
    let once = driver.harness().held(|held| held.state.values(&turned).len());
    driver.click_aim(&flip()).expect("the arrow clicked again");
    driver.settle().expect("settled");
    let twice = driver.harness().held(|held| held.state.values(&turned).len());
    driver.quit();
    assert!(
        refused && arrows == 1 && once == Some(1) && twice == Some(0),
        "refused {refused}, arrows laid {arrows}, flipped {once:?} then {twice:?}"
    );
}

/// A FILLET OF TWO LEGS FLIPS ITS EDGE BY THE ARROW OF ITS FIRST LEG, as a chamfer of two distances does: the fillet
/// taken on the block, "Two legs" chosen, the top front edge clicked, legs 1 and 3 typed - the arrow of the first leg
/// stands in the preview; clicked, the edge lies among the edges turned; Enter rounds the edge off the corner of a
/// quarter ellipse, 12000 - (1 - pi/4) x 1 x 3 x 40 = 11974.25 mm^3, the node keeping two legs and the edge turned; a
/// double click on its row takes it back to the fillet with "Two legs" chosen and the edge turned. Reported behaviour:
/// a rounding could not lay its legs unevenly on the two faces of an edge.
#[test]
fn a_fillet_of_two_legs_flips_its_edge_by_the_arrow_of_its_first_leg_and_keeps_it_reopened() {
    let mut driver = start("fillet-two-legs-flip");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    let legs = ModeIs { group: ModeKey::of(code!("by")), choice: ChoiceKey::of(code!("by-two-legs")) };
    choose(&mut driver, &legs);
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
    driver.type_field(&FieldKey::of(code!("first-leg")), "1").expect("the first leg typed");
    driver.type_field(&FieldKey::of(code!("second-leg")), "3").expect("the second leg typed");
    driver.settle().expect("the trial answered");
    driver.frames_seen(FRAMES_AFTER, |_| {});
    let clicked = click_the_arrow(&mut driver);
    let flipped = flipped_now(&driver);
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let left = crate::part_extent::solid_volume(&mut driver);
    let node = driver.last_node(Some(qymcad_doc::FeatureCode::Fillet));
    let kept = node.as_ref().ok().and_then(|node| {
        let qymcad_doc::AnyId::Node(id) = *node else { return None };
        driver.harness().read(|read| match read.doc().node(id).map(|n| &n.kind) {
            Some(qymcad_doc::FeatureKind::Fillet(f)) => match &f.legs {
                qymcad_doc::FilletLegs::Two { reference, .. } => Some(reference.turned.len()),
                qymcad_doc::FilletLegs::Equal | qymcad_doc::FilletLegs::Tilted { .. } => None,
            },
            _ => None,
        })?
    });
    let reopened = node.is_ok_and(|node| {
        driver.double_click(crate::row_rect(&driver, node).center()).and_then(|()| driver.settle()).is_ok()
    });
    let mode = driver.harness().held(|held| held.state.choice(&legs.group).cloned());
    let turned_back = flipped_now(&driver);
    driver.quit();
    let wanted = 12_000.0 - (1.0 - std::f64::consts::PI / 4.0) * 3.0 * 40.0;
    assert!(
        clicked.is_ok()
            && flipped == Some(1)
            && applied
            && left.is_some_and(|v| (v - wanted).abs() < 1.0)
            && kept == Some(1)
            && reopened
            && mode == Some(Some(legs.choice.clone()))
            && turned_back == Some(1),
        "arrow {clicked:?}, flipped {flipped:?}; applied {applied}, {left:?} mm^3 (wanted {wanted}), turned in the \
         record {kept:?}; reopened {reopened}, mode {mode:?}, turned {turned_back:?}"
    );
}

/// A CHORD OF A FILLET TURNED BY ITS RING LAYS ITS LEGS UNEVENLY: the fillet taken on the block, "By chord" chosen,
/// the top front edge clicked - a ring stands about the edge, and dragged it turns the chord, the field "Tilt" showing
/// the turn; 15 typed there and Enter rounds the edge by the chord 3 turned 15 deg, legs 3 sin 60 deg on the top and 3
/// sin 30 deg on the front: 12000 - (1 - pi/4) x 2.598 x 1.5 x 40 = 11966.55 mm^3, the node keeping the chord turned.
/// Reported behaviour: the chord of a rounding could not be turned from one face onto the other.
#[test]
fn a_chord_of_a_fillet_turned_by_its_ring_lays_its_legs_unevenly() {
    let mut driver = start("fillet-chord-ring");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("by")), choice: ChoiceKey::of(code!("by-chord")) });
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
    driver.settle().expect("the trial answered");
    let caption = driver.say(qymcad_phrase::key!("f-chord-tilt"));
    let before = driver.field_at_geometry(&caption).and_then(|node| node.value);
    let dragged = crate::round_drag(&mut driver, "tilt-ring")
        .ok_or_else(|| "no ring laid".to_owned())
        .and_then(|path| driver.drag(&path).map_err(|fault| format!("{fault:?}")));
    driver.settle().expect("settled");
    let after = driver.field_at_geometry(&caption).and_then(|node| node.value);
    driver.type_field(&FieldKey::of(code!("chord-tilt")), "15").expect("the tilt typed");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let tilt = driver
        .harness()
        .read(|read| {
            read.doc().timeline().in_order().find_map(|node| {
                let qymcad_doc::FeatureKind::Fillet(f) = &node.kind else { return None };
                let qymcad_doc::FilletLegs::Tilted { tilt, .. } = &f.legs else { return None };
                match tilt.input() {
                    qymcad_doc::ValueInput::Literal(deg) => Some(*deg),
                    qymcad_doc::ValueInput::Formula(_) => None,
                }
            })
        })
        .flatten();
    let left = crate::part_extent::solid_volume(&mut driver);
    driver.quit();
    let first = 3.0 * 60.0_f64.to_radians().sin();
    let second = 3.0 * 30.0_f64.to_radians().sin();
    let wanted = 12_000.0 - (1.0 - std::f64::consts::PI / 4.0) * first * second * 40.0;
    assert!(
        dragged.is_ok()
            && before != after
            && applied
            && tilt.is_some_and(|deg| (deg - 15.0).abs() < 1e-9)
            && left.is_some_and(|v| (v - wanted).abs() < 1.0),
        "ring {dragged:?}, the tilt {before:?} -> {after:?}; applied {applied}, recorded {tilt:?}, {left:?} mm^3 \
         (wanted {wanted})"
    );
}

/// The most Esc steps back a probe takes: the clicks of a chamfer picked are a few.
const ESC_STEPS: usize = 4;

/// THE ARROW OF THE FIRST LEG GOES WITH ITS EDGE ON ESC: the chamfer of two distances on the top front edge, its legs
/// typed - the arrow of the first leg stands; Esc steps back and lets the edge go, and no arrow stays where the edge
/// was. Reported behaviour: after Esc stepped back from a chamfer or a fillet, the handle stayed where the old pick
/// was.
#[test]
fn the_arrow_of_the_first_leg_goes_with_its_edge_on_esc() {
    let mut driver = chamfer_picked("chamfer-arrow-esc");
    driver.type_field(&FieldKey::of(code!("leg")), "1").expect("the leg typed");
    driver.type_field(&FieldKey::of(code!("leg2")), "2").expect("the second leg typed");
    driver.settle().expect("the trial answered");
    driver.frames_seen(FRAMES_AFTER, |_| {});
    let arrow = |driver: &mut Driver| {
        crate::laid_handles(driver).and_then(|handles| crate::tip_on_screen(&handles, "first-leg")).is_some()
    };
    let before = arrow(&mut driver);
    let edges = SlotKey::of(code!("edges"));
    let mut picked = driver.harness().held(|held| held.state.values(&edges).len());
    // Esc steps back pick by pick: once the edge is let go, the arrow of its leg is gone with it
    for _ in 0..ESC_STEPS {
        if picked.is_none_or(|n| n == 0) {
            break;
        }
        driver.escape().expect("Esc");
        driver.settle().expect("settled");
        driver.frames_seen(FRAMES_AFTER, |_| {});
        picked = driver.harness().held(|held| held.state.values(&edges).len());
    }
    let after = picked.is_some() && arrow(&mut driver);
    driver.quit();
    assert!(before && !after, "the arrow before Esc {before}, after the edge was let go {after}");
}
