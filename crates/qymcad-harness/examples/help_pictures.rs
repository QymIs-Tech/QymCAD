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
    CheckHome, Corners, Driver, End, Fixture, Machine, NewDoc, Only, PointAnswer, Tier, ToolUse, Typed, WindowDensity,
    circle, extrude, lines, plane_xy, plane_xz, rectangle, run_contract_only, select_rows, sketch_on,
};
use qymcad_math::{Point2, Point3, Span3};
use qymcad_raster::{Factor, Picture, PixelAt, PixelSize};
use qymcad_scene::{BoundsOf, scene_bounds};
use qymcad_tool::{
    Aim, ChoiceKey, Code, ContractPoint, FieldKey, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, ToolContract, code,
};
use qymcad_value::{CellSide, grid_cell};
use qymcad_view::ScreenPoint;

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
    /// Frames a function draws and writes itself into the folder it is given, answering how many.
    Film(fn(&mut Driver, &Path) -> Result<usize, String>),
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

/// How far in from the lower left corner of the view the pointer is left, points: off the model of every scene, which
/// the fit centres.
const OFF_MODEL: f64 = 8.0;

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
    Shot { picture: "tool-box-assembly", take: Take::Reached(pattern_in_hand) },
    Shot { picture: "scheme-dracula", take: Take::Window(|d| painted(d, qymcad_phrase::key!("scheme-dracula"))) },
    Shot { picture: "scheme-alucard", take: Take::Window(|d| painted(d, qymcad_phrase::key!("scheme-alucard"))) },
    Shot { picture: "assembly-external-refs", take: Take::Reached(neighbours_top_extruded) },
    Shot { picture: "assembly-components", take: Take::Reached(post_on_plate) },
    Shot { picture: "assembly-joint", take: Take::Reached(post_on_plate) },
    Shot { picture: "assembly-array", take: used("assembly", code!("comp-pattern")) },
    Shot { picture: "datum-plane", take: used("part", code!("datum-plane")) },
    Shot { picture: "measure", take: used("part", code!("measure")) },
    Shot { picture: "part-array-circular", take: Take::Reached(eight_about_z) },
    Shot { picture: "part-array-linear", take: Take::Reached(block_in_a_grid) },
    Shot { picture: "part-chamfer", take: used("part", code!("chamfer")) },
    Shot { picture: "part-hole", take: used("part", code!("hole")) },
    Shot { picture: "part-loft", take: Take::Reached(square_to_circle) },
    Shot { picture: "part-mirror", take: Take::Reached(plate_mirrored) },
    Shot { picture: "part-move-body", take: Take::Reached(block_with_its_gizmo) },
    Shot { picture: "part-offset-surface", take: used("part", code!("offset-surface")) },
    Shot { picture: "part-primitives", take: Take::Reached(box_and_cylinder) },
    Shot { picture: "part-recognise", take: used("part", code!("recognise")) },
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
    Shot { picture: "part-boolean", take: Take::BeforeAfter(of("part", code!("boolean"))) },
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
                // a window opened for a picture stays open over the next scene: the program is started afresh
                if matches!(shot.take, Take::Window(_)) {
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

/// The tool applied on its contract's fixture and picks at each value of `growth`, the largest first: the view fitted on
/// it and held for the rest, so the frames show the part grow rather than three pictures of one size; each frame undone
/// before the next.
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

/// Two blocks in an assembly, the second stepped into with its neighbours in context, its extrusion taken and the top
/// of the first clicked, 5 and Enter: the extrusion of the second stands on a face of the first by an external
/// reference, the first shown beside it in context.
fn neighbours_top_extruded(driver: &mut Driver) -> Result<(), String> {
    Fixture::TwoBlocksInAssembly.build(driver).map_err(said)?;
    let second = driver.root_parts().map_err(said)?.get(1).copied().ok_or("no second block")?;
    driver.open_row(AnyId::Component(second)).map_err(said)?;
    let switch = driver.say(qymcad_phrase::key!("wb-in-context"));
    driver.press_words(&switch).map_err(said)?;
    driver.settle().map_err(said)?;
    let extrude = driver.tool("part", code!("extrude")).map_err(said)?;
    driver.take(&extrude).map_err(said)?;
    driver.click_aim(&Aim::Face(FIRST_TOP)).map_err(said)?;
    driver.settle().map_err(said)?;
    driver.type_field(&FieldKey::of(code!("length")), "5").map_err(said)?;
    driver.enter().map_err(said)?;
    driver.settle().map_err(said)
}

/// THE 3D VIEW AS THE WINDOW SHOWS IT - the model with the glyphs, the handles and the boxes drawn over it - cut out of
/// a picture of the whole window by the part of the view no panel covers, and written as `<name>.png` into `folder`.
fn write_view(driver: &mut Driver, folder: &Path, name: &str) -> Result<(), String> {
    driver.settle().map_err(said)?;
    let clear = driver.view().map_err(said)?.clear;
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

/// A point of the top of [`Fixture::Block`] off the hole of [`Fixture::BlockWithHole`].
const PLATE_TOP: Point3 = Point3 { x: 8.0, y: 6.0, z: 10.0 };

/// The middle of the right face of [`Fixture::Block`], the face x = 40.
const PLATE_RIGHT: Point3 = Point3 { x: 40.0, y: 15.0, z: 5.0 };

/// The block drilled through, mirrored about its right face as a new body: the plate with its hole and its reflection,
/// one feature.
fn plate_mirrored(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockWithHole.build(driver).map_err(said)?;
    let tool = driver.tool("part", code!("mirror")).map_err(said)?;
    let using = ToolUse {
        end: End::Enter,
        ..ToolUse::of(tool, vec![Aim::Face(PLATE_TOP), Aim::Face(PLATE_RIGHT)], Vec::new())
    };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// The block patterned three along X, 55 apart, and two along Y, 45 apart, every copy a body of its own: a grid of 3 x 2.
fn block_in_a_grid(driver: &mut Driver) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    let tool = driver.tool("part", code!("array-linear")).map_err(said)?;
    let second = SwitchIs { key: SwitchKey::of(code!("second")), is: Lit::On };
    let values = vec![
        Typed::number(code!("copies"), 3.0),
        Typed::number(code!("step-x"), 55.0),
        Typed::number(code!("copies-2"), 2.0),
        Typed::number(code!("step-2-y"), 45.0),
    ];
    let using =
        ToolUse { switches: vec![second], end: End::Enter, ..ToolUse::of(tool, vec![Aim::Face(FIRST_TOP)], values) };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// A rectangle 18 x 13 on XZ standing 7 above the X axis, turned 270° about X: a ring with a quarter left open,
/// as the article shows a profile away from the axis.
fn ring_turned(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    sketch_on(driver, plane_xz()).map_err(said)?;
    rectangle(driver, Corners { from: Point2 { x: -9.0, y: 7.0 }, to: Point2 { x: 9.0, y: 20.0 } }).map_err(said)?;
    driver.finish_open().map_err(said)?;
    let sketch = driver.last_node(Some(FeatureCode::Sketch)).map_err(said)?;
    driver.select_row(sketch).map_err(said)?;
    let tool = driver.tool("part", code!("revolve")).map_err(said)?;
    // the first axis of the sheet of XZ lies along the world's X, which the profile stands off
    let about_x = ModeIs { group: ModeKey::of(code!("sheet-axis")), choice: ChoiceKey::of(code!("first-axis")) };
    let using = ToolUse {
        modes: vec![about_x],
        end: End::Enter,
        ..ToolUse::of(tool, Vec::new(), vec![Typed::number(code!("angle"), 270.0)])
    };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// A square 30 across on XY and a circle R11 on a datum plane 34 above it, lofted: the transition from a square
/// at the bottom to a circle at the top in one operation.
fn square_to_circle(driver: &mut Driver) -> Result<(), String> {
    lofted(driver, Vec::new())?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// The square and the circle of [`square_to_circle`] lofted with the modes `modes` of the loft.
fn lofted(driver: &mut Driver, modes: Vec<ModeIs>) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    sketch_on(driver, plane_xy()).map_err(said)?;
    rectangle(driver, Corners { from: Point2 { x: -15.0, y: -15.0 }, to: Point2 { x: 15.0, y: 15.0 } })
        .map_err(said)?;
    driver.finish_open().map_err(said)?;
    let lower = driver.last_node(Some(FeatureCode::Sketch)).map_err(said)?;
    let datum = driver.tool("part", code!("datum-plane")).map_err(said)?;
    driver.use_tool(&ToolUse::of(datum, vec![plane_xy()], vec![Typed::number(code!("offset"), 34.0)])).map_err(said)?;
    let plane = driver.last_node(None).map_err(said)?;
    let words = driver.row_words(plane).map_err(said)?;
    sketch_on(driver, Aim::Named(words)).map_err(said)?;
    circle(driver, Point2 { x: 0.0, y: 0.0 }, 11.0).map_err(said)?;
    driver.finish_open().map_err(said)?;
    let upper = driver.last_node(Some(FeatureCode::Sketch)).map_err(said)?;
    select_rows(driver, &[lower, upper]).map_err(said)?;
    let tool = driver.tool("part", code!("loft")).map_err(said)?;
    driver.use_tool(&ToolUse { modes, end: End::Enter, ..ToolUse::of(tool, Vec::new(), Vec::new()) }).map_err(said)
}

/// A point of the side of the loft of [`square_to_circle`], halfway up its side facing +X.
const LOFT_SIDE: Point3 = Point3 { x: 13.0, y: 0.0, z: 17.0 };

/// The loft of [`square_to_circle`] made a surface, then thickened 2 outwards: a wall grown from a surface, the plate
/// standing alone, as the part has no solid to weld it to.
fn surface_thickened(driver: &mut Driver) -> Result<(), String> {
    let surface = ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("surface")) };
    lofted(driver, vec![surface])?;
    let tool = driver.tool("part", code!("thicken")).map_err(said)?;
    let using = ToolUse {
        end: End::Enter,
        ..ToolUse::of(tool, vec![Aim::Face(LOFT_SIDE)], vec![Typed::number(code!("value"), 2.0)])
    };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// The block with the gizmo of its move in hand: its arrows and rings stand at the middle of the body.
fn block_with_its_gizmo(driver: &mut Driver) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    fitted(driver)?;
    let tool = driver.tool("part", code!("gizmo-step")).map_err(said)?;
    let using = ToolUse { end: End::InHand, ..ToolUse::of(tool, vec![Aim::Face(FIRST_TOP)], Vec::new()) };
    driver.use_tool(&using).map_err(said)?;
    // the click that took the gizmo left the pointer on the block: it is taken off again
    let clear = driver.view().map_err(said)?.clear;
    driver.move_to(qymcad_ui::pos_of(ScreenPoint { x: clear.min.x + OFF_MODEL, y: clear.max.y - OFF_MODEL }));
    driver.settle().map_err(said)
}

/// A circle 10 across on XY swept along a path on XZ that rises 30 and bends off 26 across and 14 up: a round section run along a
/// path with a bend.
fn round_along_a_bend(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    sketch_on(driver, plane_xy()).map_err(said)?;
    circle(driver, Point2 { x: 0.0, y: 0.0 }, 5.0).map_err(said)?;
    driver.finish_open().map_err(said)?;
    let profile = driver.last_node(Some(FeatureCode::Sketch)).map_err(said)?;
    sketch_on(driver, plane_xz()).map_err(said)?;
    let bend = [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 0.0, y: 30.0 }, Point2 { x: 26.0, y: 44.0 }];
    lines(driver, &bend).map_err(said)?;
    driver.finish_open().map_err(said)?;
    let path = driver.last_node(Some(FeatureCode::Sketch)).map_err(said)?;
    select_rows(driver, &[profile, path]).map_err(said)?;
    let tool = driver.tool("part", code!("sweep")).map_err(said)?;
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(tool, Vec::new(), Vec::new()) }).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// A block 14 x 10 x 6 standing 26 to 40 off the Z axis, patterned eight times about the Z axis of the part.
fn eight_about_z(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    sketch_on(driver, plane_xy()).map_err(said)?;
    rectangle(driver, Corners { from: Point2 { x: 26.0, y: -5.0 }, to: Point2 { x: 40.0, y: 5.0 } }).map_err(said)?;
    driver.finish_open().map_err(said)?;
    extrude(driver, 6.0).map_err(said)?;
    let tool = driver.tool("part", code!("array-circular")).map_err(said)?;
    let values = vec![Typed::number(code!("copies"), 8.0), Typed::number(code!("angle"), 360.0)];
    let top = Point3 { x: 33.0, y: 0.0, z: 6.0 };
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(tool, vec![Aim::Face(top)], values) }).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// A box 30 x 30 x 20 and beside it a cylinder R12, 26 high: two of the six primitives, a body each from sizes alone.
fn box_and_cylinder(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    let cube = driver.tool("part", code!("box")).map_err(said)?;
    let sizes = vec![
        Typed::number(code!("width"), 30.0),
        Typed::number(code!("depth"), 30.0),
        Typed::number(code!("height"), 20.0),
    ];
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(cube, Vec::new(), sizes) }).map_err(said)?;
    let cylinder = driver.tool("part", code!("cylinder")).map_err(said)?;
    let sizes = vec![
        Typed::number(code!("radius"), 12.0),
        Typed::number(code!("height"), 26.0),
        Typed::number(code!("shift-x"), 55.0),
        Typed::number(code!("shift-y"), 15.0),
    ];
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(cylinder, Vec::new(), sizes) }).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// A new part with a sketch open on XY, nothing drawn.
fn sketch_open(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    sketch_on(driver, plane_xy()).map_err(said)
}

