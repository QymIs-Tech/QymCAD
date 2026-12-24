//! THE PICTURES OF THE HELP of a tool at work: each state named here reached through the window as a person reaches it,
//! by a tool driven through the ordinary use its own contract holds (the point `Result`: its fixture, its picks,
//! applied) or by a fixture and the clicks of the article, and the 3D view drawn by the raster and written as PNG into
//! `target/help-pictures/` under the name the article shows it by, to be looked at before it is carried into
//! `docs/help/img/`. An animation is a folder of frames `00.png`, `01.png`, ...:
//! the value of a tool grown over its frames, or the state before a tool and after it. Run with the names of the
//! pictures to draw only those. Not a check: a state that cannot be reached is printed, and the run goes on.

use std::io::Write as _;
use std::path::Path;

use qymcad_doc::AnyId;
use qymcad_doc::FeatureCode;
use qymcad_harness::{
    Button, CheckHome, Corners, DragPath, Driver, End, Fixture, Machine, NewDoc, Only, PointAnswer, SCREEN, Tier,
    ToolUse, Typed, WindowDensity, block, circle, extrude, lines, plane_xy, plane_xz, rectangle, run_contract_only,
    select_rows, sketch_on,
};
use qymcad_math::{Point2, Point3, Span3};
use qymcad_raster::{Factor, Picture, PixelAt, PixelSize};
use qymcad_scene::{BoundsOf, scene_bounds};
use qymcad_tool::{
    Aim, ChoiceKey, Code, ContractPoint, FieldKey, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, ToolContract, code,
};
use qymcad_value::{CellSide, grid_cell};
use qymcad_view::{ScreenPoint, ScreenRect};

mod assembly;
mod machining;
mod part;
mod sketch;
mod window;

use assembly::{arm_driven, arms_geared, neighbours_top_extruded, post_on_plate, post_sunk_in_plate, posts_in_a_row};
use machining::{
    bore_in_hand, chamfer_in_hand, clamp_in_hand, contour_by_a_sketch, contour_entered, contour_in_hand, contour_made,
    controller_edited, cutter_copied, engrave_in_hand, face_in_hand, flats_in_hand, holes_found, machine_edited,
    machine_in_hand, manual_step_in_hand, parts_chosen_to_bring_in, pattern_in_hand, plan_with_its_menu,
    pocket_by_a_sketch, pocket_in_hand, project_in_hand, setup_in_hand, setup_simulated, slot_in_hand, surface_in_hand,
    template_in_hand, v_carve_in_hand,
};
use part::{
    block_in_a_grid, block_with_tool_in_hand, box_and_cylinder, eight_about_z, extrusion_reopened,
    face_copied_and_handed_back, hole_wall_measured, mesh_copied_beside, mesh_in_recognition, mesh_side_in_recognition,
    open_box_closed, opening_patched, pieces_cut_one_by_another, plane_over_the_block, plate_mirrored,
    rectangle_in_hand, ring_turned, round_along_a_bend, sheets_stitched, square_to_circle, surface_thickened,
};
use sketch::{
    arc_down, broken_at_the_crossing, circle_alone, circle_deleted, circles_on_a_centre_line, circles_two_four_six,
    copied_aside, corner_rectangle, corners_rounded, crossing_lines, dimensioned, ellipse_alone, extended, hexagon,
    lettering, mirrored_halves, offset_inwards, offset_rectangle, points_for_holes, polyline, rectangle_alone,
    rectangle_and_circle, rectangle_and_circle_drawn, rectangle_to_dimension, short_of_its_neighbour, sketch_open,
    sketched, slot_alone, small_rectangle, spline_alone, tail_trimmed,
};
use window::{
    bar_carried_and_seen_through, buttons_of, painted, parameters_open, part_in_the_window, part_of_three_steps,
    part_with, sketch_buttons_folded_opened_moved, tree_carried_in_the_window, tree_over_the_properties,
};

/// A tool of a workbench, by the workbench's name and the tool's code.
struct ToolOf {
    bench: &'static str,
    tool: Code,
}

