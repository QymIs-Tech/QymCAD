//! A PANEL DOES NOT WIDEN WITH WHAT IT HOLDS, and a bar has an even margin round its buttons: a name far longer than
//! the tree is wide and a list of five hundred rows leave their strips the width they were registered at, frame after
//! frame; a bar at the top stands as far from its buttons above them as below, and that by little; in a window
//! narrower than its panels the panels shrink and the view keeps 200 points; a press in a window over the border of a
//! strip, on its line, leaves the strip as it stood.

use qymcad_shell::{Edge, Place, ShellChange, ShellRequest, Slot, Target};

use crate::{Bench, Draws, Setup, key, panel};

/// A NAME OF SEVENTY LETTERS, wider than the 260 points of the tree at the toolkit's size of a letter.
const LONG: &str = "a name of a hundred and forty letters that a person gave a part of theirs, and more, and then some more of it again, as a long name goes";

/// What the toolkit's frame of a panel adds to the width it was registered at: its margins and its separator.
const FRAME: f32 = 16.0;

/// THE TREE WITH A LONG NAME AND THE PROPERTIES WITH FIVE HUNDRED ROWS keep the widths they were registered at, 260
/// and 290 points, over ten frames; the list stays within the window's height.
#[test]
fn a_long_name_and_a_long_list_do_not_widen_their_panels() {
    let mut bench = Bench::new(Setup {
        panels: vec![
            panel(LONG, Place::new(Slot::Left).resizable(260.0), Draws::Button),
            panel("props", Place::new(Slot::Right).resizable(290.0), Draws::List),
            panel("viewport", Place::new(Slot::Centre), Draws::Button),
        ],
        cards: Vec::new(),
        dialogs: Vec::new(),
    });
    for _ in 0..10 {
        bench.frame(Vec::new());
    }
    let tree = bench.shell.laid_out(&key(LONG)).expect("the tree is laid out");
    let props = bench.shell.laid_out(&key("props")).expect("the properties are laid out");
    // the name as it would be laid on one line, not the button the panel clips it to
    let natural = bench.ctx.fonts_mut(|fonts| {
        fonts.layout_no_wrap(LONG.to_owned(), egui::FontId::default(), egui::Color32::WHITE).size().x
    });
    assert!(natural > 260.0, "setup: the name is {natural} points wide, no wider than the tree");
    assert!(tree.width() <= 260.0 + FRAME, "the tree widened to {} points with a long name", tree.width());
    assert!(props.width() <= 290.0 + FRAME, "the properties widened to {} points with a long list", props.width());
    let list = bench.rect("props");
    assert!(list.max.y <= crate::SCREEN.y + 0.5, "the list {list:?} runs off the window");
}

/// AN EVEN MARGIN ROUND WHAT A BAR AT THE TOP HOLDS: as much above it as below, and 4 points at most, with the margin
/// of 3 points the program gives its bar of tools.
#[test]
fn a_bar_at_the_top_has_an_even_margin_round_what_it_holds() {
    let mut bench = Bench::new(Setup {
        panels: vec![
            panel("wbtools", Place::new(Slot::Left).margin(3).bare(), Draws::Button),
            panel("viewport", Place::new(Slot::Centre), Draws::Button),
        ],
        cards: Vec::new(),
        dialogs: Vec::new(),
    });
    let top = ShellChange::Move { key: key("wbtools"), to: Target::NewStrip { edge: Edge::Top, before: 0 } };
    bench.shell.request(ShellRequest::Layout(top)).expect("the bar moves to the top");
    for _ in 0..3 {
        bench.frame(Vec::new());
    }
    let bar = bench.shell.laid_out(&key("wbtools")).expect("the bar is laid out");
    let held = bench.rect("wbtools");
    let above = held.min.y - bar.min.y;
    let below = bar.max.y - held.max.y;
    assert!(
        (above - below).abs() <= 0.5 && above <= 4.0,
        "the button stands {above} from the top of the bar and {below} from its bottom: {held:?} in {bar:?}"
    );
}