/// A sketch open on XY with `draw` drawn on it, the view fitted: a still of a sketch.
fn sketched(driver: &mut Driver, draw: fn(&mut Driver) -> Result<(), String>) -> Result<(), String> {
    sketch_open(driver)?;
    draw(driver)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// How far the scenes of a sketch stand off the origin of the sheet: a curve laid along an axis of the sheet hides
/// under it, and a click there takes the axis.
const OFF_AXES: Point2 = Point2 { x: 45.0, y: 40.0 };

/// A point of a sketch scene, off the axes by [`OFF_AXES`].
const fn p(x: f64, y: f64) -> Point2 {
    Point2 { x: x + OFF_AXES.x, y: y + OFF_AXES.y }
}

/// A place of the sheet of a sketch scene.
const fn at(x: f64, y: f64) -> Aim {
    Aim::Sheet(p(x, y))
}

/// The sketch tool `tool` laid by `picks` and put down.
fn drawn_by(driver: &mut Driver, tool: Code, picks: Vec<Aim>) -> Result<(), String> {
    let id = driver.tool("sketch", tool).map_err(said)?;
    driver.use_tool(&ToolUse::drawn(id, picks)).map_err(said)
}

/// The sketch tool `tool` taken on `picks` with `values`, applied by Enter.
fn applied_by(driver: &mut Driver, tool: Code, picks: Vec<Aim>, values: Vec<Typed>) -> Result<(), String> {
    let id = driver.tool("sketch", tool).map_err(said)?;
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(id, picks, values) }).map_err(said)
}

