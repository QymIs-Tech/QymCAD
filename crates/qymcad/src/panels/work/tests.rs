//! The checks of the hold of the panels round the view while a loud rebuild runs.

use super::{held_round, strips_round};

/// A window and the view inside it.
struct Window {
    screen: egui::Rect,
    view: egui::Rect,
}

/// The windows the hold is put up in: the one of a check (1280 x 800, its view as measured there), a narrow one and a
/// wide one, and a view reaching the right edge of its window, so no strip right of it.
fn windows() -> Vec<Window> {
    vec![
        Window {
            screen: egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1280.0, 800.0)),
            view: egui::Rect::from_min_max(egui::pos2(77.0, 70.0), egui::pos2(990.0, 778.0)),
        },
        Window {
            screen: egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(800.0, 600.0)),
            view: egui::Rect::from_min_max(egui::pos2(60.0, 50.0), egui::pos2(700.0, 560.0)),
        },
        Window {
            screen: egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1920.0, 1080.0)),
            view: egui::Rect::from_min_max(egui::pos2(300.0, 80.0), egui::pos2(1600.0, 1000.0)),
        },
        Window {
            screen: egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1280.0, 800.0)),
            view: egui::Rect::from_min_max(egui::pos2(240.0, 70.0), egui::pos2(1280.0, 778.0)),
        },
    ]
}

/// Places spread over `view`, seven across and seven down, each a few points inside it.
fn spread(view: egui::Rect) -> Vec<egui::Pos2> {
    let inner = view.shrink(4.0);
    let mut places = Vec::new();
    for down in 0..7_u8 {
        for across in 0..7_u8 {
            places.push(egui::pos2(
                inner.min.x + inner.width() * f32::from(across) / 6.0,
                inner.min.y + inner.height() * f32::from(down) / 6.0,
            ));
        }
    }
    places
}

/// What took the press of a frame: the view, the panels laid round it under the hold, or neither.
#[derive(Debug, PartialEq, Eq)]
enum Took {
    View,
    Panels,
    Neither,
}

/// One frame of a window whose panels and view take clicks and drags, the hold put up round the view: what the button
/// is down on.
fn frame(ctx: &egui::Context, window: &Window, events: Vec<egui::Event>) -> Took {
    let input = egui::RawInput { screen_rect: Some(window.screen), events, ..egui::RawInput::default() };
    let mut took = Took::Neither;
    let _output = ctx.run_ui(input, |ui| {
        let panels = ui.interact(window.screen, egui::Id::new("panels"), egui::Sense::click_and_drag());
        let view = ui.interact(window.view, egui::Id::new("view"), egui::Sense::click_and_drag());
        held_round(ui.ctx(), window.view);
        took = if view.is_pointer_button_down_on() {
            Took::View
        } else if panels.is_pointer_button_down_on() {
            Took::Panels
        } else {
            Took::Neither
        };
    });
    took
}

/// What takes a press at `at` made the frame after the pointer came there, in a toolkit that has not shown the hold
/// before.
fn pressed_at(window: &Window, at: egui::Pos2) -> Took {
    let ctx = egui::Context::default();
    let _arrived = frame(&ctx, window, vec![egui::Event::PointerMoved(at)]);
    frame(
        &ctx,
        window,
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
    )
}

/// The middle of each strip of `window` round its view that has an area, as the hold lays its strips: a place of the
/// panels.
fn on_the_panels(window: &Window) -> Vec<egui::Pos2> {
    let ctx = egui::Context::default();
    let input = egui::RawInput { screen_rect: Some(window.screen), ..egui::RawInput::default() };
    let _laid = ctx.run_ui(input, |_| {});
    strips_round(&ctx, window.view).into_iter().map(|strip| strip.rect.center()).collect()
}

/// THE HOLD TAKES THE PANELS AND LEAVES THE VIEW from its first frame: in every window, a press made the frame after
/// the pointer came lands on the view anywhere in it, and on no panel round it.
///
/// Reported behaviour: a click in the view made the frame after the first loud rebuild of a session put up its hold of
/// the panels is lost - the dimension tool never takes its click.
#[test]
fn a_press_the_frame_after_the_hold_first_shows_lands_on_the_view_and_never_on_a_panel() {
    let mut faults = Vec::new();
    for window in windows() {
        for at in spread(window.view) {
            let took = pressed_at(&window, at);
            if took != Took::View {
                faults.push(format!("{at:?} in a view of {:?}: the press lands on {took:?}", window.view));
            }
        }
        for at in on_the_panels(&window) {
            let took = pressed_at(&window, at);
            if took == Took::Panels {
                faults.push(format!("{at:?} beside a view of {:?}: the press reaches the panels", window.view));
            }
        }
    }
    assert!(faults.is_empty(), "{} presses gone astray: {faults:#?}", faults.len());
}
