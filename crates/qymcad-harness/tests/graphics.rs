//! What draws and what to draw with, on a machine offering graphics adapters whose last start died opening its
//! window. A binary of its own: the start before the check's runs in a process of its own, as a start that dies does,
//! so its run is over when the check's start reads it - a run of this process is alive by its lock until the process
//! ends.

use std::path::{Path, PathBuf};
use std::process::Command;

use qymcad::harness::{Harness, HarnessStart, ThisCopy};
use qymcad_harness::{CheckHome, Driver, Machine, MachineGraphics, SCREEN};
use qymcad_math::work::{WorkKind, done_here};
use qymcad_phrase::key;

use cards::adapters;

#[path = "../../qymcad-gpu/tests/common/mod.rs"]
mod cards;
#[expect(dead_code, reason = "the samples are shared whole with the probes of the session, compat and ops")]
#[path = "../../qymcad-session/tests/common/samples.rs"]
mod private_samples;

/// The variable naming the home of the start before, in the child process.
const CHILD_HOME: &str = "QYMCAD_GRAPHICS_CHILD_HOME";

/// An adapter a machine offers, as its probe found it: drawing with four samples.
fn offer(name: &str, backend: qymcad_settings::Backend) -> qymcad_diag::AdapterOffer {
    qymcad_diag::AdapterOffer {
        name: name.to_owned(),
        kind: qymcad_diag::DeviceKind::Discrete,
        backend,
        draws: qymcad_diag::Draws::Yes,
        samples: [qymcad_settings::Samples::Off, qymcad_settings::Samples::Four].into_iter().collect(),
    }
}

/// The adapter the machine's memory keeps for the starts to come.
fn kept_adapter(driver: &Driver) -> qymcad_settings::AdapterChoice {
    let home = qymcad_home::Home::under(driver.home().path().to_path_buf());
    qymcad_settings::SettingsStore::open(home).store.machine().adapter.clone()
}

/// The adapters of the machine: one card through two backends.
fn offers() -> Vec<qymcad_diag::AdapterOffer> {
    vec![
        offer("Radeon (TM) RX 480 Graphics", qymcad_settings::Backend::Vulkan),
        offer("Radeon (TM) RX 480 Series", qymcad_settings::Backend::Dx12),
    ]
}

/// THE START BEFORE, in the child process: the graphics planned among the machine's adapters, then the window would
/// not open on them. In the run of the checks (no variable set) it does nothing.
#[test]
fn a_start_whose_window_would_not_open() {
    let Some(home) = std::env::var_os(CHILD_HOME) else { return };
    Harness::window_would_not_open(HarnessStart {
        home: PathBuf::from(home),
        locale: "en".to_owned(),
        screen: SCREEN,
        graphics: MachineGraphics::Offered(offers()),
        copy: ThisCopy::unreleased(),
        splash: qymcad::harness::StartSplash::PassedOver,
        density: qymcad::harness::WindowDensity::Plain,
    });
}

