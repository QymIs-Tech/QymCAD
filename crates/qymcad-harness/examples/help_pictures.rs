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
use qymcad_harness::{
    CheckHome, Driver, End, Fixture, Machine, Only, PointAnswer, Tier, ToolUse, Typed, WindowDensity, run_contract_only,
};
use qymcad_math::Point3;
use qymcad_raster::{Factor, Picture, PixelAt, PixelSize};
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
    /// Frames of the tool in hand on its fixture and picks, the first value of its contract grown over the frames: half,
    /// whole and one and a half of the typical value.
    Grown(ToolOf),
    /// Two frames: the fixture of the tool's contract, then its ordinary use applied.
    BeforeAfter(ToolOf),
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

/// The lines of the wheel that bring a fitted model closer for the help: measured on the hinges, whose fit left the
/// model a third of the view across.
const CLOSER: f32 = 4.0;

/// The shares of the typical value a grown animation shows, frame by frame.
const GROWTH: [f64; 3] = [0.5, 1.0, 1.5];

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
    Shot { picture: "assembly-external-refs", take: Take::Reached(neighbours_top_extruded) },
    Shot {
        picture: "assembly-components",
        take: Take::Reached(|d| Fixture::TwoBlocksInAssembly.build(d).map_err(said)),
    },
    Shot { picture: "assembly-joint", take: Take::Reached(post_on_plate) },
    Shot { picture: "assembly-array", take: used("assembly", code!("comp-pattern")) },
    Shot { picture: "datum-plane", take: used("part", code!("datum-plane")) },
    Shot { picture: "measure", take: used("part", code!("measure")) },
    Shot { picture: "part-array-circular", take: used("part", code!("array-circular")) },
    Shot { picture: "part-array-linear", take: Take::Reached(block_in_a_grid) },
    Shot { picture: "part-chamfer", take: used("part", code!("chamfer")) },
    Shot { picture: "part-hole", take: used("part", code!("hole")) },
    Shot { picture: "part-loft", take: used("part", code!("loft")) },
    Shot { picture: "part-mirror", take: Take::Reached(plate_mirrored) },
    Shot { picture: "part-move-body", take: used("part", code!("gizmo-step")) },
    Shot { picture: "part-offset-surface", take: used("part", code!("offset-surface")) },
    Shot { picture: "part-primitives", take: used("part", code!("box")) },
    Shot { picture: "part-recognise", take: used("part", code!("recognise")) },
    Shot { picture: "part-revolve", take: used("part", code!("revolve")) },
    Shot { picture: "part-shell", take: used("part", code!("shell")) },
    Shot { picture: "part-split-body", take: used("part", code!("split-body")) },
    Shot { picture: "part-split-face", take: used("part", code!("split-face")) },
    Shot { picture: "part-sweep", take: used("part", code!("sweep")) },
    Shot { picture: "part-thicken", take: used("part", code!("thicken")) },
    Shot { picture: "part-thread", take: used("part", code!("thread")) },
    Shot { picture: "part-trim", take: used("part", code!("trim")) },
    Shot { picture: "part-extrude", take: Take::Grown(of("part", code!("extrude"))) },
    Shot { picture: "part-fillet", take: Take::Grown(of("part", code!("fillet"))) },
    Shot { picture: "part-draft", take: Take::Grown(of("part", code!("draft"))) },
    Shot { picture: "part-push-face", take: Take::Grown(of("part", code!("push-face"))) },
    Shot { picture: "part-remove-face", take: Take::BeforeAfter(of("part", code!("remove-face"))) },
    Shot { picture: "part-boolean", take: Take::BeforeAfter(of("part", code!("boolean"))) },
    Shot { picture: "sketch-arc", take: used("sketch", code!("arc")) },
    Shot { picture: "sketch-circle", take: used("sketch", code!("circle")) },
    Shot { picture: "sketch-constraints", take: used("sketch", code!("constrain")) },
    Shot { picture: "sketch-construction", take: used("sketch", code!("construction")) },
    Shot { picture: "sketch-ellipse", take: used("sketch", code!("ellipse")) },
    Shot { picture: "sketch-line", take: used("sketch", code!("line")) },
    Shot { picture: "sketch-mirror", take: used("sketch", code!("mirror")) },
    Shot { picture: "sketch-point", take: used("sketch", code!("point")) },
    Shot { picture: "sketch-polygon", take: used("sketch", code!("polygon")) },
    Shot { picture: "sketch-project", take: used("sketch", code!("project")) },
    Shot { picture: "sketch-rect", take: used("sketch", code!("rect")) },
    Shot { picture: "sketch-slot", take: used("sketch", code!("slot")) },
    Shot { picture: "sketch-spline", take: used("sketch", code!("spline")) },
    Shot { picture: "sketch-text", take: used("sketch", code!("text")) },
    Shot { picture: "sketch-select", take: Take::Reached(|d| Fixture::RectangleSidePicked.build(d).map_err(said)) },
    Shot { picture: "sketch-array", take: Take::Grown(of("sketch", code!("pattern-linear"))) },
    Shot { picture: "sketch-break", take: Take::BeforeAfter(of("sketch", code!("break"))) },
    Shot { picture: "sketch-copy", take: Take::BeforeAfter(of("sketch", code!("copy"))) },
    Shot { picture: "sketch-corner", take: Take::BeforeAfter(of("sketch", code!("corner"))) },
    Shot { picture: "sketch-delete", take: Take::BeforeAfter(of("sketch", code!("delete"))) },
    Shot { picture: "sketch-dimensions", take: Take::BeforeAfter(of("sketch", code!("dim"))) },
    Shot { picture: "sketch-extend", take: Take::BeforeAfter(of("sketch", code!("extend"))) },
    Shot { picture: "sketch-offset", take: Take::BeforeAfter(of("sketch", code!("offset"))) },
    Shot { picture: "sketch-trim", take: Take::BeforeAfter(of("sketch", code!("trim"))) },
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
    for shot in SHOTS {
        if !only.is_empty() && !only.iter().any(|name| name == shot.picture) {
            continue;
        }
        let home = CheckHome::under(&homes, shot.picture).map_err(said)?;
        // drawn at twice the pixels and halved: smooth edges and sharp text
        let mut driver = Driver::start(Machine { density: DENSITY, ..Machine::of(home) }).map_err(said)?;
        match drawn(&mut driver, shot, &out) {
            Ok(frames) => drop(writeln!(stdout, "{}: {frames} picture(s)", shot.picture)),
            Err(why) => drop(writeln!(stdout, "{}: not drawn: {why}", shot.picture)),
        }
        driver.quit();
    }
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
        Take::BeforeAfter(tool) => {
            let contract = contract_of(driver, tool)?;
            Fixture::build_named(&contract.fixture, driver).map_err(said)?;
            driver.settle().map_err(said)?;
            write_view(driver, &frames, "00")?;
            ordinary_use(driver, tool)?;
            write_view(driver, &frames, "01")?;
            Ok(2)
        }
    }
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