/// How the state of a picture is reached, and so whether it is one picture or a folder of frames.
enum Take {
    /// One picture of a state reached by the function.
    Reached(fn(&mut Driver) -> Result<(), String>),
    /// One picture of the tool's ordinary use applied.
    Used(ToolOf),
    /// Frames of the tool applied on its contract's fixture and picks at each value of the growth, one camera for all.
    Grown(Growth),
    /// Two frames: the fixture of the tool's contract, then its ordinary use applied.
    BeforeAfter(ToolOf),
    /// Two frames of one sketch, one camera: as drawn, then with a tool applied to it.
    Sketched(Steps),
    /// One picture of the whole window - the menus, the bars, the panels and a window opened over them - in a state
    /// reached by the function.
    Window(fn(&mut Driver) -> Result<(), String>),
    /// One picture of a window of the program alone, opened by the function: the line of messages under it names the
    /// files of this machine, and no picture of the help shows them.
    Dialog(Dialog),
    /// Frames a function draws and writes itself into the folder it is given, answering how many.
    Film(fn(&mut Driver, &Path) -> Result<usize, String>),
}

/// A window of the program a picture shows alone.
struct Dialog {
    /// Opens it and brings it to the state shown.
    reach: fn(&mut Driver) -> Result<(), String>,
    /// The key of the words of its title.
    title: qymcad_phrase::Key,
}

/// What a sketch of two frames draws, and the tool applied to it between them.
struct Steps {
    drawn: fn(&mut Driver) -> Result<(), String>,
    applied: fn(&mut Driver) -> Result<(), String>,
    /// How many steps of undo the tool applied made: the drawing as it was is that many steps back.
    undos: u32,
}

/// A value of a tool grown over the frames of an animation.
struct Growth {
    tool: ToolOf,
    field: Code,
    values: [f64; 3],
    /// The clicks the tool takes; none: the picks of its contract.
    picks: &'static [Aim],
}

/// One picture: its name in the help and how its state is reached from a fresh program.
struct Shot {
    picture: &'static str,
    take: Take,
}

/// The window of the machines and the controllers over a contour, a copy of GRBL open in it.
const CONTROLLER_EDITED: Dialog = Dialog { reach: controller_edited, title: qymcad_phrase::key!("cam-kits-title") };
const MACHINE_EDITED: Dialog = Dialog { reach: machine_edited, title: qymcad_phrase::key!("cam-kits-title") };

/// The window of the libraries on its cutters, a cutter copied.
const CUTTER_COPIED: Dialog = Dialog { reach: cutter_copied, title: qymcad_phrase::key!("cam-kits-title") };

/// How far in from the lower left corner of the view the pointer is left, points: off the model of every scene, which
/// the fit centres.
const OFF_MODEL: f64 = 8.0;

/// The window the parts are brought into the Machining from, over an assembly of three.
const PARTS_CHOSEN: Dialog = Dialog { reach: parts_chosen_to_bring_in, title: qymcad_phrase::key!("cam-import-title") };

/// The pixels a point the window of the pictures is drawn with, [`DRAWN_AT`] of them, the picture halved after.
const DENSITY: WindowDensity = WindowDensity::Double;

/// The pixels a point of [`DENSITY`].
const DRAWN_AT: f64 = 2.0;

/// The share of the view the model is brought to take, the larger of across and down: close enough to read a fillet,
/// with room left for its box.
const CLOSE_SHARE: f64 = 0.6;

/// The most lines of the wheel a picture is brought closer by: a model the fit left a third across reaches the share
/// in about ten.
const MOST_LINES: u32 = 30;

/// The top of the first block of an assembly of blocks ([`Fixture::TwoBlocksInAssembly`],
/// [`Fixture::BlockAndShaftInAssembly`]), at its middle.
const FIRST_TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

const fn of(bench: &'static str, tool: Code) -> ToolOf {
    ToolOf { bench, tool }
}

const fn used(bench: &'static str, tool: Code) -> Take {
    Take::Used(of(bench, tool))
}

