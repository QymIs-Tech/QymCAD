//! THE START OF THE PROGRAM UNDER A CHECK. The one job owned here: the record of what a check starts it with - its
//! home, language, window, graphics, copy, splash and the pixels a point of the window - and the starts made of it.

use std::path::PathBuf;
use std::sync::Arc;

use qymcad_diag::{BuildStamp, Lifecycle};
use qymcad_gpu::GpuRenderer;
use qymcad_home::{Home, Recording};
use qymcad_phrase::Said;
use qymcad_raster::CpuRenderer;
use qymcad_scene::SceneCache;
use qymcad_settings::SettingsStore;
use qymcad_viewport::PictureTexture;
use qymcad_words::SystemLocale;

use super::{CloseAsked, Harness, ScreenSize, Seen, ThisCopy};
use crate::program::Program;
use crate::start::{Canvas, CardCanvas, Drawing, FailedStart, PluginLoad, StartAsk, StartFailure};
use crate::window::Frontend;

/// WHAT A CHECK STARTS THE PROGRAM WITH.
#[derive(Clone)]
pub struct HarnessStart {
    /// The folder the program takes for the person's home: settings, autosaves, journals are read and written there.
    pub home: PathBuf,
    /// The language tag the system is taken to speak (`en`, `ru-RU`).
    pub locale: String,
    /// The size of the window, points.
    pub screen: ScreenSize,
    /// The graphics adapters of the machine.
    pub graphics: MachineGraphics,
    /// What copy of the program it is: a release or not, how it is installed.
    pub copy: ThisCopy,
    /// Whether the window opens under the splash of the start or the check passes it over.
    pub splash: StartSplash,
    /// How many pixels a point of the window is drawn with.
    pub density: WindowDensity,
}

/// HOW DENSE THE WINDOW OF A CHECK IS DRAWN, as a screen tells the window its pixels a point: the whole window - the
/// panels, the text and the picture of the 3D view, which the view draws at the window's density - follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowDensity {
    /// One pixel a point: the window the checks look at.
    Plain,
    /// Two pixels a point, as a screen of high density draws: a picture drawn so and halved has smooth edges and sharp
    /// text, the pictures of the help.
    Double,
}

impl WindowDensity {
    /// The pixels a point of this density.
    pub(super) fn pixels_per_point(self) -> f32 {
        match self {
            WindowDensity::Plain => 1.0,
            WindowDensity::Double => 2.0,
        }
    }
}

/// Whether the window of a check opens under the splash of the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartSplash {
    /// Passed over, as the released `Hand` passed it: the check starts at the program.
    PassedOver,
    /// Shown, as a person sees it: the check of the splash itself.
    Shown,
}

/// THE GRAPHICS ADAPTERS OF A MACHINE A CHECK STARTS THE PROGRAM ON. The processor draws the check's pictures either
/// way; what differs is what the program planned and says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MachineGraphics {
    /// The adapters were not asked: a run without a window.
    NotAsked,
    /// The system offered these adapters, probed as listed: the run plans among them as a window's run does, after
    /// the journal of the run before.
    Offered(Vec<qymcad_diag::AdapterOffer>),
}

impl Harness {
    /// START THE PROGRAM on the home of `start` and run its first frame.
    ///
    /// # Errors
    /// [`StartFailure`]: why the program could not start, in words; the run ended with it.
    pub fn start(start: HarnessStart) -> Result<Harness, StartFailure> {
        Harness::start_drawn(start, Canvas::Processor)
    }

    /// START THE PROGRAM as [`Harness::start`] does, its 3D view drawn by `card`, a renderer of a graphics card the
    /// check brings, as a window's run draws it: the check holds the card's device, so it may take it away. The
    /// pictures are made textures by `way`: read back, for a check that looks at the window, or handed to the toolkit
    /// on the card as a window's are ([`super::WindowTexture`]).
    ///
    /// # Errors
    /// [`StartFailure`]: why the program could not start, in words; the run ended with it.
    pub fn start_on_card(
        start: HarnessStart,
        card: GpuRenderer,
        way: Box<dyn PictureTexture<GpuRenderer>>,
    ) -> Result<Harness, StartFailure> {
        Harness::start_drawn(start, Canvas::Card(Box::new(CardCanvas { renderer: card, way })))
    }