/// The tool in hand on its contract's fixture and picks, the first typical value of its contract typed at each share of
/// [`GROWTH`] and the preview drawn as a frame; the tool let go after the last.
fn grown(driver: &mut Driver, tool: &ToolOf, frames: &Path) -> Result<usize, String> {
    let contract = contract_of(driver, tool)?;
    let grown = contract.typical.first().ok_or("the contract types no value")?;
    Fixture::build_named(&contract.fixture, driver).map_err(said)?;
    let using = ToolUse {
        tool: contract.tool.clone(),
        modes: Vec::new(),
        switches: Vec::new(),
        picks: contract.picks.clone(),
        values: Vec::new(),
        end: End::InHand,
    };
    driver.use_tool(&using).map_err(said)?;
    for (frame, share) in GROWTH.iter().enumerate() {
        let typed = Typed { field: grown.field.clone(), text: format!("{}", grown.typical * share) };
        driver.type_field(&typed.field, &typed.text).map_err(said)?;
        driver.settle().map_err(said)?;
        write_view(driver, frames, &format!("{frame:02}"))?;
    }
    driver.escape().map_err(said)?;
    Ok(GROWTH.len())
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

/// The block patterned three along X, 60 apart, and two along Y, 45 apart, every copy a body of its own: a grid of 3 x 2.
fn block_in_a_grid(driver: &mut Driver) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    let tool = driver.tool("part", code!("array-linear")).map_err(said)?;
    let second = SwitchIs { key: SwitchKey::of(code!("second")), is: Lit::On };
    let values = vec![
        Typed::number(code!("copies"), 3.0),
        Typed::number(code!("step-x"), 60.0),
        Typed::number(code!("copies-2"), 2.0),
        Typed::number(code!("step-2-y"), 45.0),
    ];
    let using =
        ToolUse { switches: vec![second], end: End::Enter, ..ToolUse::of(tool, vec![Aim::Face(FIRST_TOP)], values) };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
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

/// The view fitted to what is shown, as **View -> Fit the view** fits it, and brought closer.
fn fitted(driver: &mut Driver) -> Result<(), String> {
    let view = driver.say(qymcad_phrase::key!("menu-view"));
    let fit = driver.say(qymcad_phrase::key!("menu-fit-view"));
    driver.menu_words(&[view, fit]).map_err(said)?;
    driver.settle().map_err(said)?;
    // the fit frames the model in the whole window with the margin of the view; the help shows it closer, a few lines
    // of the wheel at the middle of the view clear of the panels
    let clear = driver.view().map_err(said)?.clear;
    let middle = ScreenPoint { x: clear.min.x.midpoint(clear.max.x), y: clear.min.y.midpoint(clear.max.y) };
    driver.wheel(qymcad_ui::pos_of(middle), CLOSER).map_err(said)?;
    // the pointer left resting on the model lights what is under it: it is taken off to a corner of the view
    let corner = ScreenPoint { x: clear.min.x + OFF_MODEL, y: clear.max.y - OFF_MODEL };
    driver.move_to(qymcad_ui::pos_of(corner));
    driver.settle().map_err(said)
}

fn said(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}