const SHOTS: &[Shot] = &[
    Shot { picture: "window", take: Take::Window(part_in_the_window) },
    Shot { picture: "tree", take: Take::Window(part_of_three_steps) },
    Shot { picture: "viewport", take: Take::Reached(part_in_the_window) },
    Shot {
        picture: "settings",
        take: Take::Window(|d| {
            part_with(d, &[qymcad_phrase::key!("menu-windows"), qymcad_phrase::key!("win-settings")])
        }),
    },
    Shot {
        picture: "hotkeys",
        take: Take::Window(|d| part_with(d, &[qymcad_phrase::key!("menu-help"), qymcad_phrase::key!("help-hotkeys")])),
    },
    Shot {
        picture: "doc-props",
        take: Take::Window(|d| {
            part_with(d, &[qymcad_phrase::key!("menu-file"), qymcad_phrase::key!("file-doc-props")])
        }),
    },
    Shot {
        picture: "library",
        take: Take::Window(|d| {
            part_with(d, &[qymcad_phrase::key!("menu-windows"), qymcad_phrase::key!("win-parts-library")])
        }),
    },
    Shot {
        picture: "help-window",
        take: Take::Window(|d| part_with(d, &[qymcad_phrase::key!("menu-help"), qymcad_phrase::key!("help-title")])),
    },
    Shot { picture: "params", take: Take::Window(parameters_open) },
    Shot { picture: "bar-buttons-sketch", take: Take::Window(|d| buttons_of(d, qymcad_phrase::key!("wb-sketch"))) },
    Shot { picture: "bar-buttons-part", take: Take::Window(|d| buttons_of(d, qymcad_phrase::key!("wb-part"))) },
    Shot { picture: "bar-buttons-assembly", take: Take::Window(|d| buttons_of(d, qymcad_phrase::key!("wb-assembly"))) },
    Shot { picture: "tool-box-part", take: Take::Reached(extrusion_reopened) },
    Shot { picture: "tool-box-sketch", take: Take::Reached(rectangle_in_hand) },
    Shot { picture: "tool-box-assembly", take: Take::Reached(|d| block_with_tool_in_hand(d, code!("array-linear"))) },
    Shot { picture: "scheme-dracula", take: Take::Window(|d| painted(d, qymcad_phrase::key!("scheme-dracula"))) },
    Shot { picture: "scheme-alucard", take: Take::Window(|d| painted(d, qymcad_phrase::key!("scheme-alucard"))) },
    Shot { picture: "assembly-external-refs", take: Take::Reached(neighbours_top_extruded) },
    Shot { picture: "assembly-components", take: Take::Reached(post_on_plate) },
    Shot { picture: "assembly-joint", take: Take::Reached(post_on_plate) },
    Shot { picture: "assembly-array", take: Take::Reached(posts_in_a_row) },
    Shot { picture: "assembly-drive", take: Take::Film(arm_driven) },
    Shot { picture: "assembly-relation", take: Take::Film(arms_geared) },
    Shot { picture: "interference", take: Take::Window(post_sunk_in_plate) },
    Shot { picture: "machining-bring-in", take: Take::Dialog(PARTS_CHOSEN) },
    Shot { picture: "machining-machine", take: Take::Window(machine_in_hand) },
    Shot { picture: "machining-setup", take: Take::Window(setup_in_hand) },
    Shot { picture: "machining-contour", take: Take::Window(contour_in_hand) },
    Shot { picture: "machining-contour-sketch", take: Take::Window(contour_by_a_sketch) },
    Shot { picture: "machining-entry", take: Take::Window(contour_entered) },
    Shot { picture: "machining-plan", take: Take::Window(plan_with_its_menu) },
    Shot { picture: "machining-program", take: Take::Window(contour_made) },
    Shot { picture: "machining-manual-step", take: Take::Window(manual_step_in_hand) },
    Shot { picture: "machining-simulate", take: Take::Window(setup_simulated) },
    Shot { picture: "machining-kits", take: Take::Dialog(CONTROLLER_EDITED) },
    Shot { picture: "machining-machine-card", take: Take::Dialog(MACHINE_EDITED) },
    Shot { picture: "machining-libraries", take: Take::Dialog(CUTTER_COPIED) },
    Shot { picture: "machining-pocket", take: Take::Window(pocket_in_hand) },
    Shot { picture: "machining-pocket-sketch", take: Take::Window(pocket_by_a_sketch) },
    Shot { picture: "machining-face", take: Take::Window(face_in_hand) },
    Shot { picture: "machining-flats", take: Take::Window(flats_in_hand) },
    Shot { picture: "machining-slot", take: Take::Window(slot_in_hand) },
    Shot { picture: "machining-drill", take: Take::Window(holes_found) },
    Shot { picture: "machining-engrave", take: Take::Window(engrave_in_hand) },
    Shot { picture: "machining-v-carve", take: Take::Window(v_carve_in_hand) },
    Shot { picture: "machining-rough-3d", take: Take::Window(|driver| surface_in_hand(driver, code!("rough-3d"))) },
    Shot { picture: "machining-waterline", take: Take::Window(|driver| surface_in_hand(driver, code!("waterline"))) },
    Shot { picture: "machining-parallel", take: Take::Window(|driver| surface_in_hand(driver, code!("parallel"))) },
    Shot { picture: "machining-project", take: Take::Window(project_in_hand) },
    Shot { picture: "machining-pencil", take: Take::Window(|driver| surface_in_hand(driver, code!("pencil"))) },
    Shot { picture: "machining-chamfer", take: Take::Window(chamfer_in_hand) },
    Shot { picture: "machining-bore", take: Take::Window(bore_in_hand) },
    Shot { picture: "machining-fixture", take: Take::Window(clamp_in_hand) },
    Shot { picture: "machining-template", take: Take::Window(template_in_hand) },
    Shot { picture: "machining-pattern", take: Take::Window(pattern_in_hand) },
    Shot { picture: "layout-carry", take: Take::Film(tree_carried_in_the_window) },
    Shot { picture: "layout-window", take: Take::Window(tree_over_the_properties) },
    Shot { picture: "bar-buttons", take: Take::Film(sketch_buttons_folded_opened_moved) },
    Shot { picture: "layout-bar", take: Take::Film(bar_carried_and_seen_through) },
    Shot { picture: "datum-plane", take: Take::Reached(plane_over_the_block) },
    Shot { picture: "measure", take: Take::Reached(hole_wall_measured) },
    Shot { picture: "part-array-circular", take: Take::Reached(eight_about_z) },
    Shot { picture: "part-array-linear", take: Take::Reached(block_in_a_grid) },
    Shot { picture: "part-chamfer", take: used("part", code!("chamfer")) },
    Shot { picture: "part-hole", take: used("part", code!("hole")) },
    Shot { picture: "part-loft", take: Take::Reached(square_to_circle) },
    Shot { picture: "part-mirror", take: Take::Reached(plate_mirrored) },
    Shot { picture: "part-move-body", take: Take::Reached(|d| block_with_tool_in_hand(d, code!("gizmo-step"))) },
    Shot { picture: "part-move-mesh", take: Take::Reached(mesh_copied_beside) },
    Shot { picture: "part-offset-surface", take: used("part", code!("offset-surface")) },
    Shot { picture: "part-primitives", take: Take::Reached(box_and_cylinder) },
    Shot { picture: "part-recognise", take: Take::Window(mesh_in_recognition) },
    Shot { picture: "part-recognise-side", take: Take::Window(mesh_side_in_recognition) },
    Shot { picture: "part-revolve", take: Take::Reached(ring_turned) },
    Shot { picture: "part-shell", take: used("part", code!("shell")) },
    Shot { picture: "part-split-body", take: used("part", code!("split-body")) },
    Shot { picture: "part-split-face", take: used("part", code!("split-face")) },
    Shot { picture: "part-sweep", take: Take::Reached(round_along_a_bend) },
    Shot { picture: "part-thicken", take: Take::Reached(surface_thickened) },
    Shot { picture: "part-thread", take: used("part", code!("thread")) },
    Shot { picture: "part-trim", take: used("part", code!("trim")) },
    Shot {
        picture: "part-extrude",
        take: Take::Grown(Growth {
            tool: of("part", code!("extrude")),
            field: code!("length"),
            values: [1.5, 6.0, 12.0],
            picks: &[],
        }),
    },
    Shot {
        picture: "part-fillet",
        take: Take::Grown(Growth {
            tool: of("part", code!("fillet")),
            field: code!("radius"),
            values: [0.8, 2.5, 5.0],
            picks: &[Aim::Face(FIRST_TOP)],
        }),
    },
    Shot {
        picture: "part-draft",
        take: Take::Grown(Growth {
            tool: of("part", code!("draft")),
            field: code!("angle"),
            values: [2.0, 8.0, 16.0],
            picks: &[],
        }),
    },
    Shot {
        picture: "part-push-face",
        take: Take::Grown(Growth {
            tool: of("part", code!("push-face")),
            field: code!("value"),
            values: [2.0, 6.0, 12.0],
            picks: &[],
        }),
    },
    Shot { picture: "part-remove-face", take: Take::BeforeAfter(of("part", code!("remove-face"))) },
    Shot { picture: "part-boolean", take: Take::Film(pieces_cut_one_by_another) },
    Shot { picture: "part-patch", take: Take::Film(opening_patched) },
    Shot { picture: "part-surface-flow", take: Take::Film(open_box_closed) },
    Shot { picture: "part-stitch", take: Take::Film(sheets_stitched) },
    Shot { picture: "part-face-copy", take: Take::Film(face_copied_and_handed_back) },
    Shot { picture: "sketch-arc", take: Take::Reached(|d| sketched(d, arc_down)) },
    Shot { picture: "sketch-circle", take: Take::Reached(|d| sketched(d, circle_alone)) },
    Shot { picture: "sketch-constraints", take: Take::Reached(|d| sketched(d, rectangle_and_circle)) },
    Shot { picture: "sketch-construction", take: Take::Reached(|d| sketched(d, circles_on_a_centre_line)) },
    Shot { picture: "sketch-ellipse", take: Take::Reached(|d| sketched(d, ellipse_alone)) },
    Shot { picture: "sketch-line", take: Take::Reached(|d| sketched(d, polyline)) },
    Shot { picture: "sketch-mirror", take: Take::Reached(|d| sketched(d, mirrored_halves)) },
    Shot { picture: "sketch-point", take: Take::Reached(|d| sketched(d, points_for_holes)) },
    Shot { picture: "sketch-polygon", take: Take::Reached(|d| sketched(d, hexagon)) },
    Shot { picture: "sketch-project", take: used("sketch", code!("project")) },
    Shot { picture: "sketch-rect", take: Take::Reached(|d| sketched(d, rectangle_alone)) },
    Shot { picture: "sketch-slot", take: Take::Reached(|d| sketched(d, slot_alone)) },
    Shot { picture: "sketch-spline", take: Take::Reached(|d| sketched(d, spline_alone)) },
    Shot { picture: "sketch-text", take: Take::Reached(|d| sketched(d, lettering)) },
    Shot { picture: "sketch-select", take: Take::Reached(|d| Fixture::RectangleSidePicked.build(d).map_err(said)) },
    Shot { picture: "sketch-array", take: Take::Film(circles_two_four_six) },
    Shot {
        picture: "sketch-break",
        take: Take::Sketched(Steps { drawn: crossing_lines, applied: broken_at_the_crossing, undos: 1 }),
    },
    Shot {
        picture: "sketch-copy",
        take: Take::Sketched(Steps { drawn: small_rectangle, applied: copied_aside, undos: 1 }),
    },
    Shot {
        picture: "sketch-corner",
        take: Take::Sketched(Steps { drawn: corner_rectangle, applied: corners_rounded, undos: 1 }),
    },
    Shot {
        picture: "sketch-delete",
        take: Take::Sketched(Steps { drawn: rectangle_and_circle_drawn, applied: circle_deleted, undos: 1 }),
    },
    Shot {
        picture: "sketch-dimensions",
        take: Take::Sketched(Steps { drawn: rectangle_to_dimension, applied: dimensioned, undos: 2 }),
    },
    Shot {
        picture: "sketch-extend",
        take: Take::Sketched(Steps { drawn: short_of_its_neighbour, applied: extended, undos: 1 }),
    },
    Shot {
        picture: "sketch-offset",
        take: Take::Sketched(Steps { drawn: offset_rectangle, applied: offset_inwards, undos: 1 }),
    },
    Shot {
        picture: "sketch-trim",
        take: Take::Sketched(Steps { drawn: crossing_lines, applied: tail_trimmed, undos: 1 }),
    },
];