    /// The program started with its view drawn by `canvas`, the start screen let go.
    fn start_drawn(start: HarnessStart, canvas: Canvas) -> Result<Harness, StartFailure> {
        let mut harness = Harness::opened(start, canvas)?;
        if let Some(program) = harness.frontend.program_mut() {
            program.answer(crate::Ask::CloseStart);
        }
        let _closed = harness.frame(egui::RawInput::default());
        Ok(harness)
    }

    /// START THE PROGRAM as a person starts it, the start screen standing when the settings ask for it: a check of the
    /// start screen begins here. [`Harness::start`] lets the screen go as its Close does, so a check of anything else
    /// starts on the document.
    ///
    /// # Errors
    /// [`StartFailure`]: why the program could not start, in words; the run ended with it.
    pub fn start_greeted(start: HarnessStart) -> Result<Harness, StartFailure> {
        Harness::opened(start, Canvas::Processor)
    }

    /// The program started, its view drawn by `canvas`, and its first frame run.
    fn opened(start: HarnessStart, canvas: Canvas) -> Result<Harness, StartFailure> {
        let home = Home::under(start.home);
        let started = Lifecycle::start(&home, BuildStamp::of_this_build());
        let opened = SettingsStore::open(home.clone());
        let drawing = drawing_of(start.graphics, &started, &opened.store);
        let os = Arc::new(Recording::new());
        let os_door: Arc<dyn qymcad_home::Os> = Arc::<Recording>::clone(&os);
        let ask = StartAsk {
            home,
            started,
            opened,
            os: os_door,
            system: None,
            locale: SystemLocale::stand_in(&start.locale),
            drawing,
            plugins: PluginLoad::Nothing,
            copy: start.copy,
        };
        let program = Program::start(ask).map_err(|failed| {
            let FailedStart { failure, lifecycle } = *failed;
            crate::start::end_failed(lifecycle, &format!("{:?}", failure.phrase()));
            failure
        })?;
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        // a check starts at the program, as the released Hand passed the splash over, unless it checks the splash
        if start.splash == StartSplash::PassedOver {
            qymcad_ui::start_splash_passed_over(&ctx);
        }
        let renderer = CpuRenderer::new(program.world.pool.budget());
        let cache = SceneCache::on(program.world.pool.budget());
        let frontend = Frontend::new(program, canvas, &ctx);
        let mut harness = Harness {
            ctx,
            frontend,
            os,
            renderer,
            cache,
            screen: start.screen,
            time: 0.0,
            seen: Seen::default(),
            titles: Vec::new(),
            copied: Vec::new(),
            close: CloseAsked::No,
            textures: crate::window_picture::WindowTextures::default(),
            pixels_per_point: start.density.pixels_per_point(),
            density: start.density,
        };
        let _first = harness.frame(egui::RawInput::default());
        Ok(harness)
    }

    /// A START WHOSE WINDOW WOULD NOT OPEN on the graphics it planned, as the toolkit fails on a driver that cannot
    /// draw: the graphics planned and journalled, then the run ended as a failed start ends, with its report. The next
    /// start reads a run that died opening its window and steps the graphics down.
    pub fn window_would_not_open(start: HarnessStart) {
        let home = Home::under(start.home);
        let started = Lifecycle::start(&home, BuildStamp::of_this_build());
        let opened = SettingsStore::open(home);
        let _drawing = drawing_of(start.graphics, &started, &opened.store);
        crate::start::end_failed(Some(started.lifecycle), "the window would not open on the graphics planned");
    }
}

/// What draws a run on a machine with `graphics`, planned after the journal of the run before `started`.
fn drawing_of(graphics: MachineGraphics, started: &qymcad_diag::Started, store: &SettingsStore) -> Drawing {
    match graphics {
        MachineGraphics::NotAsked => Drawing::processor(),
        MachineGraphics::Offered(offers) => {
            crate::start::graphics::among_offers(&started.previous.events, store, &started.lifecycle, offers)
        }
    }
}