/// A rectangle of the sheet between two corners.
fn rect(driver: &mut Driver, from: Point2, to: Point2) -> Result<(), String> {
    rectangle(driver, Corners { from, to }).map_err(said)
}

fn polyline(driver: &mut Driver) -> Result<(), String> {
    let points = [p(-30.0, -14.0), p(-6.0, 16.0), p(16.0, -6.0), p(32.0, 12.0)];
    lines(driver, &points).map_err(said)
}

fn rectangle_alone(driver: &mut Driver) -> Result<(), String> {
    rect(driver, p(-28.0, -18.0), p(28.0, 18.0))
}

fn circle_alone(driver: &mut Driver) -> Result<(), String> {
    circle(driver, p(0.0, 0.0), 20.0).map_err(said)
}

fn arc_down(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("arc"), vec![at(0.0, -8.0), at(-22.0, -8.0), at(22.0, -8.0)])
}

fn spline_alone(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("spline"), vec![at(-30.0, -6.0), at(-12.0, 16.0), at(8.0, -14.0), at(30.0, 8.0)])
}

fn hexagon(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("polygon"), vec![at(0.0, 0.0), at(22.0, 0.0)])
}

fn slot_alone(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("slot"), vec![at(-16.0, 0.0), at(16.0, 0.0), at(16.0, 9.0)])
}