fn main() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // the pictures go under `target/` first: each is looked at before it is carried into `docs/help/img`
    let out = root.join("target/help-pictures");
    let homes = root.join("target/qymcad-help-pictures");
    std::fs::create_dir_all(&homes).map_err(said)?;
    let only: Vec<String> = std::env::args().skip(1).collect();
    // what is written goes to the standard output as the report of the run
    let mut stdout = std::io::stdout().lock();
    // one program draws every picture, as a person goes from one document to the next; a scene that fails leaves the
    // program in a state of its own, and the next scene starts a fresh one
    let start = || {
        let home = CheckHome::under(&homes, "pictures").map_err(said)?;
        // drawn at twice the pixels and halved: smooth edges and sharp text
        Driver::start(Machine { density: DENSITY, ..Machine::of(home) }).map_err(said)
    };
    let mut driver = start()?;
    for shot in SHOTS {
        if !only.is_empty() && !only.iter().any(|name| name == shot.picture) {
            continue;
        }
        let began = std::time::Instant::now();
        match drawn(&mut driver, shot, &out) {
            Ok(frames) => {
                drop(writeln!(stdout, "{}: {frames} picture(s), {:.0?}", shot.picture, began.elapsed()));
                // a window opened for a picture stays open over the next scene, and a film may carry the panels or the
                // buttons of the bar, kept in the settings of its home: the program is started afresh in a home of
                // its own
                if matches!(shot.take, Take::Window(_) | Take::Dialog(_) | Take::Film(_)) {
                    driver.quit();
                    driver = start()?;
                }
            }
            Err(why) => {
                drop(writeln!(stdout, "{}: not drawn: {why}", shot.picture));
                driver.quit();
                driver = start()?;
            }
        }
    }
    driver.quit();
    Ok(())
}

