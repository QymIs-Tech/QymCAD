//! NO PANEL IS DRAWN TWICE IN ONE FRAME while the layout changes: the opacity of a bar at the top dragged down from
//! 100 % step by step, and the layout opened to be edited by hand, panels carried to other edges and under another,
//! and fixed again. A panel filled twice in a frame takes the ids of its widgets twice - the toolkit's red frame of an
//! id clash - and once made the program fall.
//!
//! The toolkit keeps the clashes it paints to itself, so the check counts how often each panel is filled in a frame,
//! which is what a clash of a panel's ids comes from. The workbench switches of the old chains are not a dimension of
//! the shell. Reported behaviour: the program fell on the first move of the slider of the opacity - the bar had been
//! drawn in its strip earlier in that frame, and once more over the view after the slider moved.

use qymcad_shell::{Edge, LayoutMode, Opacity, Place, ShellChange, ShellRequest, Slot, Target};

use crate::{Bench, Draws, Setup, key, panel};

/// The panels of the checks: the tools and the tree at the left, the bar of the path at the top, the properties at the
/// right, the view.
const KEYS: [&str; 5] = ["wbtools", "tree", "toolbar", "props", "viewport"];

fn bench() -> Bench {
    Bench::new(Setup {
        panels: vec![
            panel("wbtools", Place::new(Slot::Left).margin(3).bare(), Draws::Button),
            panel("tree", Place::new(Slot::Left).resizable(260.0), Draws::Button),
            panel("toolbar", Place::new(Slot::Top), Draws::Button),
            panel("props", Place::new(Slot::Right).resizable(290.0), Draws::Button),
            panel("viewport", Place::new(Slot::Centre), Draws::Button),
        ],
        cards: Vec::new(),
        dialogs: Vec::new(),
    })
}

/// The panels filled more than once in the frame just run, in words.
fn twice(bench: &Bench, step: &str) -> Vec<String> {
    let notes = bench.notes.borrow();
    KEYS.iter()
        .filter_map(|name| {
            let count = notes.log.iter().filter(|word| word.as_str() == *name).count();
            (count > 1).then(|| format!("{step}: `{name}` was filled {count} times in one frame"))
        })
        .collect()
}

/// THE OPACITY OF THE BAR AT THE TOP DRAGGED DOWN FROM 100 % to 0 in steps of 10, a frame each: the bar is filled once
/// a frame, it is still laid out at the top of the view, and the program goes on.
#[test]
fn the_opacity_of_a_bar_at_the_top_dragged_down_fills_it_once_a_frame() {
    let mut bench = bench();
    let top = ShellChange::Move { key: key("wbtools"), to: Target::NewStrip { edge: Edge::Top, before: 0 } };
    bench.shell.request(ShellRequest::Layout(top)).expect("the bar moves to the top");
    bench.frame(Vec::new());
    bench.frame(Vec::new());
    let mut faults = Vec::new();
    for percent in (0_u32..=100).rev().step_by(10) {
        let opacity = Opacity::from_percent(percent).expect("a whole percent up to 100");
        let change = ShellChange::Opacity { key: key("wbtools"), opacity };
        bench.shell.request(ShellRequest::Layout(change)).expect("the opacity of the bar changes");
        bench.forget();
        bench.frame(Vec::new());
        faults.extend(twice(&bench, &format!("at {percent} %")));
        let bar = bench.shell.laid_out(&key("wbtools"));
        let view = bench.shell.laid_out(&key("viewport"));
        match bar {
            None => faults.push(format!("at {percent} %: the bar is not laid out")),
            Some(bar) => {
                if let Some(view) = view.filter(|view| bar.min.y > view.min.y + 1.5) {
                    faults.push(format!("at {percent} %: the bar {bar:?} is not at the top of the view {view:?}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "the opacity dragged down:\n{}", faults.join("\n"));
}

/// One change of the chain, and what a person calls it.
struct Change {
    step: &'static str,
    request: ShellRequest,
}

fn moved(name: &str, to: Target) -> ShellRequest {
    ShellRequest::Layout(ShellChange::Move { key: key(name), to })
}

/// THE CHANGES OF A LAYOUT A PERSON GOES THROUGH: opened to be edited, the tree carried to the top, the properties put
/// beside it there, the tools to the right, fixed again, the tree back at the left - two frames after each, and no
/// panel filled twice in any of them. Every panel is still laid out once the layout is fixed, so the chain is not
/// blind.
#[test]
fn no_panel_is_filled_twice_in_a_frame_while_the_layout_changes() {
    let chain = [
        Change { step: "the layout opened to be edited", request: ShellRequest::LayoutMode(LayoutMode::Editing) },
        Change {
            step: "the tree carried to the top",
            request: moved("tree", Target::NewStrip { edge: Edge::Top, before: 0 }),
        },
        Change {
            step: "the properties put beside the tree",
            request: moved("props", Target::Into { edge: Edge::Top, strip: 0, before: 1 }),
        },
        Change {
            step: "the tools carried to the right",
            request: moved("wbtools", Target::NewStrip { edge: Edge::Right, before: 0 }),
        },
        Change { step: "the layout fixed again", request: ShellRequest::LayoutMode(LayoutMode::Fixed) },
        Change {
            step: "the tree back at the left",
            request: moved("tree", Target::NewStrip { edge: Edge::Left, before: 0 }),
        },
    ];
    let mut bench = bench();
    bench.frame(Vec::new());
    let mut faults = Vec::new();
    for change in chain {
        bench.shell.request(change.request).unwrap_or_else(|refusal| panic!("{}: refused {refusal:?}", change.step));
        for _ in 0..2 {
            bench.forget();
            bench.frame(Vec::new());
            faults.extend(twice(&bench, change.step));
        }
    }
    let unlaid: Vec<&str> = KEYS.iter().copied().filter(|name| bench.shell.laid_out(&key(name)).is_none()).collect();
    assert!(unlaid.is_empty(), "laid out by no frame once the layout is fixed: {unlaid:?}");
    assert!(faults.is_empty(), "panels filled twice while the layout changed:\n{}", faults.join("\n"));
}