/// WHAT DRAWS AND WHAT TO DRAW WITH, found by the search of the settings as a person finds a row below the fold, on a
/// machine offering two adapters whose last start died opening its window: the settings say who draws the 3D view and
/// the step the program took down; an adapter picked from the list is kept for the next start, and so is the
/// program's own choice picked back; the way back to drawing as usual is taken and then said to come at the next
/// start.
#[test]
fn the_settings_pick_the_adapter_and_take_the_program_back_to_normal() {
    let vulkan = offers().into_iter().next().expect("the machine offers adapters");
    let home =
        CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "graphics-settings").expect("a home of the check");
    let failed = Command::new(std::env::current_exe().expect("the binary of the checks"))
        .args(["a_start_whose_window_would_not_open", "--exact", "--test-threads=1"])
        .env(CHILD_HOME, home.path())
        .status()
        .expect("the start before runs");
    assert!(failed.success(), "the start before the check's ran to its failure");
    let mut machine = Machine::of(home);
    machine.graphics = MachineGraphics::Offered(offers());
    let mut driver = Driver::start(machine).expect("the program starts");
    driver.menu(&[key!("menu-windows"), key!("win-settings")]).expect("Windows -> Settings");
    driver.settle().expect("the program comes to rest");
    let caption = driver.say(key!("settings-graphics-adapter"));
    let field = driver.settings_search().expect("the settings have their search");
    driver.click(field.center()).expect("the search is clicked");
    driver.type_text(caption.trim_end_matches(':')).expect("the row is searched for");
    driver.settle().expect("the program comes to rest");
    let drawing =
        driver.harness().say(&qymcad_phrase::Phrase::new(key!("settings-graphics-drawing-with")).with(
            "what",
            qymcad_phrase::Arg::Phrase(Box::new(qymcad_phrase::Phrase::new(key!("settings-engine-cpu")))),
        ));
    assert!(!driver.widgets(&drawing).is_empty(), "the settings do not say what draws: {drawing:?}");
    let next = driver.say(key!("settings-graphics-next-start"));
    assert!(!driver.widgets(&next).is_empty(), "the settings do not say the adapter takes effect at the next start");
    let step = qymcad_settings::GraphicsStep::AsChosen.down().key().expect("a step down has its words");
    assert!(!driver.widgets(&driver.say(step)).is_empty(), "the settings do not say the step taken down");
    let auto = driver.say(key!("settings-graphics-adapter-auto"));
    let line = format!("{:?}/{:?} {}", vulkan.backend, vulkan.kind, vulkan.name);
    let list = |driver: &Driver, shows: &str| {
        driver
            .harness()
            .seen()
            .nodes
            .iter()
            .find(|node| node.value.as_deref() == Some(shows) || node.label.as_deref() == Some(shows))
            .and_then(|node| node.bounds)
            .unwrap_or_else(|| panic!("the list of adapters shows {shows:?}"))
    };
    driver.click(list(&driver, &auto).center()).expect("the list opens");
    driver.press_words(&line).expect("the list offers the adapter");
    driver.settle().expect("the program comes to rest");
    let picked = qymcad_settings::AdapterChoice::Named(qymcad_settings::AdapterPick {
        name: vulkan.name.clone(),
        backend: vulkan.backend,
    });
    assert_eq!(kept_adapter(&driver), picked, "the adapter picked is not kept for the next start");
    driver.click(list(&driver, &line).center()).expect("the list opens on the pick");
    driver.press_words(&auto).expect("the list offers the program's own choice");
    driver.settle().expect("the program comes to rest");
    assert_eq!(
        kept_adapter(&driver),
        qymcad_settings::AdapterChoice::Automatic,
        "the program's own choice is not kept"
    );
    driver.press(key!("settings-graphics-back-to-normal")).expect("the way back to drawing as usual is offered");
    driver.settle().expect("the program comes to rest");
    let normal = driver.say(key!("settings-graphics-normal-next-start"));
    assert!(!driver.widgets(&normal).is_empty(), "the settings do not say drawing as usual comes at the next start");
    driver.quit();
}

/// The pixels of two pictures of one size whose colours differ by more than a shade in some channel.
fn differing(pictures: qymcad_harness::Against<&qymcad_raster::Picture>) -> usize {
    let qymcad_harness::Against { want: first, got: second } = pictures;
    first
        .pixels()
        .iter()
        .zip(second.pixels())
        .filter(|pair| {
            let channels = [pair.0.r.abs_diff(pair.1.r), pair.0.g.abs_diff(pair.1.g), pair.0.b.abs_diff(pair.1.b)];
            channels.iter().any(|step| *step > SHADE)
        })
        .count()
}

/// The step of a channel past which two pixels are told apart: a fifth of the range, more than the edge blending of
/// antialiasing moves a pixel inside a face.
const SHADE: u8 = 48;