/// The picture or the frames of `shot` reached and written into `out`; how many were written.
fn drawn(driver: &mut Driver, shot: &Shot, out: &Path) -> Result<usize, String> {
    let frames = out.join(shot.picture);
    match &shot.take {
        Take::Reached(reach) => {
            reach(driver)?;
            write_view(driver, out, shot.picture)?;
            Ok(1)
        }
        Take::Used(tool) => {
            ordinary_use(driver, tool)?;
            driver.clear_selection().map_err(said)?;
            fitted(driver)?;
            write_view(driver, out, shot.picture)?;
            Ok(1)
        }
        Take::Grown(tool) => grown(driver, tool, &frames),
        Take::Film(film) => film(driver, &frames),
        Take::Window(reach) => {
            reach(driver)?;
            write_window(driver, out, shot.picture)?;
            Ok(1)
        }
        Take::Dialog(dialog) => {
            (dialog.reach)(driver)?;
            let title = driver.say(dialog.title);
            let place = driver.window(&title).ok_or("the window is not on the screen")?;
            let clear = qymcad_ui::screen_rect_of(place);
            write_cut(driver, &Cut { folder: out, name: shot.picture, clear })?;
            Ok(1)
        }
        Take::Sketched(steps) => {
            // the view is fitted on what the tool made - a copy lands beside the drawing - and held for the drawing as
            // it was, the tool undone
            sketch_open(driver)?;
            (steps.drawn)(driver)?;
            (steps.applied)(driver)?;
            driver.clear_selection().map_err(said)?;
            fitted(driver)?;
            write_view(driver, &frames, "01")?;
            for _step in 0..steps.undos {
                driver.undo().map_err(said)?;
            }
            driver.clear_selection().map_err(said)?;
            write_view(driver, &frames, "00")?;
            Ok(2)
        }
        Take::BeforeAfter(tool) => {
            let contract = contract_of(driver, tool)?;
            Fixture::build_named(&contract.fixture, driver).map_err(said)?;
            driver.clear_selection().map_err(said)?;
            fitted(driver)?;
            write_view(driver, &frames, "00")?;
            reselected(driver, &contract)?;
            let typed = contract
                .typical
                .iter()
                .map(|case| Typed { field: case.field.clone(), text: format!("{}", case.typical) })
                .collect();
            let using =
                ToolUse { end: End::Enter, ..ToolUse::of(contract.tool.clone(), contract.picks.clone(), typed) };
            driver.use_tool(&using).map_err(said)?;
            driver.clear_selection().map_err(said)?;
            write_view(driver, &frames, "01")?;
            Ok(2)
        }
    }
}

