//! THE ONE DOOR A CHECK DRIVES THE PROGRAM THROUGH: the program started on a home the check gives, the system's file
//! chooser and messages recorded instead of shown, the 3D view drawn by the processor's raster; then real frames of
//! the toolkit run with the raw input the check makes (pointer, keys, text), and what the person would see read back -
//! the accessibility tree of the frame (every widget's role, words and place), what the program said on its board,
//! and a picture of the 3D view drawn from the same scene the window draws.
//!
//! Nothing here reaches a field of the program but the choices the tools keep, forgotten as a fresh home has them
//! before a check lays its fixture ([`Harness::forget_kept`]): a check acts only through the input of a frame, as a
//! person does. What a check reads besides the screen is read through the owners' own read views, never changed: the
//! session's read ([`Harness::read`]), the tool in hand ([`Harness::held`]), the registry's specs and contracts, and
//! the scene and camera the 3D view is drawn by ([`Harness::view`]), so a check aims a click at a point of the model by
//! the camera the window projects it with.

mod kept;

use std::path::PathBuf;
use std::sync::Arc;

use qymcad_diag::{BuildStamp, Lifecycle};
use qymcad_doc::{Id, SketchRec};
use qymcad_home::{Home, Recording};
use qymcad_phrase::{Phrase, Said, Tone};
use qymcad_raster::{CpuRenderer, Picture, PictureRefused, PixelSize, Rgba8};
use qymcad_scene::{Scene, SceneCache};
use qymcad_session::SessionView;
use qymcad_settings::{Settings, SettingsStore};
use qymcad_tool::{GrabBy, ToolContract, ToolId, ToolSpec, ToolView, WorkbenchId};
use qymcad_view::Camera;
use qymcad_words::SystemLocale;

/// The way of the history an item of the Edit menu takes, which a check names the item by.
pub use crate::ask::HistoryMove;

/// The code of the Machining: its workbench and its section of the document, as a check names them.
pub const MACHINING: &str = qymcad_machining::CODE;

/// THE ADD-ONS THE PROGRAM SHIPS, by the code their switch is kept under: what a check switches on before the program
/// starts, so the tools of every add-on register beside the CAD's. None when a built-in workbench refused to be made.
#[must_use]
pub fn built_in_add_ons() -> Vec<qymcad_settings::WorkbenchCode> {
    crate::registry::built_in()
        .unwrap_or_default()
        .iter()
        .filter(|bench| matches!(bench.kind(), qymcad_tool::BenchKind::AddOn(_)))
        .map(|bench| bench.id().settings_code().clone())
        .collect()
}
pub use crate::panels::updates::{AnswerFrom, ThisCopy};
use crate::program::Program;
use crate::start::{Canvas, Drawing, FailedStart, PluginLoad, StartAsk, StartFailure};
use crate::window::Frontend;
pub use commands::CommandSeen;
pub use start::{HarnessStart, MachineGraphics, StartSplash, WindowDensity};
pub use words::{KeyRowSeen, SettingShown};

mod commands;
mod start;
mod words;

/// The time between two frames a check runs, seconds: a 60 Hz display.
const FRAME_SECONDS: f64 = 1.0 / 60.0;

/// A picture of the whole window and the meshes it could not draw.
#[derive(Debug)]
pub struct WindowShot {
    /// The pixels.
    pub picture: Picture,
    /// Meshes painted by a GPU callback, left out.
    pub left_out: u32,
}

/// The size of the window, points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenSize {
    /// Across.
    pub width: f32,
    /// Down.
    pub height: f32,
}

/// ONE WIDGET OF A FRAME as the accessibility tree reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct SeenNode {
    /// What kind of widget it is, as the accessibility tree names it.
    pub role: String,
    /// Its words.
    pub label: Option<String>,
    /// Its value: the text of a field.
    pub value: Option<String>,
    /// Where it stands, points.
    pub bounds: Option<egui::Rect>,
    /// Whether a tick box or a chip that stays pressed is ticked; `None` for a widget of another kind.
    pub ticked: Option<qymcad_settings::Switched>,
}

/// WHAT A FRAME SHOWED.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    /// The widgets of the frame.
    pub nodes: Vec<SeenNode>,
    /// What the toolkit was asked to paint.
    pub shapes: Vec<egui::epaint::ClippedShape>,
}