fn ellipse_alone(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("ellipse"), vec![at(0.0, 0.0), at(26.0, 0.0), at(0.0, 14.0)])
}

fn rectangle_and_circle(driver: &mut Driver) -> Result<(), String> {
    // drawn as a closed chain of lines, the auto constraints lay a level or an upright on each side with its glyph -
    // the sides of the rectangle tool hold their own constraints and show none
    let corners = [p(-26.0, -18.0), p(26.0, -18.0), p(26.0, 18.0), p(-26.0, 18.0), p(-26.0, -18.0)];
    lines(driver, &corners).map_err(said)?;
    circle(driver, p(0.0, 0.0), 9.0).map_err(said)
}

/// A line of the sheet drawn as construction, by the tick of the drawing tool.
fn construction_line(driver: &mut Driver, from: Point2, to: Point2) -> Result<(), String> {
    let id = driver.tool("sketch", code!("line")).map_err(said)?;
    let tick = SwitchIs { key: SwitchKey::of(code!("construction")), is: Lit::On };
    let using = ToolUse { switches: vec![tick], ..ToolUse::drawn(id.clone(), vec![Aim::Sheet(from), Aim::Sheet(to)]) };
    driver.use_tool(&using).map_err(said)?;
    // the tick is remembered for the next drawing: it is let go, or every sketch after this one is drawn dashed
    let off = SwitchIs { key: SwitchKey::of(code!("construction")), is: Lit::Off };
    driver
        .use_tool(&ToolUse { switches: vec![off], end: End::InHand, ..ToolUse::of(id, Vec::new(), Vec::new()) })
        .map_err(said)?;
    driver.escape().map_err(said)
}

