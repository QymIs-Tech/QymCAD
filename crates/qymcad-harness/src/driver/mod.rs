//! THE DRIVER: the program under a check, driven only through its door for checks, frame by frame, as a person drives
//! it.
//!
//! - `pointer`: the pointer comes, rests, presses and lets go, each in a frame of its own.
//! - `keys`: keys, chords of the settings, text typed.
//! - `screen`: the widgets of a frame found by their words in the accessibility tree; commands run from their button
//!   or from the search; a tool taken by its command.
//! - `doors`: a tool taken by each door of its command; the language switched in the settings window.
//! - `aim`: the clicks of a contract (a face, an edge, a point of the sheet, a row) as points of the window, projected
//!   by the camera the window draws with.
//!
//! The driver keeps its own clock and hands it to every frame, so time only goes on and the gaps between presses are
//! the driver's to rule.

mod aim;
pub(crate) mod doors;
mod grab;
mod keys;
mod pointer;
mod screen;

use std::time::{Duration, Instant};

use qymcad::harness::{Busy, Harness, HarnessStart, ViewSeen};
use qymcad_raster::{Picture, PixelSize};
use qymcad_tool::Stage;

pub use doors::{CommandButton, DoorTaken, LanguageSwitch};
pub(crate) use grab::Press;
pub use keys::{ClipKey, KeyGiven};
pub use pointer::{Button, DragPath, Sight};
pub(crate) use screen::{BUTTON, LABEL, WINDOW, is_icon};
pub use screen::{Entry, MoreList, MoreRow, TEXT_INPUT, Wanted, words_of};

use crate::error::{DriverError, StillRuns};
use crate::machine::{CheckHome, Greeting, Machine};

/// The time one frame of the driver stands for, seconds: a 60 Hz display.
const FRAME: f64 = 1.0 / 60.0;

/// The driver's clock at its first frame, seconds: past the program's own first frame (at one frame), so the clock
/// handed to the toolkit only goes on.
const FIRST_CLOCK: f64 = 1.0;

/// The longest a step waits for the program to come to rest, by the wall clock: a guard against a step that does not
/// end, named by [`DriverError::StillBusy`] with what still runs, not a measure of time - a step waits for the
/// program's work by its state. Run beside 15 other checks, opening an example and rebuilding a thread took past 40 s
/// (256 to 372 frames) where alone they take a few; the guard stands well past that and well under the 1200 s the gate
/// gives a check. It is no count of frames: 7200 frames, each drawn and [`WAIT_BETWEEN`] slept, run past 150 s on a
/// loaded machine.
const SETTLE_FOR: Duration = Duration::from_secs(120);

/// The longest a frame of the window may take before the driver stops driving: past it the window stood frozen, and
/// every step after it would freeze again, so the check ends in words before the 150 s its run is given. A guard
/// against a frozen run, not the budget of a frame, which each contract's Budget point judges. Reported behaviour: a
/// dimension between an ellipse and a line whose field offered no number froze one frame for 79 s and the frames after
/// it for 2.2 s each, and the check was killed at 150 s with no word of why; with the field's number offered, one
/// frame of that dimension takes 28.7 s (the badges and the freedom of the sketch diagnosed afresh every frame, the
/// least distance to the ellipse differenced by a golden search).
const FRAME_STALL: Duration = Duration::from_secs(60);

/// How long the workers of the program run between two frames of waiting: a frame of a 60 Hz display, so a step that
/// waits for a rebuild costs the time of the rebuild and no spinning of the window.
const WAIT_BETWEEN: Duration = Duration::from_millis(16);

/// The frames run after the program comes to rest: the frame that lays out what the last job landed, and the one that
/// draws it with its sizes known (the toolkit lays a new window out in its first frame and draws it in the next).
const CALM_FRAMES: u32 = 2;

/// The time the calling thread has run on a processor, as the system counts it (`/proc/thread-self/schedstat`, its
/// first number, nanoseconds); `None` where the system keeps no such count.
fn thread_ran() -> Option<Duration> {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    text.split_whitespace().next()?.parse().ok().map(Duration::from_nanos)
}

