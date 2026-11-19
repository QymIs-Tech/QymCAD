//! A WAY TO LOOK at the window: the states the released program's interface sweep pictured (`ui_sweep`: empty, part,
//! body selected, a command in hand, sketch, sketch tool, assembly, settings, hotkeys, about, command search), each
//! reached through the window as a person reaches it, and a picture of the whole window written as PNG under
//! `<target>/qymcad-look/` with the same name as the released program's picture, so the two are looked at side by
//! side. Not a check: a state that cannot be reached is printed and the run goes on.

use std::io::Write as _;

use std::path::{Path, PathBuf};

use qymcad_harness::{Button, CheckHome, DragPath, Driver, Fixture, Machine};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::{Key, key};
use qymcad_pick::{ElementRole, HitShape};
use qymcad_tool::Aim;

/// One state: its picture's name and how it is reached from a fresh program.
struct State {
    name: &'static str,
    reach: fn(&mut Driver) -> Result<(), String>,
}

const STATES: &[State] = &[
    State { name: "01-empty", reach: |_| Ok(()) },
    State { name: "03-part", reach: |d| Fixture::Block.build(d).map_err(said) },
    State {
        name: "04-body-selected",
        reach: |d| {
            Fixture::Block.build(d).map_err(said)?;
            d.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).map_err(said)
        },
    },
    State { name: "05-command-hole", reach: |d| block_then(d, "hole") },
    State { name: "06-command-fillet", reach: |d| block_then(d, "fillet") },
    State { name: "07-sketch", reach: |d| Fixture::RectangleInSketch.build(d).map_err(said) },
    State {
        name: "08-sketch-tool",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            take(d, "circle")
        },
    },
    State {
        name: "05b-command-hole-face",
        reach: |d| {
            block_then(d, "hole")?;
            d.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "06b-command-fillet-edge",
        reach: |d| {
            block_then(d, "fillet")?;
            d.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "17-command-bad-expr",
        reach: |d| {
            block_then(d, "hole")?;
            d.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).map_err(said)?;
            d.type_text("1+").map_err(said)
        },
    },
    State {
        name: "08b-sketch-rect-drawn",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            take(d, "rect")?;
            d.click_aim(&Aim::Sheet(Point2 { x: -30.0, y: 10.0 })).map_err(said)?;
            d.click_aim(&Aim::Sheet(Point2 { x: -10.0, y: 25.0 })).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "08c-sketch-line-rubber",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            take(d, "line")?;
            d.click_aim(&Aim::Sheet(Point2 { x: -30.0, y: 10.0 })).map_err(said)?;
            let to = d.sheet_on_screen(Point2 { x: -10.0, y: 10.0 }).map_err(said)?.ok_or("off screen")?;
            d.move_to(to);
            d.settle().map_err(said)
        },
    },
    State {
        name: "22a-sketch-dim-laid",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            take(d, "dim")?;
            d.click_aim(&Aim::OnCurve(Point2 { x: 20.0, y: 0.0 })).map_err(said)?;
            d.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: -4.0 })).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "22a0-sketch-dim-placing",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            take(d, "dim")?;
            d.click_aim(&Aim::OnCurve(Point2 { x: 40.0, y: 15.0 })).map_err(said)?;
            hover_sheet(d, Point2 { x: 52.0, y: 22.0 })
        },
    },
    State {
        name: "22a2-sketch-dim-applied",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            take(d, "dim")?;
            d.click_aim(&Aim::OnCurve(Point2 { x: 20.0, y: 0.0 })).map_err(said)?;
            d.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: -4.0 })).map_err(said)?;
            d.enter().map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "22a3-sketch-dim-selected",
        reach: |d| {
            dim_applied(d)?;
            let at = caption(d)?;
            d.click(at).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "22a4-sketch-dim-hover",
        reach: |d| {
            dim_applied(d)?;
            let at = caption(d)?;
            d.move_to(at);
            d.settle().map_err(said)
        },
    },
    State {
        name: "22a5-sketch-dim-dragged",
        reach: |d| {
            dim_applied(d)?;
            let from = caption(d)?;
            let path = DragPath { from, to: from + egui::vec2(70.0, 40.0), button: Button::Primary, steps: None };
            d.drag(&path).map_err(said)
        },
    },
    State {
        name: "22a6-sketch-dim-dragging",
        reach: |d| {
            dim_applied(d)?;
            let from = caption(d)?;
            let path = DragPath { from, to: from + egui::vec2(-90.0, 60.0), button: Button::Primary, steps: Some(6) };
            let mut step = 0;
            d.drag_seen(&path, egui::Modifiers::NONE, |seen| {
                step += 1;
                if step == 4 {
                    let _ = shot(seen, &out_dir(), "22a6b-sketch-dim-mid-drag");
                }
            })
            .map_err(said)
        },
    },
    State {
        name: "22a7-sketch-dim-reopened",
        reach: |d| {
            dim_applied(d)?;
            let at = caption(d)?;
            d.double_click(at).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "22a8-sketch-dim-angle",
        reach: |d| {
            Fixture::TwoLinesInSketch.build(d).map_err(said)?;
            take(d, "dim-angle")?;
            d.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).map_err(said)?;
            d.click_aim(&Aim::Sheet(Point2 { x: 14.14, y: 14.14 })).map_err(said)?;
            d.click_aim(&Aim::Sheet(Point2 { x: 12.0, y: 5.0 })).map_err(said)?;
            d.enter().map_err(said)?;
            d.key(egui::Key::Escape).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "22aa-sketch-dim-arc-length",
        reach: |d| {
            Fixture::ArcInSketch.build(d).map_err(said)?;
            take(d, "dim")?;
            d.press(key!("sk-arc-length-dim")).map_err(said)?;
            d.click_aim(&Aim::OnCurve(Point2 { x: 14.14, y: 14.14 })).map_err(said)?;
            d.click_aim(&Aim::Sheet(Point2 { x: 22.0, y: 22.0 })).map_err(said)?;
            d.enter().map_err(said)?;
            d.key(egui::Key::Escape).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "22a9-sketch-dim-diameter",
        reach: |d| {
            Fixture::CircleInSketch.build(d).map_err(said)?;
            take(d, "dim")?;
            d.click_aim(&Aim::OnCurve(Point2 { x: 7.07, y: 7.07 })).map_err(said)?;
            d.click_aim(&Aim::Sheet(Point2 { x: 14.0, y: 9.0 })).map_err(said)?;
            d.enter().map_err(said)?;
            d.key(egui::Key::Escape).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "22b-sketch-snap-end",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            take(d, "line")?;
            hover_sheet(d, Point2 { x: 40.6, y: 30.5 })
        },
    },
    State {
        name: "22c-sketch-line-level",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            take(d, "line")?;
            d.click_aim(&Aim::Sheet(Point2 { x: -30.0, y: 10.0 })).map_err(said)?;
            hover_sheet(d, Point2 { x: -12.0, y: 10.6 })
        },
    },
    State {
        name: "22d-sketch-circle-drawn",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            take(d, "circle")?;
            d.click_aim(&Aim::Sheet(Point2 { x: -30.0, y: 15.0 })).map_err(said)?;
            d.click_aim(&Aim::Sheet(Point2 { x: -22.0, y: 15.0 })).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State { name: "22e-sketch-corner-badges", reach: |d| Fixture::CornerInSketch.build(d).map_err(said) },
    State {
        name: "22f-sketch-fillet-hover",
        reach: |d| {
            Fixture::CornerInSketch.build(d).map_err(said)?;
            take(d, "corner")?;
            hover_sheet(d, Point2 { x: 3.0, y: 3.0 })
        },
    },
    State {
        name: "22g-sketch-select-hover",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            hover_sheet(d, Point2 { x: 20.0, y: 0.3 })
        },
    },
    State {
        name: "22h-sketch-picked",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            d.click_aim(&Aim::OnCurve(Point2 { x: 20.0, y: 0.0 })).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "22i-sketch-drag-point",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            drag_sheet(
                d,
                Way { from: Point2 { x: 40.0, y: 30.0 }, to: Point2 { x: 50.0, y: 40.0 } },
                "22i-sketch-drag-point-held",
            )
        },
    },
    State {
        name: "22j-sketch-drag-line",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            drag_sheet(
                d,
                Way { from: Point2 { x: 20.0, y: 30.0 }, to: Point2 { x: 26.0, y: 40.0 } },
                "22j-sketch-drag-line-held",
            )
        },
    },
    State {
        name: "22k-sketch-drag-picked",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            d.click_aim(&Aim::OnCurve(Point2 { x: 20.0, y: 30.0 })).map_err(said)?;
            d.click_aim(&Aim::OnCurve(Point2 { x: 40.0, y: 15.0 })).map_err(said)?;
            drag_sheet(
                d,
                Way { from: Point2 { x: 20.0, y: 30.0 }, to: Point2 { x: 30.0, y: 40.0 } },
                "22k-sketch-drag-picked-held",
            )
        },
    },
    State {
        name: "22l-sketch-drag-esc",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            let from = d.sheet_on_screen(Point2 { x: 40.0, y: 30.0 }).map_err(said)?.ok_or("off screen")?;
            let to = d.sheet_on_screen(Point2 { x: 50.0, y: 40.0 }).map_err(said)?.ok_or("off screen")?;
            d.drag_given_up(&DragPath { from, to, button: Button::Primary, steps: None }).map_err(said)
        },
    },
    State {
        name: "22m-sketch-drag-undo",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            drag_sheet(
                d,
                Way { from: Point2 { x: 40.0, y: 30.0 }, to: Point2 { x: 50.0, y: 40.0 } },
                "22m-sketch-drag-undo-held",
            )?;
            d.undo().map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "22n-sketch-box",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            drag_sheet(
                d,
                Way { from: Point2 { x: -10.0, y: -10.0 }, to: Point2 { x: 45.0, y: 20.0 } },
                "22n-sketch-box-held",
            )
        },
    },
    State {
        name: "22o-sketch-drag-held",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            let way = Way { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: -10.0, y: -10.0 } };
            drag_sheet(d, way, "22o-sketch-drag-held-held")
        },
    },
    State { name: "09-assembly", reach: |d| Fixture::TwoBlocksInAssembly.build(d).map_err(said) },
    State {
        name: "18-joint-command",
        reach: |d| {
            Fixture::TwoBlocksInAssembly.build(d).map_err(said)?;
            take(d, "joint")
        },
    },
    State { name: "11-settings-0", reach: |d| menu(d, &[key!("menu-windows"), key!("win-settings")]) },
    State { name: "14-about", reach: |d| menu(d, &[key!("menu-help"), key!("help-about")]) },
    State {
        name: "19-command-search",
        reach: |d| {
            d.search_for("fil").map_err(said)?;
            Ok(())
        },
    },
    State { name: "12-params-with-error", reach: params_with_error },
    State { name: "11-settings-1", reach: |d| page(d, key!("settings-sec-appearance")) },
    State {
        name: "11-settings-1b",
        reach: |d| {
            page(d, key!("settings-group-theme"))?;
            d.press(key!("scheme-duplicate")).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "11-settings-1c",
        reach: |d| {
            page(d, key!("settings-group-theme"))?;
            d.press(key!("scheme-duplicate")).map_err(said)?;
            d.settle().map_err(said)?;
            let expand = d.say(key!("settings-expand"));
            d.press_words(&qymcad_ui::glyph_words(egui_phosphor::regular::ARROWS_OUT, &expand)).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "11-settings-1d",
        reach: |d| {
            page(d, key!("settings-group-icons"))?;
            let activate = d.say(key!("icontheme-mgr-activate-btn"));
            d.press_words(&qymcad_ui::glyph_words(egui_phosphor::regular::PLUS, &activate)).map_err(said)?;
            d.settle().map_err(said)?;
            d.press(key!("icontheme-mgr-tab-gallery")).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State { name: "11-settings-2", reach: |d| page(d, key!("settings-sec-view")) },
    State { name: "11-settings-2b", reach: |d| page(d, key!("settings-sec-mouse")) },
    State { name: "11-settings-3", reach: |d| page(d, key!("wb-sketch")) },
    State { name: "11-settings-4", reach: |d| page(d, key!("wb-part")) },
    State { name: "11-settings-6", reach: |d| page(d, key!("settings-sec-panels")) },
    State { name: "11-settings-7", reach: |d| page(d, key!("settings-sec-files")) },
    State { name: "11-settings-8", reach: |d| page(d, key!("settings-sec-system")) },
    State { name: "13-hotkeys", reach: |d| menu(d, &[key!("menu-help"), key!("help-hotkeys")]) },
    State { name: "23-cube-a", reach: |d| orbit(d, egui::vec2(120.0, 40.0)) },
    State { name: "23-cube-b", reach: |d| orbit(d, egui::vec2(-160.0, 90.0)) },
    State { name: "23-cube-c", reach: |d| orbit(d, egui::vec2(60.0, -150.0)) },
    State {
        name: "24a-sketch-menu",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            let place = d.aim(&Aim::OnCurve(Point2 { x: 20.0, y: 0.0 })).map_err(said)?;
            d.click_with(place, Button::Secondary).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "24b-sketch-construction-on",
        reach: |d| {
            Fixture::RectangleInSketch.build(d).map_err(said)?;
            d.key(egui::Key::X).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "25a-thread-preview",
        reach: |d| {
            Fixture::CylinderBody.build(d).map_err(said)?;
            take(d, "thread")?;
            d.click_aim(&Aim::Face(Point3 { x: 27.071, y: 7.929, z: 7.5 })).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "25b-thread-applied",
        reach: |d| {
            Fixture::CylinderBody.build(d).map_err(said)?;
            take(d, "thread")?;
            d.click_aim(&Aim::Face(Point3 { x: 27.071, y: 7.929, z: 7.5 })).map_err(said)?;
            d.settle().map_err(said)?;
            d.enter().map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "26a-section",
        reach: |d| {
            block_then(d, "section")?;
            d.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State {
        name: "26b-datum-plane",
        reach: |d| {
            block_then(d, "datum-plane")?;
            d.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).map_err(said)?;
            d.settle().map_err(said)?;
            d.enter().map_err(said)?;
            d.key(egui::Key::Escape).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State { name: "27a-box", reach: |d| block_then(d, "box") },
    State {
        name: "28a-joint-made",
        reach: |d| {
            Fixture::TwoBlocksInAssembly.build(d).map_err(said)?;
            take(d, "joint")?;
            d.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).map_err(said)?;
            d.click_aim(&Aim::Face(Point3 { x: 80.0, y: 15.0, z: 10.0 })).map_err(said)?;
            d.settle().map_err(said)
        },
    },
    State { name: "f-three-blocks", reach: |d| Fixture::ThreeBlocksInAssembly.build(d).map_err(said) },
];

/// Where the pictures go: under the target the run builds into, so two worktrees building side by side write apart.
fn out_dir() -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"), PathBuf::from);
    target.join("qymcad-look")
}

fn main() -> Result<(), String> {
    let out = out_dir();
    std::fs::create_dir_all(&out).map_err(said)?;
    let root = out.join("homes");
    std::fs::create_dir_all(&root).map_err(said)?;
    let only = std::env::args().nth(1);
    // what is written goes to the standard output as the report of the run
    let mut stdout = std::io::stdout().lock();
    for state in STATES {
        if only.as_deref().is_some_and(|name| !state.name.starts_with(name)) {
            continue;
        }
        let home = CheckHome::under(&root, state.name).map_err(said)?;
        let mut driver = Driver::start(Machine::of(home)).map_err(said)?;
        match (state.reach)(&mut driver) {
            Ok(()) => match shot(&driver, &out, state.name) {
                Ok(path) => drop(writeln!(stdout, "{}: {}", state.name, path.display())),
                Err(why) => drop(writeln!(stdout, "{}: no picture: {why}", state.name)),
            },
            Err(why) => {
                let _ = shot(&driver, &out, &format!("{}-NOT-REACHED", state.name));
                drop(writeln!(stdout, "{}: not reached: {why}", state.name));
            }
        }
        for told in driver.harness().told() {
            drop(writeln!(stdout, "    told: {:?} {}", told.tone, told.words));
        }
        driver.quit();
    }
    Ok(())
}

/// The rectangle's bottom side dimensioned 4 below it, applied, and the tool put down.
fn dim_applied(driver: &mut Driver) -> Result<(), String> {
    Fixture::RectangleInSketch.build(driver).map_err(said)?;
    take(driver, "dim")?;
    driver.click_aim(&Aim::OnCurve(Point2 { x: 20.0, y: 0.0 })).map_err(said)?;
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: -4.0 })).map_err(said)?;
    driver.enter().map_err(said)?;
    driver.key(egui::Key::Escape).map_err(said)?;
    driver.settle().map_err(said)
}

/// Where the caption of the first dimension the window lays stands on the screen.
fn caption(driver: &mut Driver) -> Result<egui::Pos2, String> {
    driver
        .harness()
        .laid_over()
        .into_iter()
        .find_map(|element| match (element.role, element.shape) {
            (ElementRole::Dimension(_), HitShape::Label(label)) => Some(qymcad_ui::pos_of(label.centre)),
            _ => None,
        })
        .ok_or_else(|| "no caption of a dimension laid".to_owned())
}

/// A row of the parameters window: a name and its formula.
struct Row {
    name: &'static str,
    formula: &'static str,
}

/// The parameters window over a new part: `w` = 60 and `h` = w/2, each added, named and given its formula in its row.
fn params_with_error(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(qymcad_harness::NewDoc::Part).map_err(said)?;
    driver.press(key!("wb-params")).map_err(said)?;
    for row in [Row { name: "w", formula: "60" }, Row { name: "h", formula: "w/2" }] {
        driver.press(key!("win-add-param")).map_err(said)?;
        let fresh = driver
            .harness()
            .read(|read| read.doc().params().iter().last().map(|param| param.name.as_str().to_owned()))
            .flatten()
            .ok_or("no parameter added")?;
        retype(driver, &Typing { shown: &fresh, typed: row.name })?;
        retype(driver, &Typing { shown: "0", typed: row.formula })?;
    }
    driver.settle().map_err(said)
}

/// What a field shows and what is typed over it.
struct Typing<'t> {
    shown: &'t str,
    typed: &'t str,
}

/// The field of text showing what it shows, typed over and committed by Enter.
fn retype(driver: &mut Driver, typing: &Typing<'_>) -> Result<(), String> {
    let Typing { shown, typed } = *typing;
    let at = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "TextInput" && node.value.as_deref() == Some(shown))
        .filter_map(|node| node.bounds)
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .ok_or(format!("no field shows {shown:?}"))?;
    driver.click(at.center()).map_err(said)?;
    driver.replace_text(typed).map_err(said)?;
    driver.enter().map_err(said)
}

/// The pointer brought over a point of the sheet of the open sketch and left there.
fn hover_sheet(driver: &mut Driver, at: Point2) -> Result<(), String> {
    let to = driver.sheet_on_screen(at).map_err(said)?.ok_or("off screen")?;
    driver.move_to(to);
    driver.settle().map_err(said)
}

/// The way of a drag on the sheet: where the button goes down and where it comes up.
#[derive(Clone, Copy)]
struct Way {
    from: Point2,
    to: Point2,
}

/// A drag on the sheet of the open sketch with the left button along `way`, the window pictured as `held` on the last
/// frame of the way, the button still down; then let go.
fn drag_sheet(driver: &mut Driver, way: Way, held: &str) -> Result<(), String> {
    let from = driver.sheet_on_screen(way.from).map_err(said)?.ok_or("off screen")?;
    let to = driver.sheet_on_screen(way.to).map_err(said)?.ok_or("off screen")?;
    let path = DragPath { from, to, button: Button::Primary, steps: None };
    let out = out_dir();
    let mut last = None;
    driver
        .drag_seen(&path, egui::Modifiers::NONE, |seen| {
            last = Some(shot(seen, &out, held));
        })
        .map_err(said)?;
    last.ok_or("no frame of the way")?.map(|_| ())
}

/// The block turned by a drag of the wheel's button by `by` from the middle of the view, so the view cube stands at a
/// tilt with its captions on slanted faces.
fn orbit(driver: &mut Driver, by: egui::Vec2) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    let from = egui::pos2(640.0, 400.0);
    driver.drag(&DragPath { from, to: from + by, button: Button::Middle, steps: None }).map_err(said)?;
    driver.settle().map_err(said)
}

fn block_then(driver: &mut Driver, tool: &str) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    take(driver, tool)
}

fn take(driver: &mut Driver, tool: &str) -> Result<(), String> {
    let bench = driver.harness().bench();
    let id = driver
        .harness()
        .contracts()
        .into_iter()
        .map(|contract| contract.tool)
        .filter(|id| id.tool.as_str() == tool)
        .max_by_key(|id| Some(&id.bench) == bench.as_ref())
        .ok_or(format!("no tool {tool}"))?;
    driver.take(&id).map_err(said)?;
    driver.settle().map_err(said)
}

fn page(driver: &mut Driver, section: Key) -> Result<(), String> {
    driver.settings_page(section).map_err(said)
}

fn menu(driver: &mut Driver, way: &[Key]) -> Result<(), String> {
    driver.menu(way).map_err(said)?;
    driver.settle().map_err(said)
}

fn shot(driver: &Driver, out: &Path, name: &str) -> Result<PathBuf, String> {
    let shot = driver.harness().window_picture().map_err(said)?;
    let path = out.join(format!("{name}.png"));
    std::fs::write(&path, shot.picture.png().map_err(said)?).map_err(said)?;
    Ok(path)
}

fn said(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}