fn circles_on_a_centre_line(driver: &mut Driver) -> Result<(), String> {
    circle(driver, p(-18.0, 0.0), 8.0).map_err(said)?;
    circle(driver, p(18.0, 0.0), 8.0).map_err(said)?;
    construction_line(driver, p(-18.0, 0.0), p(18.0, 0.0))
}

fn mirrored_halves(driver: &mut Driver) -> Result<(), String> {
    for side in [-1.0, 1.0] {
        let points = [p(side * 8.0, -16.0), p(side * 8.0, 6.0), p(side * 26.0, 16.0)];
        lines(driver, &points).map_err(said)?;
    }
    construction_line(driver, p(0.0, -22.0), p(0.0, 22.0))
}

fn points_for_holes(driver: &mut Driver) -> Result<(), String> {
    rect(driver, p(-28.0, -18.0), p(28.0, 18.0))?;
    let corners = [at(-18.0, -10.0), at(18.0, -10.0), at(18.0, 10.0), at(-18.0, 10.0)];
    drawn_by(driver, code!("point"), corners.to_vec())?;
    for centre in [p(-18.0, -10.0), p(18.0, -10.0), p(18.0, 10.0), p(-18.0, 10.0)] {
        circle(driver, centre, 3.0).map_err(said)?;
    }
    Ok(())
}

/// "QYM CAD" 22 high placed at the left of the sheet: real outlines of the letters, closed curves of the sketch.
fn lettering(driver: &mut Driver) -> Result<(), String> {
    let id = driver.tool("sketch", code!("text")).map_err(said)?;
    driver.take(&id).map_err(said)?;
    driver.type_field(&FieldKey::of(code!("words")), "QYM CAD").map_err(said)?;
    driver.type_field(&FieldKey::of(code!("height")), "22").map_err(said)?;
    driver.click_aim(&at(-34.0, -8.0)).map_err(said)?;
    driver.settle().map_err(said)
}