/// THE PROGRAM UNDER A CHECK, driven through real frames.
pub struct Driver {
    harness: Harness,
    home: CheckHome,
    clock: f64,
    pointer: Option<egui::Pos2>,
    last_press: f64,
    held: egui::Modifiers,
    dragged: Option<Button>,
    worst: Duration,
    worst_work: Duration,
    /// The theme the system says it stands in, given to every frame; none until a check turns it.
    system_theme: Option<egui::Theme>,
}

/// How many workers the kernel runs under [`crate::KernelWorkers::Few`].
const CHECK_KERNEL_THREADS: u32 = 2;

/// THE SETTINGS OF A CHECK'S HOME set to [`CHECK_KERNEL_THREADS`] workers of the kernel, as a person sets them in the
/// settings, before the program starts on it - not at the tier of time.
fn few_kernel_threads(home: &CheckHome) -> Result<(), DriverError> {
    if crate::Tier::of_run() == crate::Tier::Time {
        return Ok(());
    }
    let _written = home.change_settings(|_| qymcad_settings::SettingsChange {
        field: qymcad_settings::FieldId::KernelThreads,
        value: qymcad_settings::SettingValue::Number(f64::from(CHECK_KERNEL_THREADS)),
    })?;
    Ok(())
}

impl Driver {
    /// START THE PROGRAM on `machine`, with the program's own kernel, and let it come to rest. A machine the program
    /// ran on before has had one start and end of the program first.
    ///
    /// # Errors
    /// [`DriverError::Start`] when the program cannot start; [`DriverError::StillBusy`] when it does not come to rest.
    pub fn start(machine: Machine) -> Result<Driver, DriverError> {
        Driver::start_by(machine, Harness::start)
    }

    /// START THE PROGRAM as [`Driver::start`] does, its 3D view drawn by `card`, a renderer of a graphics card, whose
    /// pictures `way` makes textures.
    ///
    /// # Errors
    /// The errors of [`Driver::start`].
    pub fn start_on_card(
        machine: Machine,
        card: qymcad_gpu::GpuRenderer,
        way: Box<dyn qymcad_viewport::PictureTexture<qymcad_gpu::GpuRenderer>>,
    ) -> Result<Driver, DriverError> {
        Driver::start_by(machine, |start| Harness::start_on_card(start, card, way))
    }

    /// The program started on `machine` by `open`, brought to rest.
    fn start_by(
        machine: Machine,
        open: impl FnOnce(HarnessStart) -> Result<Harness, qymcad::StartFailure>,
    ) -> Result<Driver, DriverError> {
        let Machine { screen, locale, home, greeting, graphics, copy, splash, kernel, density } = machine;
        match kernel {
            crate::KernelWorkers::Few => few_kernel_threads(&home)?,
            crate::KernelWorkers::AsFactory => {}
        }
        let start = HarnessStart { home: home.path().to_path_buf(), locale, screen, graphics, copy, splash, density };
        if greeting == Greeting::RunBefore {
            Harness::start(start.clone()).map_err(|failure| DriverError::Start { failure })?.quit();
        }
        let harness = open(start).map_err(|failure| DriverError::Start { failure })?;
        let mut driver = Driver {
            harness,
            home,
            clock: FIRST_CLOCK,
            pointer: None,
            last_press: f64::NEG_INFINITY,
            held: egui::Modifiers::NONE,
            dragged: None,
            worst: Duration::ZERO,
            worst_work: Duration::ZERO,
            system_theme: None,
        };
        driver.settle()?;
        Ok(driver)
    }

    /// THE SYSTEM TURNS ITS THEME to `theme`, as a desktop switched to light or dark: every frame after says it, and
    /// the program comes to rest.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest.
    pub fn system_turns_to(&mut self, theme: egui::Theme) -> Result<(), DriverError> {
        self.system_theme = Some(theme);
        self.frame(Vec::new());
        self.settle()
    }

