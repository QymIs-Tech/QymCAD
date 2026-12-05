//! What draws and what to draw with, on a machine offering graphics adapters whose last start died opening its
//! window. A binary of its own: the start before the check's runs in a process of its own, as a start that dies does,
//! so its run is over when the check's start reads it - a run of this process is alive by its lock until the process
//! ends.

use std::path::{Path, PathBuf};
use std::process::Command;

use qymcad::harness::{Harness, HarnessStart, ThisCopy};
use qymcad_harness::{CheckHome, Driver, Machine, MachineGraphics, SCREEN};
use qymcad_phrase::key;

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

/// The settings window opened from the Windows menu, where it stands.
fn settings_place(driver: &Driver) -> egui::Rect {
    let title = driver.say(key!("win-settings"));
    driver.window(&title).unwrap_or_else(|| panic!("the settings window, titled {title:?}, is on screen"))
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
    // The search stands first in the window, over its pages: the topmost field of the window.
    let shown = settings_place(&driver);
    let field = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "TextInput" && node.label.is_none())
        .filter_map(|node| node.bounds)
        .filter(|rect| shown.contains(rect.center()))
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the settings have their search");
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
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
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

/// The graphics card of the machine, one sample a pixel: what the raster's picture is compared with.
fn card() -> Option<Box<dyn qymcad_raster::Renderer>> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
    let ask = qymcad_gpu::ChoiceAsk {
        wanted: qymcad_settings::AdapterChoice::Automatic,
        step: qymcad_settings::GraphicsStep::AsChosen,
        avoid: None,
        asked: qymcad_settings::Samples::Off,
        drew: None,
        platform: qymcad_home::Platform::current(),
        named: None,
    };
    let renderer = qymcad_gpu::choose_graphics(&adapters, None, &ask).renderer().ok()?;
    Some(Box::new(renderer))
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