/// The curves through `on` selected together, the first alone and each next with Shift, as a person selects them.
fn selected_curves(driver: &mut Driver, on: &[Point2]) -> Result<(), String> {
    for (place, point) in on.iter().enumerate() {
        let at = driver.aim(&Aim::OnCurve(*point)).map_err(said)?;
        if place == 0 {
            driver.click(at).map_err(said)?;
        } else {
            driver.click_holding(at, egui::Modifiers::SHIFT).map_err(said)?;
        }
    }
    Ok(())
}

fn small_rectangle(driver: &mut Driver) -> Result<(), String> {
    rect(driver, p(-30.0, -6.0), p(-14.0, 6.0))
}

/// The four sides of the small rectangle selected and copied from its lower left corner 30 to the right.
fn copied_aside(driver: &mut Driver) -> Result<(), String> {
    selected_curves(driver, &[p(-22.0, -6.0), p(-14.0, 0.0), p(-22.0, 6.0), p(-30.0, 0.0)])?;
    drawn_by(driver, code!("copy"), vec![at(-30.0, -6.0), at(0.0, -6.0)])
}

fn crossing_lines(driver: &mut Driver) -> Result<(), String> {
    lines(driver, &[p(-30.0, 0.0), p(30.0, 0.0)]).map_err(said)?;
    lines(driver, &[p(10.0, -20.0), p(10.0, 20.0)]).map_err(said)
}

fn tail_trimmed(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("trim"), vec![Aim::OnCurve(p(25.0, 0.0))])
}

fn broken_at_the_crossing(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("break"), vec![Aim::OnCurve(p(10.0, 0.0))])
}

fn offset_rectangle(driver: &mut Driver) -> Result<(), String> {
    circle(driver, p(0.0, 0.0), 15.0).map_err(said)
}

fn offset_inwards(driver: &mut Driver) -> Result<(), String> {
    // the contour clicked on its line, then the side the copy goes to: inside
    let picks = vec![at(15.0, 0.0), at(5.0, 0.0)];
    applied_by(driver, code!("offset"), picks, vec![Typed::number(code!("distance"), 6.0)])
}

fn short_of_its_neighbour(driver: &mut Driver) -> Result<(), String> {
    lines(driver, &[p(-6.0, -20.0), p(-6.0, 20.0)]).map_err(said)?;
    lines(driver, &[p(-30.0, 0.0), p(-16.0, 0.0)]).map_err(said)
}

fn extended(driver: &mut Driver) -> Result<(), String> {
    // the first click takes the line by its end, the second applies
    let end = Aim::OnCurve(p(-17.0, 0.0));
    drawn_by(driver, code!("extend"), vec![end.clone(), end])
}

fn corner_rectangle(driver: &mut Driver) -> Result<(), String> {
    rect(driver, p(-26.0, -17.0), p(26.0, 17.0))
}

fn corners_rounded(driver: &mut Driver) -> Result<(), String> {
    let id = driver.tool("sketch", code!("corner")).map_err(said)?;
    let all = SwitchIs { key: SwitchKey::of(code!("all-corners")), is: Lit::On };
    let using = ToolUse {
        switches: vec![all],
        end: End::Enter,
        ..ToolUse::of(id, vec![at(-26.0, -17.0)], vec![Typed::number(code!("radius"), 8.0)])
    };
    driver.use_tool(&using).map_err(said)
}

fn rectangle_and_circle_drawn(driver: &mut Driver) -> Result<(), String> {
    rect(driver, p(-26.0, -17.0), p(26.0, 17.0))?;
    circle(driver, p(0.0, 0.0), 9.0).map_err(said)
}

fn circle_deleted(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("delete"), vec![Aim::OnCurve(p(9.0, 0.0))])
}