/// What the fixture of `contract` selected for the tool, selected again after a picture let it go: a tool with no picks
/// of its own takes the sketch its fixture made, the last sketch of the part.
fn reselected(driver: &mut Driver, contract: &ToolContract) -> Result<(), String> {
    if contract.picks.is_empty() {
        let sketch = driver.last_node(Some(FeatureCode::Sketch)).map_err(said)?;
        driver.select_row(sketch).map_err(said)?;
    }
    Ok(())
}

/// The contract of `tool`.
fn contract_of(driver: &mut Driver, tool: &ToolOf) -> Result<ToolContract, String> {
    let id = driver.tool(tool.bench, tool.tool.clone()).map_err(said)?;
    driver.harness().contracts().into_iter().find(|contract| contract.tool == id).ok_or(format!(
        "no contract of {}:{}",
        tool.bench,
        id.tool.as_str()
    ))
}

/// The tool applied on its contract's fixture and picks at each value of `growth`, the largest first: the view fitted
/// on it and held for the rest, so the frames show the part grow rather than three pictures of one size; each frame
/// undone before the next.
fn grown(driver: &mut Driver, growth: &Growth, frames: &Path) -> Result<usize, String> {
    let contract = contract_of(driver, &growth.tool)?;
    Fixture::build_named(&contract.fixture, driver).map_err(said)?;
    let mut order: Vec<usize> = (0..growth.values.len()).collect();
    order.sort_by(|a, b| growth.values[*b].total_cmp(&growth.values[*a]));
    for (place, frame) in order.into_iter().enumerate() {
        reselected(driver, &contract)?;
        let typed = vec![Typed::number(growth.field.clone(), growth.values[frame])];
        let picks = if growth.picks.is_empty() { contract.picks.clone() } else { growth.picks.to_vec() };
        let using = ToolUse { end: End::Enter, ..ToolUse::of(contract.tool.clone(), picks, typed) };
        driver.use_tool(&using).map_err(said)?;
        driver.clear_selection().map_err(said)?;
        if place == 0 {
            fitted(driver)?;
        }
        write_view(driver, frames, &format!("{frame:02}"))?;
        driver.undo().map_err(said)?;
    }
    Ok(growth.values.len())
}