impl Seen {
    /// The first widget whose words are `label`.
    #[must_use]
    pub fn labelled(&self, label: &str) -> Option<&SeenNode> {
        self.nodes.iter().find(|node| node.label.as_deref() == Some(label))
    }
}

/// Words the program said on its board, with their tone.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    /// The tone.
    pub tone: Tone,
    /// The words, in the language of the program.
    pub words: String,
}

/// THE 3D VIEW AS THE WINDOW DRAWS IT NOW: the scene, the camera that projects it into the window (its viewport the
/// rectangle of the view in window points), and the sketch open in it.
#[derive(Clone)]
pub struct ViewSeen {
    /// What is shown.
    pub scene: Arc<Scene>,
    /// The camera of the view shown: the 3D view's own, or the one square on the sheet of the open sketch.
    pub camera: Camera,
    /// The sketch open for editing.
    pub sketch: Option<Id<SketchRec>>,
    /// The part of the view no panel covers: what a person sees of the model, and clicks.
    pub clear: qymcad_view::ScreenRect,
}

/// Whether the program is at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    /// Nothing runs.
    Idle,
    /// A job runs: a rebuild, a file, a trial.
    Working,
}

/// EVERY WORKER OF THE PROGRAM'S POOL KEPT BUSY until this is dropped, as a machine busy with something else keeps
/// them: work the program starts meanwhile waits, so a check sees the card of work in flight frame after frame.
/// Nothing of the program is changed; the workers are taken through the pool's own door, as any task takes one.
pub struct WorkersHeld {
    _release: Vec<std::sync::mpsc::Sender<()>>,
    _tickets: Vec<qymcad_threads::Ticket<()>>,
}

/// THE PROGRAM UNDER A CHECK.
pub struct Harness {
    ctx: egui::Context,
    frontend: Frontend,
    os: Arc<Recording>,
    renderer: CpuRenderer,
    cache: SceneCache,
    screen: ScreenSize,
    time: f64,
    seen: Seen,
    /// Every title the window was told, oldest first.
    titles: Vec<String>,
    /// Every text put on the system's clipboard, oldest first.
    copied: Vec<String>,
    /// The textures the frames uploaded, kept as a backend keeps them, for the picture of the whole window.
    textures: crate::window_picture::WindowTextures,
    /// Pixels per point of the last frame.
    pixels_per_point: f32,
    /// The pixels a point the screen tells the window.
    density: WindowDensity,
    /// Whether the program told the window to close and the next frame brings the request.
    close: CloseAsked,
}

/// Whether the window stands, as [`Harness::window_stands`] answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowStands {
    /// It stands: the program runs, asks, or waits for its work under the card of the closing.
    Open,
    /// The program let it close, or has ended.
    Closed,
}

/// Whether the program told the window to close, as a window of the system takes it: the request reaches the program
/// in the next frame, and the program may still keep the window by cancelling it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CloseAsked {
    /// Not told, or the close cancelled.
    No,
    /// Told to close: the next frame carries the request.
    Asked,
}