/// ANTIALIASING SWITCHED OFF DRAWS THE BODIES, not a crash. Reported behaviour: with antialiasing off the program
/// closed at its start - a target of one sample cannot be resolved, and the pass of the view always resolved. A box
/// of the Part drawn by the graphics card of the machine with one sample a pixel and with four: both draw, the box is
/// in both, and they differ only along its edges. Passed over on a machine with no card.
#[test]
fn a_block_is_drawn_by_the_card_with_antialiasing_off() {
    let adapters = adapters();
    let renderer = |asked: qymcad_settings::Samples| {
        let ask = qymcad_gpu::ChoiceAsk {
            wanted: qymcad_settings::AdapterChoice::Automatic,
            step: qymcad_settings::GraphicsStep::AsChosen,
            avoid: None,
            asked,
            drew: None,
            platform: qymcad_home::Platform::current(),
            named: None,
        };
        qymcad_gpu::choose_graphics(&adapters, None, &ask).renderer().ok()
    };
    let (Some(mut one), Some(mut four)) =
        (renderer(qymcad_settings::Samples::Off), renderer(qymcad_settings::Samples::Four))
    else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let size = qymcad_raster::PixelSize { width: 400, height: 300 };
    let mut driver = Driver::start(Machine::of(
        CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "antialiasing-off").expect("a home of the check"),
    ))
    .expect("the program starts");
    let empty = driver.picture_by(&mut one, size).expect("the card draws the empty view with one sample");
    let tool = driver.tool("part", qymcad_value::code!("box")).expect("the Part has a box");
    driver.use_tool(&qymcad_harness::ToolUse::of(tool, Vec::new(), Vec::new())).expect("a box is made");
    let off = driver.picture_by(&mut one, size).expect("the card draws the block with one sample");
    let on = driver.picture_by(&mut four, size).expect("the card draws the block with four samples");
    let block = differing(qymcad_harness::Against { want: &empty, got: &off });
    assert!(block > 1000, "the block covers {block} pixels with antialiasing off");
    let edges = differing(qymcad_harness::Against { want: &off, got: &on });
    assert!(edges * 20 < block, "with antialiasing off and on the block differs in {edges} of its {block} pixels");
    driver.quit();
}

/// The renderer the program chooses among `adapters` by itself, one sample a pixel.
fn chosen_of(adapters: &[wgpu::Adapter]) -> Option<qymcad_gpu::GpuRenderer> {
    let ask = qymcad_gpu::ChoiceAsk {
        wanted: qymcad_settings::AdapterChoice::Automatic,
        step: qymcad_settings::GraphicsStep::AsChosen,
        avoid: None,
        asked: qymcad_settings::Samples::Off,
        drew: None,
        platform: qymcad_home::Platform::current(),
        named: None,
    };
    qymcad_gpu::choose_graphics(adapters, None, &ask).renderer().ok()
}

/// The graphics card of the machine, one sample a pixel: what the raster's picture is compared with.
fn card() -> Option<Box<dyn qymcad_raster::Renderer>> {
    let adapters = adapters();
    Some(Box::new(chosen_of(&adapters)?))
}

/// The share of the pixels of the view the card and the raster may paint apart: the edges of faces and of lines,
/// rounded each its own way.
const APART_SHARE: f64 = 0.03;