/// The tool `tool` driven by its contract's ordinary use.
fn ordinary_use(driver: &mut Driver, tool: &ToolOf) -> Result<(), String> {
    let contract = contract_of(driver, tool)?;
    let report = run_contract_only(driver, &contract, &Only { tier: Tier::Fast, points: vec![ContractPoint::Result] });
    let ran = report.points.iter().any(|point| {
        point.point == ContractPoint::Result
            && !matches!(point.answer, PointAnswer::PassedOver | PointAnswer::Skipped { .. })
    });
    if ran { Ok(()) } else { Err(format!("the ordinary use did not run: {:?}", report.gaps)) }
}

/// THE 3D VIEW AS THE WINDOW SHOWS IT - the model with the glyphs, the handles and the boxes drawn over it - cut out of
/// a picture of the whole window by the part of the view no panel covers, and written as `<name>.png` into `folder`.
fn write_view(driver: &mut Driver, folder: &Path, name: &str) -> Result<(), String> {
    driver.settle().map_err(said)?;
    let clear = driver.view().map_err(said)?.clear;
    write_cut(driver, &Cut { folder, name, clear })
}

/// Where a picture cut out of the window is written, and what it is cut by.
struct Cut<'a> {
    /// The folder written into.
    folder: &'a Path,
    /// The name of the picture, without `.png`.
    name: &'a str,
    /// The part of the window cut out, points.
    clear: ScreenRect,
}

/// A PART OF THE WINDOW as the last frame laid it out, drawn at the density of the pictures, cut by `cut.clear`, halved
/// and written as `<name>.png` into the folder of `cut`.
fn write_cut(driver: &mut Driver, cut: &Cut<'_>) -> Result<(), String> {
    let Cut { folder, name, clear } = *cut;
    driver.settle().map_err(said)?;
    let shot = driver.harness().window_picture().map_err(said)?;
    // a view a graphics card paints is left out of the processor's picture of the window: none is written empty
    if shot.left_out > 0 {
        return Err(format!("{} meshes of the window are painted by the graphics card and left out", shot.left_out));
    }
    let window = shot.picture;
    let whole = window.size();
    // the window is drawn at the pixels a point of [`DENSITY`]
    let scale = DRAWN_AT;
    let pixel = |points: f64, most: u32| {
        grid_cell(points * scale, CellSide::UNIT).and_then(|cells| u32::try_from(cells).ok()).map(|at| at.min(most))
    };
    let left = pixel(clear.min.x, whole.width).ok_or("the view lies off the window")?;
    let top = pixel(clear.min.y, whole.height).ok_or("the view lies off the window")?;
    let right = pixel(clear.max.x, whole.width).ok_or("the view lies off the window")?;
    let bottom = pixel(clear.max.y, whole.height).ok_or("the view lies off the window")?;
    let mut pixels = Vec::new();
    for row in top..bottom {
        for column in left..right {
            pixels.push(window.at(PixelAt { column, row }).ok_or("a pixel off the window")?);
        }
    }
    let size = PixelSize { width: right.saturating_sub(left), height: bottom.saturating_sub(top) };
    let halved = Factor::new(2).ok_or("no factor of two")?;
    let png = Picture::new(size, pixels).and_then(|cut| cut.downscale(halved).png()).map_err(said)?;
    std::fs::create_dir_all(folder).map_err(said)?;
    std::fs::write(folder.join(format!("{name}.png")), png).map_err(said)
}