    /// The program's door for checks, to read: the screen, the board, the session, the tool in hand, the registry.
    #[must_use]
    pub fn harness(&self) -> &Harness {
        &self.harness
    }

    /// How many values the slot `slot` of the tool in hand holds; 0 with nothing in hand, or for a name that is no
    /// slot key, which no tool holds anything in.
    #[must_use]
    pub fn held_count(&self, slot: &str) -> usize {
        let Ok(key) = qymcad_tool::SlotKey::new(slot) else { return 0 };
        self.harness.held(|tool| tool.state.values(&key).len()).unwrap_or(0)
    }

    /// The text the field `field` of the tool in hand holds; `None` with nothing in hand, the field not typed in, or a
    /// name that is no field key.
    #[must_use]
    pub fn field_text(&self, field: &str) -> Option<String> {
        let key = qymcad_tool::FieldKey::new(field).ok()?;
        self.harness.held(|tool| tool.state.entry(&key).map(|entry| entry.text.clone())).flatten()
    }

    /// The home folder of the check.
    #[must_use]
    pub fn home(&self) -> &CheckHome {
        &self.home
    }

    /// ONE FRAME with `events`, at the driver's clock, the modifiers held as the driver holds them.
    pub(crate) fn frame(&mut self, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            events,
            modifiers: self.held,
            time: Some(self.clock),
            system_theme: self.system_theme,
            ..egui::RawInput::default()
        };
        let began = Instant::now();
        let ran = thread_ran();
        let _seen = self.harness.frame(input);
        let took = began.elapsed();
        self.worst = self.worst.max(took);
        let work = match (ran, thread_ran()) {
            (Some(before), Some(after)) => after.saturating_sub(before),
            (_, _) => took,
        };
        self.worst_work = self.worst_work.max(work);
        self.clock += FRAME;
    }

    /// `count` FRAMES with no input, a frame's time apart as a window draws them, `seen` called after each: a play of a
    /// mechanism watched as it runs, where waiting for rest would wait for its end.
    pub fn frames_seen(&mut self, count: u32, mut seen: impl FnMut(&Driver)) {
        for _ in 0..count {
            self.frame(Vec::new());
            std::thread::sleep(WAIT_BETWEEN);
            seen(self);
        }
    }

    /// A frame's time of the wall clock, as a window waits between two frames: a job the frame started runs meanwhile.
    pub(crate) fn frame_time() {
        std::thread::sleep(WAIT_BETWEEN);
    }

    /// RUN FRAMES with no input until the program is at rest: no job running, no preview awaited by the tool in
    /// hand, no page running on after the wheel.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest within `SETTLE_FOR`;
    /// [`DriverError::FrameStalled`] when a frame took past `FRAME_STALL`, this one or one since the last
    /// [`Driver::calm_frames`].
    pub fn settle(&mut self) -> Result<(), DriverError> {
        if self.worst > FRAME_STALL {
            return Err(DriverError::FrameStalled { took: self.worst });
        }
        let start = Instant::now();
        let mut frames = 0;
        while start.elapsed() < SETTLE_FOR {
            self.frame(Vec::new());
            frames += 1;
            if self.worst > FRAME_STALL {
                return Err(DriverError::FrameStalled { took: self.worst });
            }
            if self.at_rest() {
                for _ in 0..CALM_FRAMES {
                    self.frame(Vec::new());
                }
                return Ok(());
            }
            std::thread::sleep(WAIT_BETWEEN);
        }
        Err(DriverError::StillBusy { frames, running: self.running().unwrap_or(StillRuns::Job) })
    }

    /// Whether nothing runs: no job of the session, no preview and no Apply the tool in hand waits for, no turn of the
    /// view, no sign held, no page moving.
    fn at_rest(&self) -> bool {
        self.running().is_none()
    }

    /// What runs now: a job of the session, the tool in hand waiting for its check or its Apply; `None` at rest.
    fn running(&self) -> Option<StillRuns> {
        let tool = self.harness.held(|tool| match tool.stage {
            Stage::Checking { .. } => Some(StillRuns::ToolChecking),
            Stage::Applying { .. } => Some(StillRuns::ToolApplying),
            Stage::Waiting { .. } | Stage::Ready { .. } | Stage::Refused { .. } => None,
        });
        let turning = self.harness.read(|read| read.view().turning.is_some()).unwrap_or(false);
        match (self.harness.busy(), tool.flatten()) {
            (Busy::Idle, None) if turning => Some(StillRuns::ViewTurning),
            // Reported behaviour: two runs show pictures 57.875 % apart - under load the rebuild of the block ran past
            // the pause of its sign, and the picture was taken while the sign held on, the panels dimmed
            (Busy::Idle, None) if self.harness.sign_shown() => Some(StillRuns::SignHeld),
            (Busy::Idle, None) if self.harness.wheel_runs_on() => Some(StillRuns::WheelRunsOn),
            (Busy::Idle, None) => None,
            (Busy::Idle, Some(waits)) => Some(waits),
            (Busy::Working, None) => Some(StillRuns::Job),
            (Busy::Working, Some(_)) => Some(StillRuns::JobAndTool),
        }
    }

    /// THE 3D VIEW as the window draws it now: the scene, the camera, the sketch open.
    ///
    /// # Errors
    /// [`DriverError::NotRunning`] when the program has ended.
    pub fn view(&mut self) -> Result<ViewSeen, DriverError> {
        self.harness_mut().view().ok_or(DriverError::NotRunning)
    }

    /// A PICTURE OF THE 3D VIEW, drawn by the raster from the scene the window shows.
    ///
    /// # Errors
    /// [`DriverError::Picture`] with the raster's refusal.
    pub fn picture(&mut self, size: PixelSize) -> Result<Picture, DriverError> {
        self.harness_mut().picture(size).map_err(|refused| DriverError::Picture { refused })
    }

    /// A picture of the 3D view, `size` pixels, drawn by `renderer` the check brings: a graphics card's.
    ///
    /// # Errors
    /// [`DriverError::Picture`] when the renderer refuses the size.
    pub fn picture_by(
        &mut self,
        renderer: &mut dyn qymcad_raster::Renderer,
        size: PixelSize,
    ) -> Result<Picture, DriverError> {
        self.harness_mut().picture_by(renderer, size).map_err(|refused| DriverError::Picture { refused })
    }

    /// The longest frame since the last [`Driver::calm_frames`]: what a person feels as the window standing still.
    #[must_use]
    pub fn worst_frame(&self) -> Duration {
        self.worst
    }

    /// The longest frame since the last [`Driver::calm_frames`] by the time the thread running it was on a processor,
    /// the measure the frames of the released window were taken by: a machine busy with other work lengthens the wall
    /// clock of a frame, not this. Where the system does not count it, the wall clock.
    #[must_use]
    pub fn worst_work(&self) -> Duration {
        self.worst_work
    }

    /// Start measuring the longest frame afresh.
    pub fn calm_frames(&mut self) {
        self.worst = Duration::ZERO;
        self.worst_work = Duration::ZERO;
    }

    /// END THE PROGRAM as a closed window ends it; the home of the check is removed with the driver.
    pub fn quit(self) {
        let Driver { harness, home, .. } = self;
        harness.quit();
        drop(home);
    }

    /// END THE PROGRAM as a closed window ends it and keep its home, for a check that starts the program on it again:
    /// what the run wrote there (the settings, the recent files, the files saved) stays for the next start.
    #[must_use]
    pub fn quit_keeping_home(self) -> CheckHome {
        let Driver { harness, home, .. } = self;
        harness.quit();
        home
    }

    /// Every choice the tools kept forgotten, as on a fresh home ([`Harness::forget_kept`]).
    pub(crate) fn forget_kept(&mut self) {
        self.harness.forget_kept();
    }

    /// The window asked to close, as by its cross; the frame after reads it ([`Harness::ask_close`]).
    pub fn ask_close(&mut self) {
        self.harness_mut().ask_close();
    }

    /// The door, to drive.
    fn harness_mut(&mut self) -> &mut Harness {
        &mut self.harness
    }
}