fn rectangle_to_dimension(driver: &mut Driver) -> Result<(), String> {
    rect(driver, p(-25.0, -18.0), p(25.0, 18.0))
}

fn dimensioned(driver: &mut Driver) -> Result<(), String> {
    applied_by(driver, code!("dim"), vec![Aim::OnCurve(p(0.0, -18.0)), at(0.0, -26.0)], Vec::new())?;
    applied_by(driver, code!("dim"), vec![Aim::OnCurve(p(-25.0, 0.0)), at(-33.0, 0.0)], Vec::new())
}

/// Two, four and six circles in a row in one sketch, the six laid first and the view fitted on them and held, each
/// undone before the next: one number changes, not the drawing.
fn circles_two_four_six(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    sketch_open(driver)?;
    circle(driver, p(-25.0, 0.0), 4.0).map_err(said)?;
    for (place, (frame, copies)) in [(2, 6.0), (1, 4.0), (0, 2.0)].into_iter().enumerate() {
        circles_in_a_row(driver, copies)?;
        if place == 0 {
            fitted(driver)?;
        }
        write_view(driver, frames, &format!("{frame:02}"))?;
        driver.undo().map_err(said)?;
    }
    Ok(3)
}

/// The circle R4 of the row patterned along X ten apart, `copies` of it.
fn circles_in_a_row(driver: &mut Driver, copies: f64) -> Result<(), String> {
    let values = vec![Typed::number(code!("count"), copies), Typed::number(code!("spacing"), 10.0)];
    applied_by(driver, code!("pattern-linear"), vec![Aim::OnCurve(p(-21.0, 0.0))], values)
}

/// The block drilled through, the view fitted: the window as a person sees it with a part open.
fn part_in_the_window(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockWithHole.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// The block with a boss and a bore down it: a sketch, an extrusion and the operations on it in the tree.
fn part_of_three_steps(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockWithBossAndBore.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// The part of [`part_in_the_window`] with a window opened by the menus `way` - the title of the bar, then each item -
/// named by their catalogue keys.
fn part_with(driver: &mut Driver, way: &[qymcad_phrase::Key]) -> Result<(), String> {
    part_in_the_window(driver)?;
    driver.menu(way).map_err(said)?;
    driver.settle().map_err(said)
}

/// The part of [`part_in_the_window`] with the window of the parameters opened from the path bar.
fn parameters_open(driver: &mut Driver) -> Result<(), String> {
    part_in_the_window(driver)?;
    let words = driver.say(qymcad_phrase::key!("wb-params"));
    driver.press_words(&words).map_err(said)?;
    driver.settle().map_err(said)
}

/// The block, its extrusion reopened by a double click on its row: the box of the extrusion at the tip of its arrow.
fn extrusion_reopened(driver: &mut Driver) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    let extrusion = driver.last_node(Some(FeatureCode::Prism)).map_err(said)?;
    driver.open_row(extrusion).map_err(said)?;
    driver.settle().map_err(said)
}

/// A rectangle just drawn, the tool still in hand: its box with the width and the height.
fn rectangle_in_hand(driver: &mut Driver) -> Result<(), String> {
    sketch_open(driver)?;
    let id = driver.tool("sketch", code!("rect")).map_err(said)?;
    let using = ToolUse { end: End::InHand, ..ToolUse::of(id, vec![at(-25.0, -15.0), at(25.0, 15.0)], Vec::new()) };
    driver.use_tool(&using).map_err(said)?;
    fitted(driver)
}

/// The block with its linear pattern in hand: the box of the pattern by the picks, Direction 1 open, Direction 2
/// folded.
fn pattern_in_hand(driver: &mut Driver) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    let id = driver.tool("part", code!("array-linear")).map_err(said)?;
    let using = ToolUse { end: End::InHand, ..ToolUse::of(id, vec![Aim::Face(FIRST_TOP)], Vec::new()) };
    driver.use_tool(&using).map_err(said)?;
    driver.settle().map_err(said)
}