/// THE CARD DRAWS THE PARTS OF AN ASSEMBLY AND THEIR EDGES WHERE THE RASTER DRAWS THEM: the mesh of a body and its
/// edges stand in the frame of the body and the card carries them by where the body stands, the raster by the same
/// placement on the processor. Two blocks in an assembly, the second moved 60 along X, and the sample frame
/// (`Rama.stp`, parts turned every way) when it is here: the picture of the card, one sample a pixel, and the
/// picture of the raster differ in no more than [`APART_SHARE`] of the pixels. Passed over on a machine with no card.
#[test]
fn the_card_draws_the_parts_of_an_assembly_and_their_edges_where_the_raster_draws_them() {
    let Some(mut card) = card() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let size = qymcad_raster::PixelSize { width: 400, height: 300 };
    let mut driver = Driver::start(Machine::of(
        CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "card-against-raster").expect("a home of the check"),
    ))
    .expect("the program starts");
    let mut faults = Vec::new();
    let mut compare = |driver: &mut Driver, what: &str| {
        let raster = driver.picture(size).expect("the raster draws the view");
        let drawn = driver.picture_by(card.as_mut(), size).expect("the card draws the view");
        let apart = differing(qymcad_harness::Against { want: &raster, got: &drawn });
        let share = f64::from(u32::try_from(apart).unwrap_or(u32::MAX)) / f64::from(size.width * size.height);
        if share > APART_SHARE {
            faults.push(format!("{what}: the card and the raster paint {share:.3} of the pixels apart"));
        }
    };
    qymcad_harness::Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    compare(&mut driver, "two blocks, the second moved");
    if let Some(path) = private_samples::sample("Rama.stp") {
        driver.new_document(qymcad_harness::NewDoc::Assembly).expect("a new assembly");
        driver.import(&path).expect("the frame comes in");
        if driver.harness().read(|read| read.pending().is_some() || !read.dialogs().is_empty()).unwrap_or(false) {
            driver.enter().expect("the import answered");
        }
        driver.settle().expect("the program comes to rest");
        compare(&mut driver, "the sample frame");
    } else {
        println!("PASSED OVER: Rama.stp is not among the private samples");
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CARD SENT ONLY THE TILES CUT DRAWS WHAT A CARD SENT THE WHOLE SCENE DRAWS: the block on its setup with a contour,
/// simulated - four moves on, the end, the start again and a move on, the tiles growing, going and coming back; at
/// each the card that drew every step before and a card that draws its first frame paint the same picture to the
/// pixel, and the stock at the end is not the stock at the start. Passed over on a machine with no card.
#[test]
fn a_card_sent_only_the_tiles_cut_draws_what_a_card_sent_the_whole_scene_draws() {
    let adapters = adapters();
    let Some(mut held) = chosen_of(&adapters) else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let size = qymcad_raster::PixelSize { width: 400, height: 300 };
    let mut driver = Driver::start(Machine::of(
        CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "card-holds-tiles").expect("a home of the check"),
    ))
    .expect("the program starts");
    qymcad_harness::Fixture::ContourOnSetup.build(&mut driver).expect("the block on its setup with a contour");
    driver.run_named(qymcad::harness::MACHINING, qymcad_value::code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let start = driver.picture_by(&mut held, size).expect("the card draws the whole stock");
    let mut faults = Vec::new();
    let on = key!("cam-sim-move-on");
    let end = key!("cam-sim-to-end");
    for (step, word) in [on, on, on, on, end, key!("cam-sim-to-start"), on].into_iter().enumerate() {
        driver.press(word).expect("a button of the player pressed");
        driver.settle().expect("the program comes to rest");
        let by_held = driver.picture_by(&mut held, size).expect("the card that holds the stock draws");
        let mut fresh = chosen_of(&adapters).expect("the card opened once opens again");
        let by_fresh = driver.picture_by(&mut fresh, size).expect("the card that holds nothing draws");
        let pairs = by_held.pixels().iter().zip(by_fresh.pixels());
        let apart = pairs.filter(|pair| pair.0 != pair.1).count();
        if apart > 0 {
            faults.push(format!("step {step}: {apart} pixels apart"));
        }
        if word == end && differing(qymcad_harness::Against { want: &start, got: &by_held }) == 0 {
            faults.push("GUARD: the stock at the end is drawn as at the start".to_owned());
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE CARD DRAWS THE PATH OF AN OPERATION WHERE THE RASTER DRAWS IT, hidden where the part stands in front: the card
/// holds the lines of the path, projects them itself and lays none of them again for the next picture. Reported
/// behaviour: the path over a relief was laid again in every frame of its simulation, 1.7 s a frame. The block on its
/// setup with a contour round it, seen from home and from above: the pixels the card and the raster paint apart are a
/// small part of those the path takes. Passed over on a machine with no card.
#[test]
fn the_card_draws_the_path_of_an_operation_where_the_raster_draws_it() {
    let Some(mut card) = card() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let size = qymcad_raster::PixelSize { width: 800, height: 600 };
    let of = |name: &str, fixture: qymcad_harness::Fixture| {
        let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), name).expect("a home of the check");
        let mut driver = Driver::start(Machine::of(home)).expect("the program starts");
        fixture.build(&mut driver).expect("the block on its setup");
        driver
    };
    let mut bare = of("card-path-bare", qymcad_harness::Fixture::BlockOnSetup);
    let mut cut = of("card-path", qymcad_harness::Fixture::ContourOnSetup);
    for view in [qymcad_view::StandardView::Home, qymcad_view::StandardView::Top] {
        for driver in [&mut bare, &mut cut] {
            driver.look_from(view).expect("the view turned");
        }
        let without = bare.picture(size).expect("the raster draws the block");
        let want = cut.picture(size).expect("the raster draws the path");
        let got = cut.picture_by(card.as_mut(), size).expect("the card draws the path");
        let path = differing(qymcad_harness::Against { want: &without, got: &want });
        let apart = differing(qymcad_harness::Against { want: &want, got: &got });
        assert!(path > 300, "GUARD: {view:?}: the path takes {path} pixels");
        if apart * 4 >= path {
            let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
            for (name, picture) in [("card", &got), ("raster", &want)] {
                let _written =
                    std::fs::write(folder.join(format!("path-{view:?}-{name}.png")), picture.png().expect("a PNG"));
            }
        }
        assert!(apart * 4 < path, "{view:?}: {apart} pixels apart, the path takes {path}");
        // drawn again, the path comes from the buffer of the card: no piece of it is laid by the processor
        let mut laid = |driver: &mut Driver| {
            let before = done_here();
            driver.picture_by(card.as_mut(), size).expect("the card draws again");
            done_here().since(before).of(WorkKind::MarkLaid)
        };
        let block_alone = laid(&mut bare);
        let _first = laid(&mut cut);
        let with_path = laid(&mut cut);
        assert_eq!(with_path, block_alone, "{view:?}: the path is laid again for the next picture");
    }
    bare.quit();
    cut.quit();
}

/// A card a check draws the view of the window by, and its device, which the check may take away.
struct WindowCard {
    renderer: qymcad_gpu::GpuRenderer,
    gpu: qymcad_gpu::GpuDevice,
}

/// The graphics card of the machine opened so its device stays at the check's hand; `None` where none draws.
fn window_card() -> Option<WindowCard> {
    let adapters = adapters();
    let chosen = chosen_of(&adapters)?;
    let plan = chosen.plan().clone();
    let name = match &plan.adapter {
        qymcad_diag::PlannedAdapter::Offer(offer) => offer.name.clone(),
        qymcad_diag::PlannedAdapter::NoneOffered => return None,
    };
    drop(chosen);
    adapters.iter().filter(|adapter| adapter.get_info().name == name).find_map(|adapter| {
        let gpu = qymcad_gpu::GpuDevice::open(adapter).ok()?;
        Some(WindowCard { renderer: qymcad_gpu::GpuRenderer::new(gpu.clone(), plan.clone()).ok()?, gpu })
    })
}

/// Draws in the sketch open with the tool of `code` clicked at `aims`.
fn drawn_by(driver: &mut Driver, code: qymcad_value::Code, aims: [qymcad_math::Point2; 2]) {
    let tool = driver.tool("sketch", code).expect("the tool");
    let aims = aims.map(qymcad_tool::Aim::Sheet).to_vec();
    driver.use_tool(&qymcad_harness::ToolUse::drawn(tool, aims)).expect("drawn");
}

/// A sketch of a rectangle, a circle and a slanted line that nothing ties to its origin: lines, the axes of the circle
/// dashed, the points on them and the grid under them.
fn drawing_in(driver: &mut Driver) {
    qymcad_harness::Fixture::LineInSketch.build(driver).expect("a sketch");
    driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A");
    driver.key(egui::Key::Delete).expect("the line of the fixture deleted");
    let at = |x: f64, y: f64| qymcad_math::Point2 { x, y };
    drawn_by(driver, qymcad_value::code!("rect"), [at(7.0, 11.0), at(33.0, 29.0)]);
    drawn_by(driver, qymcad_value::code!("circle"), [at(45.0, 9.0), at(52.0, 9.0)]);
    drawn_by(driver, qymcad_value::code!("line"), [at(-55.0, 12.0), at(-32.0, 31.0)]);
}

/// The sketch left for the part and seen from home, its dashed axes and circle aslant, the extrusion in hand with the
/// rectangle taken as its profile and the pointer resting in the circle: a region filled for the profile and one for
/// what a click would take.
fn aslant(driver: &mut Driver) {
    driver.finish_open().expect("the sketch finished");
    driver.look_from(qymcad_view::StandardView::Home).expect("seen from home");
    let on_sheet = |x: f64, y: f64| qymcad_tool::Aim::Space(qymcad_math::Point3 { x, y, z: 0.0 });
    driver.clear_selection().expect("nothing selected");
    let extrude = driver.tool("part", qymcad_value::code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&on_sheet(12.0, 15.0)).expect("the rectangle clicked");
    let over = driver.aim(&on_sheet(45.0, 9.0)).expect("on screen");
    driver.move_to(over);
    driver.settle().expect("the program comes to rest");
}

/// The pixels of `drawn.want` within `within` whose colour no pixel of `drawn.got` has at that place or beside it: what
/// one painter drew and the other did not.
fn missing(drawn: qymcad_harness::Against<&qymcad_raster::Picture>, within: egui::Rect) -> usize {
    let qymcad_harness::Against { want, got } = drawn;
    let width = usize::try_from(want.size().width).expect("a width");
    let column = |x: f32| qymcad_value::grid_cell(f64::from(x), qymcad_value::CellSide::UNIT).expect("a pixel");
    let columns = usize::try_from(column(within.left()) + 2).expect("a column")
        ..usize::try_from(column(within.right()) - 2).expect("a column");
    let rows = usize::try_from(column(within.top()) + 2).expect("a row")
        ..usize::try_from(column(within.bottom()) - 2).expect("a row");
    let at = |picture: &qymcad_raster::Picture, x: usize, y: usize| picture.pixels()[y * width + x];
    let far = |a: qymcad_raster::Rgba8, b: qymcad_raster::Rgba8| {
        a.r.abs_diff(b.r).max(a.g.abs_diff(b.g)).max(a.b.abs_diff(b.b))
    };
    let mut count = 0;
    for y in rows {
        for x in columns.clone() {
            let here = at(want, x, y);
            let near = (y - 1..=y + 1).flat_map(|row| (x - 1..=x + 1).map(move |column| at(got, column, row)));
            let least = near.map(|beside| far(here, beside)).min().unwrap_or(0);
            if least > SHADE {
                count += 1;
            }
        }
    }
    count
}

/// The pixels a painter may leave out against the other: the ends of dashes, of round caps and the rims of points,
/// rounded each its own way, and a thin dashed line on the bound of two pixels, bright in one row by one painter and
/// half as bright in two by the other - 138 of them where the toolkit paints the centre lines of a circle.
const LEFT_OUT: usize = 160;

/// What the journals of the home of `driver` hold.
fn journaled(driver: &Driver) -> Vec<qymcad_diag::JournalEvent> {
    let home = qymcad_home::Home::under(driver.home().path().to_path_buf());
    let kept = std::fs::read_dir(qymcad_diag::Journal::folder_in(&home)).expect("the folder of the journals");
    kept.flatten().flat_map(|file| qymcad_diag::Journal::read(&file.path())).collect()
}

/// THE WINDOW SHOWS ONE DRAWING WHOEVER DRAWS IT: a sketch at rest, carried by a drag with the button down, let go,
/// zoomed - the window whose view a graphics card draws and the window the processor draws hold the same lines, dashes,
/// points and grid at the same places; and after the driver takes the card away the processor draws the view from the
/// next frame on, its floor and its axes with it, and the program works on. Passed over on a machine with no card.
#[test]
fn the_window_shows_one_drawing_by_the_card_by_the_processor_and_after_the_card_is_lost() {
    let Some(WindowCard { renderer, gpu }) = window_card() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let home =
        |name: &str| CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), name).expect("a home of the check");
    let way = Box::new(qymcad_viewport::ReadBack::default());
    let mut by_card =
        Driver::start_on_card(Machine::of(home("window-by-card")), renderer, way).expect("the program starts");
    let mut by_processor = Driver::start(Machine::of(home("window-by-processor"))).expect("the program starts");
    let mut faults = Vec::new();
    let mut shots = 0_u32;
    let mut compare = |one: &mut Driver, other: &mut Driver, what: &str| {
        let shot = |driver: &Driver| driver.harness().window_picture().expect("the window drawn").picture;
        let within = one.view().expect("the view").clear;
        let within = egui::Rect::from_min_max(qymcad_ui::pos_of(within.min), qymcad_ui::pos_of(within.max));
        let (card, processor) = (shot(one), shot(other));
        let lost = missing(qymcad_harness::Against { want: &processor, got: &card }, within);
        let extra = missing(qymcad_harness::Against { want: &card, got: &processor }, within);
        if lost > LEFT_OUT || extra > LEFT_OUT {
            faults.push(format!(
                "{what}: {lost} pixels of the processor's are not in the card's window, {extra} are its own"
            ));
            let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
            for (name, picture) in [("card", &card), ("processor", &processor)] {
                let _written =
                    std::fs::write(folder.join(format!("window-{shots}-{name}.png")), picture.png().expect("a PNG"));
            }
        }
        shots += 1;
    };
    drawing_in(&mut by_card);
    drawing_in(&mut by_processor);
    compare(&mut by_card, &mut by_processor, "at rest");
    let rim = qymcad_math::Point2 { x: 52.0, y: 9.0 };
    let mut carried = Vec::new();
    for driver in [&mut by_card, &mut by_processor] {
        driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A");
        let path = qymcad_harness::DragPath {
            from: driver.aim(&qymcad_tool::Aim::Sheet(rim)).expect("on screen"),
            to: driver.aim(&qymcad_tool::Aim::Sheet(rim + qymcad_math::Vec2 { x: -9.0, y: -21.0 })).expect("on screen"),
            button: qymcad_harness::Button::Primary,
            steps: Some(4),
        };
        let mut last = None;
        driver
            .drag_seen(&path, egui::Modifiers::NONE, |driver| {
                let whole = driver.harness().read(|read| read.carried_sketch().is_some()).unwrap_or(false);
                assert!(whole, "GUARD: the drag carries the drawing whole");
                last = Some(driver.harness().window_picture().expect("the window drawn").picture);
            })
            .expect("the drag");
        carried.extend(last);
    }
    compare(&mut by_card, &mut by_processor, "let go");
    let on_axis = [-60.0, -30.0].map(|x| qymcad_math::Point2 { x, y: 0.0 });
    for driver in [&mut by_card, &mut by_processor] {
        drawn_by(driver, qymcad_value::code!("line"), on_axis);
    }
    compare(&mut by_card, &mut by_processor, "a line on the axis of the sheet");
    let within = by_card.view().expect("the view").clear;
    let within = egui::Rect::from_min_max(qymcad_ui::pos_of(within.min), qymcad_ui::pos_of(within.max));
    let [card, processor] = carried.as_slice() else { panic!("a picture of each window while it drags") };
    let lost = missing(qymcad_harness::Against { want: processor, got: card }, within);
    let extra = missing(qymcad_harness::Against { want: card, got: processor }, within);
    let zoom = |driver: &mut Driver| {
        let clear = driver.view().expect("the view").clear;
        let middle = egui::Rect::from_min_max(qymcad_ui::pos_of(clear.min), qymcad_ui::pos_of(clear.max)).center();
        driver.wheel(middle, 2.0).expect("zoomed");
    };
    zoom(&mut by_card);
    zoom(&mut by_processor);
    compare(&mut by_card, &mut by_processor, "zoomed");
    aslant(&mut by_card);
    aslant(&mut by_processor);
    compare(&mut by_card, &mut by_processor, "the sketch seen aslant, one region taken and one under the pointer");
    by_card.put_down().expect("nothing in hand");
    by_processor.put_down().expect("nothing in hand");
    gpu.device().destroy();
    zoom(&mut by_card);
    zoom(&mut by_processor);
    compare(&mut by_card, &mut by_processor, "the card taken away");
    let lost_said = by_card.say(key!("picture-card-lost"));
    let told = by_card.harness().told();
    assert!(told.iter().any(|one| one.words == lost_said), "the loss of the card is not said: {told:?}");
    let events = journaled(&by_card);
    let noted = events.iter().any(|event| matches!(event, qymcad_diag::JournalEvent::DeviceLost { .. }));
    assert!(noted, "the journal the next start reads does not know of it: {events:?}");
    by_card.undo().expect("the program works on without its card");
    by_processor.undo().expect("undone");
    compare(&mut by_card, &mut by_processor, "undone with the card taken away");
    by_card.quit();
    by_processor.quit();
    if lost > LEFT_OUT || extra > LEFT_OUT {
        faults.push(format!(
            "carried by a drag: {lost} pixels of the processor's are not in the card's window, {extra} are its own"
        ));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The bytes of what the toolkit of a window paints for `texture`: its own renderer laying it over a picture of
/// [`TOOLKIT_SIDE`] pixels, read off the card.
fn painted_by_toolkit(
    gpu: &qymcad_gpu::GpuDevice,
    toolkit: &egui::mutex::RwLock<eframe::egui_wgpu::Renderer>,
    texture: egui::TextureId,
) -> Vec<u8> {
    let (width, height) = (TOOLKIT_SIDE, TOOLKIT_SIDE);
    let side = f32::from(u16::try_from(TOOLKIT_SIDE).expect("a side"));
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(side, side));
    let mut mesh = egui::Mesh::with_texture(texture);
    let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    mesh.add_rect_with_uv(area, whole, egui::Color32::WHITE);
    let jobs = [egui::ClippedPrimitive { clip_rect: area, primitive: egui::epaint::Primitive::Mesh(mesh) }];
    let screen = eframe::egui_wgpu::ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point: 1.0 };
    let device = gpu.device();
    let extent = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(width * height * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let mut toolkit = toolkit.write();
    let before = toolkit.update_buffers(device, gpu.queue(), &mut encoder, &jobs, &screen);
    let mut pass = encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..wgpu::RenderPassDescriptor::default()
        })
        .forget_lifetime();
    toolkit.render(&mut pass, &jobs, &screen);
    drop(pass);
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None },
        },
        extent,
    );
    gpu.queue().submit(before.into_iter().chain([encoder.finish()]));
    buffer.slice(..).map_async(wgpu::MapMode::Read, |mapped| mapped.expect("the picture mapped"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("the card answers");
    buffer.slice(..).get_mapped_range().to_vec()
}

/// The side of the picture the toolkit paints the view into, pixels: a row of it holds a whole number of the 256 bytes
/// a copy off the card is laid by.
const TOOLKIT_SIDE: u32 = 512;

/// THE WINDOW SHOWS THE PICTURE OF THE CARD WHERE IT LIES: the 3D view drawn on the device of the window is one texture
/// of its toolkit, never uploaded, and what the toolkit paints of it changes with what the view shows: the drawing
/// deleted, the view zoomed. Passed over on a machine with no card.
#[test]
fn the_window_shows_the_picture_of_the_card_where_it_lies_as_the_view_changes() {
    let Some(WindowCard { gpu, renderer }) = window_card() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let options = eframe::egui_wgpu::RendererOptions { dithering: false, ..Default::default() };
    let toolkit = eframe::egui_wgpu::Renderer::new(gpu.device(), wgpu::TextureFormat::Rgba8Unorm, options);
    let toolkit = std::sync::Arc::new(egui::mutex::RwLock::new(toolkit));
    let way = Box::new(qymcad::harness::WindowTexture::new(gpu.clone(), std::sync::Arc::clone(&toolkit)));
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "window-texture").expect("a home of the check");
    let mut driver = Driver::start_on_card(Machine::of(home), renderer, way).expect("the program starts");
    let view = egui::TextureId::User(0);
    let shown = |driver: &Driver| {
        let of_view = driver.harness().seen().shapes.iter().any(|shape| shape.shape.texture_id() == view);
        assert!(of_view, "the window does not show the texture the card's picture is registered as");
        painted_by_toolkit(&gpu, &toolkit, view)
    };
    drawing_in(&mut driver);
    let drawn = shown(&driver);
    let over = driver.aim(&qymcad_tool::Aim::Sheet(qymcad_math::Point2::ORIGIN)).expect("on screen");
    driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A");
    driver.key(egui::Key::Delete).expect("the drawing deleted");
    let empty = shown(&driver);
    assert_ne!(drawn, empty, "the drawing deleted is shown still");
    driver.wheel(over, 2.0).expect("zoomed");
    assert_ne!(shown(&driver), empty, "the view zoomed is shown as it was");
    driver.quit();
}