/// IN A WINDOW NARROWER THAN ITS PANELS THE PANELS SHRINK AND THE VIEW KEEPS 200 POINTS: a window 1000 wide holding a
/// tree of 260, properties of 290 and a bar of 210 at the side - 760 of panels and room for 240 - leaves the view at
/// least 200 points across, no panel laid over another or past the edge of the window. Reported behaviour: the view
/// was left 30 points and the panels ran 30 points off the window.
#[test]
fn in_a_window_narrower_than_its_panels_the_view_keeps_two_hundred_points() {
    let mut bench = Bench::new(Setup {
        panels: vec![
            panel("tree", Place::new(Slot::Left).resizable(260.0), Draws::Button),
            panel("props", Place::new(Slot::Right).resizable(290.0), Draws::Button),
            panel("side bar", Place::new(Slot::Left).resizable(210.0), Draws::Button),
            panel("viewport", Place::new(Slot::Centre), Draws::Button),
        ],
        cards: Vec::new(),
        dialogs: Vec::new(),
    });
    // the bar carried to a strip of its own at the side, outside the tree
    let aside = ShellChange::Move { key: key("side bar"), to: Target::NewStrip { edge: Edge::Left, before: 0 } };
    bench.shell.request(ShellRequest::Layout(aside)).expect("the bar moves to the side");
    bench.screen = egui::vec2(1000.0, 800.0);
    for _ in 0..3 {
        bench.frame(Vec::new());
    }
    let view = bench.shell.laid_out(&key("viewport")).expect("the view is laid out");
    let laid: Vec<egui::Rect> =
        ["tree", "props", "side bar"].iter().filter_map(|name| bench.shell.laid_out(&key(name))).collect();
    assert!(view.width() >= 200.0 - FRAME, "the view keeps {} points across, not 200", view.width());
    assert!(laid.iter().all(|r| r.max.x <= 1000.0 + 0.5), "a panel runs off the window: {laid:?}");
    let overlaps = laid.iter().enumerate().any(|(k, a)| laid[k + 1..].iter().any(|b| a.intersect(*b).width() > 1.0));
    assert!(!overlaps, "panels lie over one another: {laid:?}");
}

/// A PRESS IN A WINDOW OVER THE BORDER OF A STRIP DRAGS NO BORDER: the properties at the right, registered 290 wide
/// and holding a button wider than that, under a window of another layer laid across their inner border; the button
/// goes down and up in the window on the line of the border - and the layout keeps no width of the properties, the
/// strip stands as wide as before. Reported behaviour: a click in the settings window on that line kept the width the
/// properties' words took, 305, in the person's settings.
#[test]
fn a_press_in_a_window_over_the_border_of_a_strip_drags_no_border() {
    let mut bench = Bench::new(Setup {
        panels: vec![
            panel(LONG, Place::new(Slot::Right).resizable(290.0), Draws::Button),
            panel("viewport", Place::new(Slot::Centre), Draws::Button),
        ],
        cards: Vec::new(),
        dialogs: Vec::new(),
    });
    for _ in 0..3 {
        bench.frame(Vec::new());
    }
    let before = bench.shell.laid_out(&key(LONG)).expect("the properties are laid out");
    let line = egui::pos2(before.min.x, before.center().y);
    bench.over = Some(egui::Rect::from_center_size(line, egui::vec2(200.0, 120.0)));
    for _ in 0..3 {
        bench.frame(Vec::new());
    }
    bench.click(line);
    for _ in 0..3 {
        bench.frame(Vec::new());
    }
    let after = bench.shell.laid_out(&key(LONG)).expect("the properties are laid out");
    let kept = bench.shell.layout().saved().to_settings();
    assert!(
        kept.is_empty() && (after.width() - before.width()).abs() < 0.5,
        "the strip {} wide, {} before; the layout kept {kept:?}",
        after.width(),
        before.width()
    );
}