/// How far right of its name in the list of pages the page of the panels is scrolled over, points.
const PAGE_RIGHT: f32 = 300.0;

/// The lines of the wheel that bring the buttons of the bar into the page of the panels.
const PAGE_LINES: f32 = 20.0;

/// The settings at the page of the panels, the buttons of the bar of the workbench named by `bench` unfolded: its fold
/// is the one of that name in the page, right of the list of the pages, which names a page of the workbench too.
fn buttons_of(driver: &mut Driver, bench: qymcad_phrase::Key) -> Result<(), String> {
    part_with(driver, &[qymcad_phrase::key!("menu-windows"), qymcad_phrase::key!("win-settings")])?;
    driver.press(qymcad_phrase::key!("settings-sec-panels")).map_err(said)?;
    // the buttons of the bar stand below the fold of the page: it is scrolled down to them by the wheel over the page
    let page = driver.place_of(&driver.say(qymcad_phrase::key!("settings-sec-panels"))).map_err(said)?;
    let over = egui::pos2(page.x + PAGE_RIGHT, page.y);
    driver.wheel(over, -PAGE_LINES).map_err(said)?;
    let name = driver.say(bench);
    let fold = driver
        .widgets(&name)
        .into_iter()
        .filter_map(|node| node.bounds)
        .max_by(|a, b| a.center().x.total_cmp(&b.center().x))
        .ok_or("the fold of the workbench is not on the page")?;
    driver.click(fold.center()).map_err(said)?;
    // the list unfolded runs on below the page: scrolled on to show it
    driver.wheel(over, -PAGE_LINES).map_err(said)?;
    driver.settle().map_err(said)
}

/// The part of [`part_in_the_window`] in the scheme named `scheme`, chosen on the page of the appearance and the
/// settings closed: a scheme that paints the whole program.
fn painted(driver: &mut Driver, scheme: qymcad_phrase::Key) -> Result<(), String> {
    part_with(driver, &[qymcad_phrase::key!("menu-windows"), qymcad_phrase::key!("win-settings")])?;
    let page = driver.say(qymcad_phrase::key!("settings-sec-appearance"));
    driver.press_words(&page).map_err(said)?;
    let name = driver.say(scheme);
    driver.press_words(&name).map_err(said)?;
    driver.escape().map_err(said)?;
    driver.settle().map_err(said)
}

/// THE WHOLE WINDOW as the last frame laid it out, drawn at the density of the pictures and halved, written as
/// `<name>.png` into `folder`.
fn write_window(driver: &mut Driver, folder: &Path, name: &str) -> Result<(), String> {
    driver.settle().map_err(said)?;
    let shot = driver.harness().window_picture().map_err(said)?;
    if shot.left_out > 0 {
        return Err(format!("{} meshes of the window are painted by the graphics card and left out", shot.left_out));
    }
    let halved = Factor::new(2).ok_or("no factor of two")?;
    let png = shot.picture.downscale(halved).png().map_err(said)?;
    std::fs::create_dir_all(folder).map_err(said)?;
    std::fs::write(folder.join(format!("{name}.png")), png).map_err(said)
}

/// A point of the lower rim of the shaft of [`Fixture::BlockAndShaftInAssembly`], on the side the home view sees.
const SHAFT_FOOT: Point3 = Point3 { x: 70.0, y: 10.0, z: 0.0 };

/// The block and the shaft, the shaft stood on the middle of the block's top by a revolute joint - the rim of its foot
/// clicked, so the anchor is the centre of the round - and the view fitted: the plate grounded by the first joint, the
/// post turning on it, the glyphs of both drawn.
fn post_on_plate(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockAndShaftInAssembly.build(driver).map_err(said)?;
    let tool = driver.tool("assembly", code!("joint")).map_err(said)?;
    let revolute = ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(code!("revolute")) };
    let using = ToolUse {
        modes: vec![revolute],
        end: End::Enter,
        ..ToolUse::of(tool, vec![Aim::Face(FIRST_TOP), Aim::Edge(SHAFT_FOOT)], Vec::new())
    };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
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