/// THE WHOLE WINDOW as the last frame laid it out, drawn at the density of the pictures and halved, written as
/// `<name>.png` into `folder`: the cut of the whole screen of the program.
fn write_window(driver: &mut Driver, folder: &Path, name: &str) -> Result<(), String> {
    let max = ScreenPoint { x: f64::from(SCREEN.width), y: f64::from(SCREEN.height) };
    write_cut(driver, &Cut { folder, name, clear: ScreenRect { min: ScreenPoint { x: 0.0, y: 0.0 }, max } })
}

/// The view fitted to what is shown, as **View -> Fit the view** fits it, then brought closer a line of the wheel at a
/// time until the model takes [`CLOSE_SHARE`] of the view clear of the panels - the fit frames it in the whole window
/// with the margin of the view, a third of the view across - and the pointer taken off the model.
fn fitted(driver: &mut Driver) -> Result<(), String> {
    let view = driver.say(qymcad_phrase::key!("menu-view"));
    let fit = driver.say(qymcad_phrase::key!("menu-fit-view"));
    driver.menu_words(&[view, fit]).map_err(said)?;
    driver.settle().map_err(said)?;
    let clear = driver.view().map_err(said)?.clear;
    let middle = ScreenPoint { x: clear.min.x.midpoint(clear.max.x), y: clear.min.y.midpoint(clear.max.y) };
    for _line in 0..MOST_LINES {
        if share_of_view(driver)? >= CLOSE_SHARE {
            break;
        }
        driver.wheel(qymcad_ui::pos_of(middle), 1.0).map_err(said)?;
    }
    // the pointer left resting on the model lights what is under it: it is taken off to a corner of the view
    pointer_off(driver)
}

/// The view taken back from its middle by `lines` of the wheel, for what the fit leaves out: a datum plane, a part that
/// moves past the fitted state.
fn taken_back(driver: &mut Driver, lines: u32) -> Result<(), String> {
    let clear = driver.view().map_err(said)?.clear;
    let middle = ScreenPoint { x: clear.min.x.midpoint(clear.max.x), y: clear.min.y.midpoint(clear.max.y) };
    for _line in 0..lines {
        driver.wheel(qymcad_ui::pos_of(middle), -1.0).map_err(said)?;
    }
    Ok(())
}

/// The pointer taken off the model to the lower left corner of the view clear of the panels, where it lights nothing.
fn pointer_off(driver: &mut Driver) -> Result<(), String> {
    let clear = driver.view().map_err(said)?.clear;
    let corner = ScreenPoint { x: clear.min.x + OFF_MODEL, y: clear.max.y - OFF_MODEL };
    driver.move_to(qymcad_ui::pos_of(corner));
    driver.settle().map_err(said)
}

/// How much of the view clear of the panels the box of what is shown takes on screen: the larger of its shares across
/// and down.
fn share_of_view(driver: &mut Driver) -> Result<f64, String> {
    let view = driver.view().map_err(said)?;
    // a scene with nothing to frame is as close as it gets
    let Some(Span3 { min, max }) = scene_bounds(&view.scene, BoundsOf::All) else { return Ok(CLOSE_SHARE) };
    let corners = [min.x, max.x].into_iter().flat_map(|x| {
        [min.y, max.y].into_iter().flat_map(move |y| [min.z, max.z].into_iter().map(move |z| Point3 { x, y, z }))
    });
    let seen: Vec<ScreenPoint> = corners.map(|corner| view.camera.project(corner).screen).collect();
    let spread = |of: fn(&ScreenPoint) -> f64| {
        let low = seen.iter().map(of).fold(f64::INFINITY, f64::min);
        let high = seen.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
        high - low
    };
    let across = spread(|point| point.x) / (view.clear.max.x - view.clear.min.x);
    let down = spread(|point| point.y) / (view.clear.max.y - view.clear.min.y);
    Ok(across.max(down))
}

fn said(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}