impl Harness {
    /// START THE PROGRAM on the home of `start` and run its first frame.
    ///
    /// # Errors
    /// [`StartFailure`]: why the program could not start, in words; the run ended with it.
    pub fn start(start: HarnessStart) -> Result<Harness, StartFailure> {
        let mut harness = Harness::start_greeted(start)?;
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
        let frontend = Frontend::new(program, Canvas::Processor, &ctx);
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

    /// RUN ONE FRAME with `input`: the window's rectangle and the clock are the harness's when the input leaves them
    /// out. What the frame showed is answered and kept.
    pub fn frame(&mut self, mut input: egui::RawInput) -> &Seen {
        self.time += FRAME_SECONDS;
        if input.screen_rect.is_none() {
            input.screen_rect =
                Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(self.screen.width, self.screen.height)));
        }
        if input.time.is_none() {
            input.time = Some(self.time);
        }
        let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        let _density = root.native_pixels_per_point.get_or_insert(self.density.pixels_per_point());
        if self.close == CloseAsked::Asked {
            root.events.push(egui::ViewportEvent::Close);
            self.close = CloseAsked::No;
        }
        let frontend = &mut self.frontend;
        let output = self.ctx.run_ui(input, |ui| frontend.frame(ui));
        self.textures.apply(&output.textures_delta);
        self.pixels_per_point = output.pixels_per_point;
        // the program's one window: a command to a child viewport is not a command to it
        if let Some(viewport) = output.viewport_output.get(&egui::ViewportId::ROOT) {
            for command in &viewport.commands {
                if let egui::ViewportCommand::Title(title) = command {
                    self.titles.push(title.clone());
                } else if matches!(command, egui::ViewportCommand::Close) {
                    self.close = CloseAsked::Asked;
                } else if matches!(command, egui::ViewportCommand::CancelClose) {
                    self.close = CloseAsked::No;
                }
            }
        }
        for command in &output.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                self.copied.push(text.clone());
            }
        }
        let nodes = output
            .platform_output
            .accesskit_update
            .map(|update| {
                update
                    .nodes
                    .iter()
                    .map(|entry| {
                        let node = &entry.1;
                        SeenNode {
                            role: format!("{:?}", node.role()),
                            label: node.label().map(str::to_owned),
                            value: node.value().map(str::to_owned),
                            bounds: node.bounds().map(|rect| toolkit_rect(&rect)),
                            ticked: node.toggled().and_then(|toggled| match toggled {
                                egui::accesskit::Toggled::True => Some(qymcad_settings::Switched::On),
                                egui::accesskit::Toggled::False => Some(qymcad_settings::Switched::Off),
                                egui::accesskit::Toggled::Mixed => None,
                            }),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.seen = Seen { nodes, shapes: output.shapes };
        &self.seen
    }

    /// RUN FRAMES with no input until the program is at rest, at most `frames` of them.
    pub fn settle(&mut self, frames: u32) -> &Seen {
        for _ in 0..frames {
            let _seen = self.frame(egui::RawInput::default());
            if self.busy() == Busy::Idle {
                break;
            }
        }
        &self.seen
    }

    /// What the last frame showed.
    #[must_use]
    pub fn seen(&self) -> &Seen {
        &self.seen
    }

    /// Every title the window was told since the start, oldest first: one per change, never one per frame.
    #[must_use]
    pub fn titles(&self) -> &[String] {
        &self.titles
    }

    /// EVERY TEXT THE PROGRAM PUT ON THE SYSTEM'S CLIPBOARD, oldest first.
    #[must_use]
    pub fn copied(&self) -> &[String] {
        &self.copied
    }

    /// The recent files as the program remembers them, the freshest first.
    #[must_use]
    pub fn recent(&self) -> Vec<PathBuf> {
        self.frontend.program().map(|program| program.world.store.machine().recent.files().to_vec()).unwrap_or_default()
    }

    /// A PICTURE OF THE 3D VIEW, `size` pixels, drawn by the processor's raster from the scene the window shows.
    ///
    /// # Errors
    /// The raster's refusal.
    pub fn picture(&mut self, size: PixelSize) -> Result<Picture, PictureRefused> {
        picture_of(&self.frontend, &mut self.cache, &mut self.renderer, size)
    }

    /// A PICTURE OF THE 3D VIEW drawn by `renderer` the check brings (a graphics card's) from the scene the window
    /// shows, `size` pixels: the same frame [`Harness::picture`] gives the processor.
    ///
    /// # Errors
    /// The renderer's refusal.
    pub fn picture_by(
        &mut self,
        renderer: &mut dyn qymcad_raster::Renderer,
        size: PixelSize,
    ) -> Result<Picture, PictureRefused> {
        picture_of(&self.frontend, &mut self.cache, renderer, size)
    }

    /// A PICTURE OF THE WHOLE WINDOW as the last frame laid it out - bars, panels, boxes and the 3D view's picture -
    /// drawn on the processor, with the count of meshes a GPU callback paints and the picture leaves out.
    ///
    /// # Errors
    /// The raster's refusal of the size.
    pub fn window_picture(&self) -> Result<WindowShot, PictureRefused> {
        let primitives = self.ctx.tessellate(self.seen.shapes.clone(), self.pixels_per_point);
        let across = |points: f32| {
            qymcad_value::grid_cell(f64::from(points * self.pixels_per_point), qymcad_value::CellSide::UNIT)
                .and_then(|cells| u32::try_from(cells).ok())
                .unwrap_or(0)
        };
        let size = PixelSize { width: across(self.screen.width), height: across(self.screen.height) };
        // a size the raster cannot hold is refused before anything is drawn; a count of pixels that does not match the
        // size is refused by the picture itself
        size.checked()?;
        let frame = crate::window_picture::WindowFrame {
            primitives: &primitives,
            textures: &self.textures,
            size: [usize::try_from(size.width).unwrap_or(0), usize::try_from(size.height).unwrap_or(0)],
            pixels_per_point: self.pixels_per_point,
        };
        let drawn = crate::window_picture::draw(&frame);
        let pixels: Vec<Rgba8> = drawn
            .image
            .pixels
            .iter()
            .map(|pixel| {
                let [r, g, b, a] = pixel.to_srgba_unmultiplied();
                Rgba8 { r, g, b, a }
            })
            .collect();
        Ok(WindowShot { picture: Picture::new(size, pixels)?, left_out: drawn.callbacks_left_out })
    }

    /// EVERYTHING THE PROGRAM SAID on its board that its history keeps, oldest first, in its words.
    #[must_use]
    pub fn told(&self) -> Vec<Told> {
        self.told_since(0)
    }

    /// HOW MANY NOTICES THE PROGRAM HAS SAID, the ones its board's history let go counted too: a check remembers it
    /// and reads what was said after with [`Harness::told_since`], right when the history is full.
    #[must_use]
    pub fn told_count(&self) -> u64 {
        self.frontend.program().map_or(0, |program| program.world.session.read().board().told())
    }

    /// Every worker of the program's pool kept busy until the answer is dropped ([`WorkersHeld`]).
    #[must_use]
    pub fn hold_workers(&self) -> WorkersHeld {
        let mut release = Vec::new();
        let mut tickets = Vec::new();
        let Some(program) = self.frontend.program() else {
            return WorkersHeld { _release: release, _tickets: tickets };
        };
        let pool = program.world.pool.budget();
        for _ in 0..pool.threads().get() {
            let (send, wait) = std::sync::mpsc::channel::<()>();
            tickets.push(pool.run(move || {
                let _released = wait.recv();
            }));
            release.push(send);
        }
        WorkersHeld { _release: release, _tickets: tickets }
    }

    /// The words of what the program said in `tone` after it had said `count` notices, oldest first.
    #[must_use]
    pub fn words_since_in(&self, count: u64, tone: Tone) -> Vec<String> {
        self.told_since(count).into_iter().filter(|told| told.tone == tone).map(|told| told.words).collect()
    }

    /// The words of what the program said after it had said `count` notices ([`Harness::told_since`]), oldest first.
    #[must_use]
    pub fn words_since(&self, count: u64) -> Vec<String> {
        self.told_since(count).into_iter().map(|told| told.words).collect()
    }

    /// WHAT THE PROGRAM SAID after it had said `count` notices, oldest first, in its words.
    #[must_use]
    pub fn told_since(&self, count: u64) -> Vec<Told> {
        let Some(program) = self.frontend.program() else { return Vec::new() };
        let words = &program.world.words;
        program
            .world
            .session
            .read()
            .board()
            .told_since(count)
            .map(|told| Told { tone: told.notice.tone, words: words.say(&told.notice.phrase) })
            .collect()
    }

    /// THE TOOLS OF THE REGISTRY THAT CARRY NO CONTRACT, of every workbench and plugin the program registered.
    #[must_use]
    pub fn tools_without_contract(&self) -> Vec<ToolId> {
        self.frontend.program().map(|program| program.world.registry.tools_without_contract()).unwrap_or_default()
    }

    /// THE PRESS OF THE VIEW that takes `tool` with nothing in hand, when the registry holds one: a tool no command row
    /// takes (the drag of a point of a sketch, the label of a dimension dragged) comes into hand by it.
    #[must_use]
    pub fn grab_of(&self, tool: &ToolId) -> Option<GrabBy> {
        let program = self.frontend.program()?;
        program.world.registry.grabs().find(|grab| grab.item.tool.tool == *tool).map(|grab| grab.item.by)
    }

    /// THE CONTRACTS of every tool of the registry, built-in and plugin alike.
    #[must_use]
    pub fn contracts(&self) -> Vec<ToolContract> {
        self.frontend.program().map(|program| program.world.registry.contracts().to_vec()).unwrap_or_default()
    }

    /// The spec of a tool of the registry.
    #[must_use]
    pub fn spec(&self, tool: &ToolId) -> Option<ToolSpec> {
        let program = self.frontend.program()?;
        program.world.registry.tools().get(tool).map(|held| held.spec().clone())
    }

    /// A READ OF THE SESSION: the document shown and its derived data, the history's names, the selection, the board.
    /// Nothing read changes anything.
    pub fn read<R>(&self, read: impl FnOnce(SessionView<'_>) -> R) -> Option<R> {
        self.frontend.program().map(|program| read(program.world.session.read()))
    }

    /// A READ OF THE TOOL IN HAND: its spec, state, stage, the field holding the keyboard, what it told; `None` with
    /// nothing in hand.
    pub fn held<R>(&self, read: impl FnOnce(&ToolView<'_>) -> R) -> Option<R> {
        let program = self.frontend.program()?;
        program.hand.tools.held().map(|view| read(&view))
    }

    /// THE HANDLES OF THE TOOL IN HAND laid for `camera` as the view lays them, at the size of the handles of the
    /// settings: what it draws and what a press hits. `None` with no tool in hand.
    #[must_use]
    pub fn tool_handles(&self, camera: &Camera) -> Option<qymcad_viewport::ToolHandles> {
        let size = self.settings()?.viewport.gizmo;
        self.held(|tool| qymcad_viewport::ToolHandles::lay(tool, camera, size))
    }

    /// THE 3D VIEW as the last frame laid it: the scene made by the scene's one door from what the program holds, the
    /// camera of the view shown and the sketch open.
    pub fn view(&mut self) -> Option<ViewSeen> {
        let program = self.frontend.program()?;
        let world = &program.world;
        let scene = crate::scene::scene_now(world, &crate::scene::held_ask(program), &mut self.cache);
        let read = world.session.read();
        let camera = crate::scene::camera_of(&read.view().view, &scene);
        let clear = read.view().clear.unwrap_or(camera.viewport);
        Some(ViewSeen { scene, camera, sketch: world.sketch(), clear })
    }

    /// THE ELEMENTS THE WORKBENCHES LAY OVER THE VIEW as the window lays them now (the badges of the constraints of the
    /// open sketch), the pointer over nothing: what each stands for and whether it is drawn.
    pub fn laid_over(&self) -> Vec<qymcad_pick::LayoutElement> {
        let Some(program) = self.frontend.program() else { return Vec::new() };
        let hover = qymcad_pick::Hover { hit: None };
        crate::scene::laid_over_by(program, &hover).iter().flat_map(|layout| layout.elements().to_vec()).collect()
    }

    /// THE WORDS THE WORKBENCHES LAY OVER THE VIEW as the window lays them now, in the language of the program: the
    /// work offset beside the zero of a setup, the letters of its axes.
    pub fn words_laid_over(&self) -> Vec<String> {
        let Some(program) = self.frontend.program() else { return Vec::new() };
        let marks = self.marks_laid_over().into_iter();
        let words = |mark| {
            let qymcad_raster::Overlay::Text { phrase, .. } = mark else { return None };
            Some(program.world.words.say(&phrase))
        };
        marks.filter_map(words).collect()
    }

    /// THE MARKS THE WORKBENCHES LAY OVER THE VIEW as the window lays them now: the stocks, the zeros and the paths of
    /// the setups, the overlays of the sketch.
    #[must_use]
    pub fn marks_laid_over(&self) -> Vec<qymcad_raster::Overlay> {
        let Some(program) = self.frontend.program() else { return Vec::new() };
        let hover = qymcad_pick::Hover { hit: None };
        crate::scene::laid_over_by(program, &hover).into_iter().flat_map(|layout| layout.marks()).collect()
    }

    /// HOW MANY RECORDS THE SECTION OF `code` HOLDS, as the add-on that keeps it counts them; `None` for a document
    /// that holds no such section.
    #[must_use]
    pub fn section_records(&self, code: &qymcad_value::Code) -> Option<u32> {
        let program = self.frontend.program()?;
        let section_code = qymcad_tool::SectionCode::new(code.as_str()).ok()?;
        let read = program.world.session.read();
        let section = read.doc().section(code)?;
        Some(program.world.registry.section_records(&section_code, section))
    }

    /// The workbench worked in now.
    #[must_use]
    pub fn bench(&self) -> Option<WorkbenchId> {
        self.frontend.program().and_then(|program| program.world.active_bench())
    }

    /// THE ROWS OF THE SETTINGS WINDOW, each with the value the window shows: the program's own and every row a
    /// workbench registered, in the order of the store.
    #[must_use]
    pub fn setting_rows(&self) -> Vec<SettingShown> {
        let Some(program) = self.frontend.program() else { return Vec::new() };
        let store = &program.world.store;
        let rows = crate::panels::dialogs::shown_rows(&program.world);
        rows.into_iter().map(|row| SettingShown { value: store.value(&row.field), row }).collect()
    }

    /// THE PICTURE OF THE ICON `id` the window draws now: the SVG the cascade of the themes turned on gave, painted in
    /// the scheme.
    #[must_use]
    pub fn icon_svg(&self, id: qymcad_icons::IconId) -> Option<Vec<u8>> {
        use qymcad_ui::ToolIcons as _;
        let program = self.frontend.program()?;
        match program.world.looks.icon(&qymcad_tool::IconRef::Builtin(id))? {
            qymcad_ui::ButtonIcon::Theme(theme) => Some(theme.icon.svg.to_vec()),
            qymcad_ui::ButtonIcon::Glyph(_) => None,
        }
    }

    /// The colours of the scheme the program draws with.
    #[must_use]
    pub fn palette(&self) -> Option<&qymcad_scheme::Palette> {
        self.frontend.program().map(|program| &program.world.looks.palette)
    }

    /// The settings the program runs with.
    #[must_use]
    pub fn settings(&self) -> Option<&Settings> {
        self.frontend.program().map(|program| program.world.store.settings())
    }

    /// The words of `phrase` in the language of the program.
    #[must_use]
    pub fn say(&self, phrase: &Phrase) -> String {
        self.frontend.program().map(|program| program.world.words.say(phrase)).unwrap_or_default()
    }

    /// WHETHER `text` IS WORDS OF THE CATALOGUE, as an entry of the language spoken writes them: a check that takes
    /// kebab-case on screen for a key the catalogue lacks asks this first, so a word written that way in the catalogue
    /// (the way an arc is drawn, "centre-start-end") is not taken for a key.
    #[must_use]
    pub fn is_catalogue_words(&self, text: &str) -> bool {
        self.frontend.program().is_some_and(|program| {
            let words = &program.world.words;
            words.catalogue().entries(words.language()).iter().any(|entry| entry.value.trim() == text.trim())
        })
    }

    /// THE NAME OF A RECORD AS THE TREE WRITES IT on its row, what follows the name with it (a loft's " - union"): a
    /// node by its label (an extrusion by its height), every other record by its shown name; a record with no row by
    /// its shown name; `None` when the program has ended.
    #[must_use]
    pub fn row_name(&self, id: qymcad_doc::AnyId) -> Option<String> {
        let program = self.frontend.program()?;
        let world = &program.world;
        let row = crate::panels::tree::seen::row_words_of(world, id);
        Some(row.unwrap_or_else(|| world.words.name(&crate::panels::tree::record_name(world, id))))
    }

    /// The system as the program saw it: the files it was asked to choose, the messages it was asked to show. A
    /// check answers a chooser through it.
    #[must_use]
    pub fn os(&self) -> &Recording {
        &self.os
    }

    /// The shown revision of the document.
    #[must_use]
    pub fn document(&self) -> Option<qymcad_doc::DocState> {
        self.frontend.program().map(|program| program.world.session.read().state().clone())
    }

    /// THE WINDOW ASKED TO CLOSE, as its cross asks: the program reads it in the next frame.
    pub fn ask_close(&mut self) {
        self.close = CloseAsked::Asked;
    }

    /// Whether the window stands or the program has let it close.
    #[must_use]
    pub fn window_stands(&self) -> WindowStands {
        match self.frontend.program() {
            Some(program) if !program.closes_now() => WindowStands::Open,
            Some(_) | None => WindowStands::Closed,
        }
    }

    /// Whether a job of the program runs, or a value an add-on asked derived waits to be started.
    #[must_use]
    pub fn busy(&self) -> Busy {
        match self.frontend.program() {
            Some(program) if !program.world.session.read().running().is_empty() => Busy::Working,
            Some(program) if program.world.session.read().derived_waits() => Busy::Working,
            Some(_) | None => Busy::Idle,
        }
    }

    /// The characters of `text` the window's fonts have no glyph for, in the family the interface writes with: each
    /// one is drawn as a box. Whitespace is passed over. `None` before the program has started: there is no window
    /// whose fonts to ask, and an empty answer would read as "every letter drawn".
    #[must_use]
    pub fn glyphs_missing(&self, text: &str) -> Option<Vec<char>> {
        let program = self.frontend.program()?;
        Some(
            text.chars().filter(|letter| !qymcad_tool::FontDoor::window_draws(&program.world.fonts, *letter)).collect(),
        )
    }

    /// WHERE THE BAR OF THE TOOLS of the workbench worked in stood in the last frame; `None` when that frame did not
    /// draw it. A button named as a command stands on other panels too (a row of the list of constraints is named as
    /// the constraint's command): the bar is the one place its buttons are read from.
    #[must_use]
    pub fn tools_bar_laid(&self) -> Option<egui::Rect> {
        self.panel_laid(crate::panels::keys::TOOLS)
    }

    /// WHERE THE PANEL `key` STOOD in the last frame; `None` when that frame did not draw it (hidden, or not of the
    /// workbench worked in).
    #[must_use]
    pub fn panel_laid(&self, key: &str) -> Option<egui::Rect> {
        self.frontend.shell().laid_out(&qymcad_settings::PanelKey(key.to_owned()))
    }

    /// What a click on a face takes now: the face in front, or the one behind while the key of seeing through is held
    /// and a tool waits for a face.
    #[must_use]
    pub fn faces_seen(&self) -> qymcad_pick::space::FacesSeen {
        self.frontend.program().map_or(qymcad_pick::space::FacesSeen::Front, |program| {
            crate::panels::viewport::faces_seen(program, &self.ctx)
        })
    }

    /// Whether a click at `at` lands on the 3D view itself: inside the part of it no panel covers, with no window,
    /// popup nor box of a tool over it there, as the last frame laid them.
    #[must_use]
    pub fn view_open_at(&self, at: egui::Pos2) -> bool {
        self.frontend.program().is_some_and(|program| crate::panels::bench::over_view(&self.ctx, program, at))
    }

    /// Whether the last frame painted the sign of a rebuild: it stays up to [`qymcad_ui::SIGN_HOLDS`] after its rebuild
    /// ends, dimming the panels or veiling the view.
    #[must_use]
    pub fn sign_shown(&self) -> bool {
        qymcad_ui::rebuild_sign_shown(&self.ctx).is_some()
    }

    /// Whether a turn of the wheel still moves what it was turned over: the toolkit spreads it over several frames.
    #[must_use]
    pub fn wheel_runs_on(&self) -> bool {
        self.ctx.input(egui::InputState::is_scrolling)
    }

    /// Whether a dialog of the shell is open.
    #[must_use]
    pub fn dialog_open(&self, id: &str) -> bool {
        self.frontend.shell().shown(&qymcad_shell::DialogId::new(id)) == Some(qymcad_shell::Shown::Open)
    }

    /// END THE PROGRAM as a closed window ends it: the session waits for its jobs, the run ends.
    pub fn quit(mut self) {
        self.frontend.end();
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

/// A rectangle of the accessibility tree as the toolkit's: the tree keeps the toolkit's f32 points as f64.
fn toolkit_rect(rect: &egui::accesskit::Rect) -> egui::Rect {
    let narrow = qymcad_math::single;
    egui::Rect::from_min_max(egui::pos2(narrow(rect.x0), narrow(rect.y0)), egui::pos2(narrow(rect.x1), narrow(rect.y1)))
}

/// A picture of the 3D view of the program `frontend` runs, `size` pixels, drawn by `renderer`; refused as empty when
/// no program runs.
fn picture_of(
    frontend: &Frontend,
    cache: &mut SceneCache,
    renderer: &mut dyn qymcad_raster::Renderer,
    size: PixelSize,
) -> Result<Picture, PictureRefused> {
    let Some(program) = frontend.program() else {
        return Err(PictureRefused::Empty { size });
    };
    let hand = crate::scene::held_ask(program);
    let tool = program.hand.tools.held();
    let pictured = crate::scene::Pictured { world: &program.world, hand: &hand, tool: tool.as_ref() };
    crate::scene::picture(&pictured, cache, renderer, size)
}
