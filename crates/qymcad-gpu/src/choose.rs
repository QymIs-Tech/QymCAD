//! THE CHOICE OF THE GRAPHICS ADAPTER: every adapter the system offers for the window, probed for the sample counts
//! the formats of the picture take on it, drawn on before it is trusted, and handed to the one plan of the run
//! ([`plan_graphics`]). The one job owned here: turn the adapters of the toolkit into the offers the plan is made
//! from, and the plan back into the adapter it names.
//!
//! Reported behaviour: the samples a pixel were clamped against a fixed list before the device was asked, and a
//! request of 8 became 4 on a card that draws with 8; the antialiasing was decided by three process flags and the
//! adapter picked lived in a file of the crash folder. Here the probe comes first, the plan clamps against it, and the
//! answer is one value.
//!
//! Reported behaviour: on some cards the window opened and the bodies were not there - an RX 580 under DX12 drew a
//! transparent picture with several samples a pixel (wgpu issue 3838). Nothing fails when that happens; the only way
//! to know is to draw and look. So the adapters are drawn on in the order the plan ranks them, the first that draws
//! is taken, and one that draws only with one sample is planned without antialiasing.

use std::collections::BTreeSet;
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use qymcad_diag::{
    AdapterOffer, DeviceKind, Draws, GraphicsAsk, GraphicsLadder, GraphicsPlan, JournalEvent, PlannedAdapter,
    plan_graphics, ranked,
};
use qymcad_home::Platform;
use qymcad_math::{PackedDirection, Point3, Rgb};
use qymcad_raster::{Canvas, Grid, PixelAt, PixelGrid, PixelSize};
use qymcad_scene::{
    BlockStats, ChunkPlace, ChunkRoom, Fill, GeometryKey, GpuBlocks, GpuPiece, GpuPoint, GpuVertex, LookRow, Paint,
    Pass, PieceOf,
};
use qymcad_settings::{AdapterChoice, AdapterPick, Backend, Choice, GhostAlpha, GraphicsStep, MachineState, Samples};
use qymcad_view::{Camera, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect, StandardView, orbit_of};

use crate::overlays::MarkCount;
use crate::pipelines::{COLOUR_FORMAT, DEPTH_FORMAT};
use crate::renderer::Work;
use crate::seen::SeenItems;
use crate::{GpuDevice, GpuRefused, GpuRenderer};

/// The side of the picture a self-test draws, pixels: small, so a test on the processor costs little.
const TEST_SIDE: u32 = 64;
/// The square of the self-test spans this share of the picture's side, so the middle quarter lies wholly inside it.
const SQUARE_SHARE: f64 = 0.8;
/// A pixel of the middle quarter counts as covered past this coverage.
const COVERED_ALPHA: u8 = 128;
/// The grey the square is filled with.
const SQUARE_GREY: u8 = 192;

/// What the choice is asked: the adapter the person picked, the step of this run and the backend it keeps away from,
/// and the samples of the settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceAsk {
    /// The adapter the person picked, from the machine state.
    pub wanted: AdapterChoice,
    /// The step of the safe-graphics ladder this run draws at ([`GraphicsLadder::after`]).
    pub step: GraphicsStep,
    /// The backend to keep away from ([`GraphicsLadder::avoided`]).
    pub avoid: Option<Backend>,
    /// The samples of the settings.
    pub asked: Samples,
    /// The adapter that drew the last run that opened its window, from the machine state.
    pub drew: Option<AdapterPick>,
    /// The system the program runs on.
    pub platform: Platform,
    /// A part of the name of the adapter the environment asks for (`WGPU_ADAPTER_NAME`).
    pub named: Option<String>,
}

impl ChoiceAsk {
    /// The ask of a run on this system after the journal `previous` of the run before: its step and its avoided
    /// backend from the ladder, which reads the same journal the lifecycle took the step from; the adapter the person
    /// picked and the one that drew last from the machine state `machine`; the samples `asked` of the settings; no
    /// adapter named by the environment ([`ChoiceAsk::named_by`]).
    #[must_use]
    pub fn after(previous: &[JournalEvent], machine: &MachineState, asked: Samples) -> ChoiceAsk {
        ChoiceAsk {
            wanted: machine.adapter.clone(),
            step: GraphicsLadder::after(previous),
            avoid: GraphicsLadder::avoided(previous),
            asked,
            drew: machine.drew.clone(),
            platform: Platform::current(),
            named: None,
        }
    }

    /// The ask with the adapter the environment names put first, `named` a part of its name.
    #[must_use]
    pub fn named_by(self, named: Option<String>) -> ChoiceAsk {
        ChoiceAsk { named, ..self }
    }
}

/// THE GRAPHICS OF THE RUN: the plan (adapter, backend, samples, step), decided once at start, and the adapter of the
/// toolkit it names. Every renderer of the run is made from it; nothing else holds a sample count or a step.
#[derive(Debug, Clone)]
pub struct GraphicsChoice {
    plan: GraphicsPlan,
    adapter: Option<wgpu::Adapter>,
    offers: Vec<AdapterOffer>,
}

impl GraphicsChoice {
    /// THE PLAN AMONG `offers` already probed, with no device of the toolkit behind them: the adapters a machine
    /// described its offers by, as the window's choice plans them. The plan is the window's own ([`plan_graphics`]);
    /// [`GraphicsChoice::adapter`] is none, so nothing opens a device on it.
    #[must_use]
    pub fn among(offers: Vec<AdapterOffer>, ask: &ChoiceAsk) -> GraphicsChoice {
        GraphicsChoice { plan: plan_graphics(&graphics_ask(ask, &offers)), adapter: None, offers }
    }

    /// The plan.
    #[must_use]
    pub fn plan(&self) -> &GraphicsPlan {
        &self.plan
    }

    /// The adapter of the plan; none when the system offered none.
    #[must_use]
    pub fn adapter(&self) -> Option<&wgpu::Adapter> {
        self.adapter.as_ref()
    }

    /// Every adapter offered, as probed and as far as it was drawn on.
    #[must_use]
    pub fn offers(&self) -> &[AdapterOffer] {
        &self.offers
    }

    /// The events the run journal takes: every adapter offered, then the plan the window opens with, or that no
    /// adapter was offered. A report of a machine that would not start is otherwise a blank page.
    #[must_use]
    pub fn journal(&self) -> Vec<JournalEvent> {
        let mut events: Vec<JournalEvent> =
            self.offers.iter().map(|offer| JournalEvent::AdapterOffered { offer: offer.clone() }).collect();
        events.push(match self.plan.adapter {
            PlannedAdapter::Offer(_) => JournalEvent::Graphics { plan: self.plan.clone() },
            PlannedAdapter::NoneOffered => JournalEvent::NoAdapter,
        });
        events
    }

    /// Opens a device on the adapter of the plan.
    ///
    /// # Errors
    /// [`GpuRefused::NoAdapter`] when the system offered none, and the refusals of [`GpuDevice::open`].
    pub fn open(&self) -> Result<GpuDevice, GpuRefused> {
        GpuDevice::open(self.adapter.as_ref().ok_or(GpuRefused::NoAdapter)?)
    }

    /// A renderer on a device of its own, drawing by the plan.
    ///
    /// # Errors
    /// The refusals of [`GraphicsChoice::open`] and [`GpuRenderer::new`].
    pub fn renderer(&self) -> Result<GpuRenderer, GpuRefused> {
        GpuRenderer::new(self.open()?, self.plan.clone())
    }
}

/// THE GRAPHICS OF THE RUN, chosen from the adapters the toolkit enumerated: the ones that draw into `surface` (every
/// one when there is no surface, as for a picture drawn without a window), each probed for its sample counts, drawn
/// on in the order the plan ranks them until one draws, and the plan made from what was found.
#[must_use]
pub fn choose_graphics(
    adapters: &[wgpu::Adapter],
    surface: Option<&wgpu::Surface<'_>>,
    ask: &ChoiceAsk,
) -> GraphicsChoice {
    let fit: Vec<&wgpu::Adapter> =
        adapters.iter().filter(|adapter| surface.is_none_or(|s| draws_into(adapter, s))).collect();
    let mut offers: Vec<AdapterOffer> = fit.iter().map(|adapter| offer_of(adapter)).collect();
    let mut tested: BTreeSet<usize> = BTreeSet::new();
    for next in ranked(&graphics_ask(ask, &offers)) {
        let Some(index) = (0..offers.len()).find(|i| !tested.contains(i) && offers.get(*i) == Some(&next)) else {
            continue;
        };
        tested.insert(index);
        let (Some(adapter), Some(offer)) = (fit.get(index), offers.get_mut(index)) else { continue };
        offer.draws = self_test(adapter, offer);
        if matches!(offer.draws, Draws::Yes | Draws::NoAntialiasing) {
            break;
        }
    }
    let mut choice = GraphicsChoice::among(offers, ask);
    choice.adapter = match &choice.plan.adapter {
        PlannedAdapter::Offer(chosen) => {
            choice.offers.iter().position(|offer| offer == chosen).and_then(|i| fit.get(i)).map(|a| (*a).clone())
        }
        PlannedAdapter::NoneOffered => None,
    };
    choice
}

/// THE CHOICE OF THE ADAPTER OF THE WINDOWS OF A RUN: each window the toolkit opens asks it which adapter draws into
/// its surface ([`WindowChoice::select`]); a window that did not open on the adapter chosen leaves it out of the next
/// ([`WindowChoice::refuse`]), one that lost its device is opened again as [`WindowChoice::lost`] says. Shared with the
/// selector the toolkit runs on its own, so its state is behind a lock.
#[derive(Debug)]
pub struct WindowChoice {
    ask: ChoiceAsk,
    held: Mutex<WindowHeld>,
}

/// What the choice of the windows of a run holds: the choice of the last window, the adapters a window of the run did
/// not open on or lost, and how often one lost its device.
#[derive(Debug, Default)]
struct WindowHeld {
    choice: Option<GraphicsChoice>,
    refused: Vec<AdapterOffer>,
    losses: Losses,
}

/// How often a window of the run lost its device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Losses {
    /// Never.
    #[default]
    None,
    /// Once.
    One,
    /// Again after that: the graphics cards of the run are not trusted any more.
    More,
}

/// WHERE THE NEXT WINDOW OF A RUN OPENS after one lost its device ([`WindowChoice::lost`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterLoss {
    /// On the adapter of the window lost, among the others: a card reset once draws on.
    AsBefore,
    /// On an adapter other than the one lost, left out for the rest of the run; the event to journal.
    WithoutIt(JournalEvent),
    /// Nowhere: no adapter was chosen for the window lost.
    Nowhere,
}

/// A window whose device is lost sooner than this after it opened is not opened on the same adapter again: a card that
/// was reset once draws on, one that cannot draw the window loses it again at once.
const SHORT_LIFE: Duration = Duration::from_secs(10);

impl WindowChoice {
    /// The choice of the windows of a run, as `ask` asks it.
    #[must_use]
    pub fn new(ask: ChoiceAsk) -> WindowChoice {
        WindowChoice { ask, held: Mutex::new(WindowHeld::default()) }
    }

    /// The held state, whatever a thread that held it did: the choice in it stays a choice.
    fn held(&self) -> std::sync::MutexGuard<'_, WindowHeld> {
        self.held.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// THE ADAPTER THAT DRAWS INTO `surface` among `adapters`, those a window of the run did not open on left out
    /// ([`choose_graphics`]); the choice is kept for [`WindowChoice::choice`].
    ///
    /// # Errors
    /// The words of the refusal when no adapter is left: a `String`, as the window's toolkit takes the answer of its
    /// selector of adapters; it goes on into the toolkit's own error, which the start journals.
    pub fn select(
        &self,
        adapters: &[wgpu::Adapter],
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<wgpu::Adapter, String> {
        let mut held = self.held();
        let left: Vec<wgpu::Adapter> = adapters
            .iter()
            .filter(|adapter| !held.refused.iter().any(|offer| names(offer, adapter)))
            .cloned()
            .collect();
        // cards that were lost twice are asked last of all: the processor draws the window where the system offers it
        let step = if held.losses == Losses::More { GraphicsStep::Processor } else { self.ask.step };
        let choice = choose_graphics(&left, surface, &ChoiceAsk { step, ..self.ask.clone() });
        let adapter = choice.adapter().cloned();
        held.choice = Some(choice);
        adapter.ok_or_else(|| "no adapter left draws into the window".to_owned())
    }

    /// The window did not open on the adapter chosen, the toolkit said `reason`: the adapter is left out of the next
    /// window of the run. The event to journal; `None` when no adapter was chosen, so nothing is left to try.
    pub fn refuse(&self, reason: &str) -> Option<JournalEvent> {
        let mut held = self.held();
        let offer = match held.choice.as_ref().map(|choice| &choice.plan().adapter) {
            Some(PlannedAdapter::Offer(offer)) => offer.clone(),
            Some(PlannedAdapter::NoneOffered) | None => return None,
        };
        held.refused.push(offer.clone());
        held.choice = None;
        Some(JournalEvent::WindowRefused { offer, reason: reason.to_owned() })
    }

    /// THE WINDOW LOST ITS DEVICE `lived` after it opened: the first time in the run the next one opens as it did; when
    /// it lived shorter than ten seconds, or a window was lost before it, the adapter is left out, and from the second
    /// loss on the processor draws the windows of the run where the system offers it ([`GraphicsStep::Processor`]).
    /// Every loss after the first leaves one adapter out, so a run opens its window again a bounded number of times.
    pub fn lost(&self, lived: Duration) -> AfterLoss {
        let losses = {
            let mut held = self.held();
            held.losses = match held.losses {
                Losses::None => Losses::One,
                Losses::One | Losses::More => Losses::More,
            };
            held.losses
        };
        if losses == Losses::One && lived >= SHORT_LIFE {
            return AfterLoss::AsBefore;
        }
        self.refuse("the graphics device of the window was lost").map_or(AfterLoss::Nowhere, AfterLoss::WithoutIt)
    }

    /// The choice the last window was opened with.
    #[must_use]
    pub fn choice(&self) -> Option<GraphicsChoice> {
        self.held().choice.clone()
    }

    /// The adapters a window of the run did not open on, in the order refused.
    #[must_use]
    pub fn refused(&self) -> Vec<AdapterOffer> {
        self.held().refused.clone()
    }
}

/// Whether `offer` names `adapter`: its name and its backend, as the plan names an adapter.
fn names(offer: &AdapterOffer, adapter: &wgpu::Adapter) -> bool {
    let info = adapter.get_info();
    offer.name == info.name && offer.backend == backend_of(info.backend)
}

/// WHETHER `adapter` DRAWS INTO THE WINDOW'S `surface`: the adapter says it supports the surface and gives it a format
/// to configure. An adapter that says yes and gives no format makes the window's toolkit panic configuring the surface
/// ("The surface isn't supported by this adapter"); seen on a hybrid laptop with the adapter chosen without the window
/// (gfx-rs/wgpu#2290).
fn draws_into(adapter: &wgpu::Adapter, surface: &wgpu::Surface<'_>) -> bool {
    adapter.is_surface_supported(surface) && !surface.get_capabilities(adapter).formats.is_empty()
}

/// What the plan is made from.
fn graphics_ask(ask: &ChoiceAsk, offers: &[AdapterOffer]) -> GraphicsAsk {
    GraphicsAsk {
        offers: offers.to_vec(),
        wanted: ask.wanted.clone(),
        step: ask.step,
        avoid: ask.avoid,
        asked: ask.asked,
        drew: ask.drew.clone(),
        platform: ask.platform,
        named: ask.named.clone(),
    }
}

/// The features a device on `adapter` is opened with.
pub(crate) fn device_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
}

/// The graphics interface an adapter of wgpu is offered through, as the plan and the machine state name it.
fn backend_of(backend: wgpu::Backend) -> Backend {
    match backend {
        wgpu::Backend::Dx12 => Backend::Dx12,
        wgpu::Backend::Metal => Backend::Metal,
        wgpu::Backend::Vulkan => Backend::Vulkan,
        wgpu::Backend::Gl => Backend::Gl,
        wgpu::Backend::Noop | wgpu::Backend::BrowserWebGpu => Backend::Other,
    }
}

/// One adapter as the plan reads it, not yet drawn on.
fn offer_of(adapter: &wgpu::Adapter) -> AdapterOffer {
    let info = adapter.get_info();
    AdapterOffer {
        name: info.name,
        kind: match info.device_type {
            wgpu::DeviceType::DiscreteGpu => DeviceKind::Discrete,
            wgpu::DeviceType::IntegratedGpu => DeviceKind::Integrated,
            wgpu::DeviceType::VirtualGpu => DeviceKind::Virtual,
            wgpu::DeviceType::Cpu => DeviceKind::Cpu,
            wgpu::DeviceType::Other => DeviceKind::Other,
        },
        backend: backend_of(info.backend),
        draws: Draws::Untested,
        samples: probe_samples(adapter),
    }
}

/// THE SAMPLE COUNTS THE PICTURE TAKES ON AN ADAPTER: those both its colour and its depth format support, as the
/// adapter reports them when it offers its own format features, as every device guarantees them otherwise. The
/// specification guarantees one and four; offered eight without asking, a card that could not do it made the program
/// unable to start.
fn probe_samples(adapter: &wgpu::Adapter) -> BTreeSet<Samples> {
    let features = adapter.features();
    let flags = |format: wgpu::TextureFormat| {
        if features.contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES) {
            adapter.get_texture_format_features(format).flags
        } else {
            format.guaranteed_format_features(features).flags
        }
    };
    let colour = flags(COLOUR_FORMAT);
    let depth = flags(DEPTH_FORMAT);
    <Samples as Choice>::ALL
        .iter()
        .copied()
        .filter(|samples| {
            colour.sample_count_supported(samples.count()) && depth.sample_count_supported(samples.count())
        })
        .collect()
}

/// DOES THIS ADAPTER DRAW: with four samples when it takes them, and else or failing that with one.
fn self_test(adapter: &wgpu::Adapter, offer: &AdapterOffer) -> Draws {
    if offer.samples.contains(&Samples::Four) && square_drawn(adapter, offer, Samples::Four) == Square::Drawn {
        return Draws::Yes;
    }
    if square_drawn(adapter, offer, Samples::Off) == Square::Drawn { Draws::NoAntialiasing } else { Draws::No }
}

/// What a self-test saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Square {
    /// The middle quarter of the picture was covered.
    Drawn,
    /// It was not, or the device refused on the way.
    Missing,
}

/// The square of the self-test drawn through the renderer's own pipelines and read back, any refusal or unwinding of
/// the toolkit on the way a miss.
fn square_drawn(adapter: &wgpu::Adapter, offer: &AdapterOffer, samples: Samples) -> Square {
    let covered = std::panic::catch_unwind(AssertUnwindSafe(|| square_covered(adapter, offer, samples)));
    let quarter = (TEST_SIDE / 2) * (TEST_SIDE / 2);
    match covered {
        Ok(Some(covered)) if covered >= quarter => Square::Drawn,
        Ok(Some(_) | None) | Err(_) => Square::Missing,
    }
}

/// How many pixels of the middle quarter of the self-test's picture the square covers.
fn square_covered(adapter: &wgpu::Adapter, offer: &AdapterOffer, samples: Samples) -> Option<u32> {
    let gpu = GpuDevice::open(adapter).ok()?;
    let plan = GraphicsPlan { adapter: PlannedAdapter::Offer(offer.clone()), samples, step: GraphicsStep::AsChosen };
    let mut renderer = GpuRenderer::new(gpu, plan).ok()?;
    let side = PixelSize { width: TEST_SIDE, height: TEST_SIDE };
    let blocks = square_blocks();
    let camera = square_camera();
    let palette = qymcad_scheme::dark();
    let seen = SeenItems::default();
    let work = Work {
        blocks: &blocks,
        seen: &seen,
        camera: &camera,
        palette: &palette,
        grid: Grid::Hidden,
        canvas: Canvas::Clear,
        ghost: GhostAlpha::default(),
        pixels: side,
        pixel_grid: PixelGrid::of(&camera, side)?,
        edge_pieces: 0,
        marks: MarkCount::default(),
        under: MarkCount::default(),
        places: &[],
    };
    renderer.draw_work(&work).ok()?;
    if !renderer.take_faults().is_empty() {
        return None;
    }
    let picture = qymcad_raster::Renderer::read_back(&mut renderer, side)?;
    let quarter = TEST_SIDE / 4..TEST_SIDE * 3 / 4;
    let covered = quarter
        .clone()
        .flat_map(|y| quarter.clone().map(move |x| ScreenPixel { x, y }))
        .filter(|p| picture.at(PixelAt { column: p.x, row: p.y }).is_some_and(|pixel| pixel.a > COVERED_ALPHA))
        .count();
    u32::try_from(covered).ok()
}

/// A pixel of the self-test's picture.
#[derive(Clone, Copy)]
struct ScreenPixel {
    x: u32,
    y: u32,
}

/// The square of the self-test: two millimetres a side round the origin in the plane Z = 0, wound both ways so one
/// winding faces the eye, filled flat in grey.
fn square_blocks() -> GpuBlocks {
    let corner =
        |x: f32, y: f32| GpuVertex { at: GpuPoint { x, y, z: 0.0 }, slot: 0, normal: PackedDirection::default() };
    let vertices: Arc<[GpuVertex]> =
        vec![corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)].into();
    let indices: Arc<[u32]> = vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].into();
    let piece = GpuPiece {
        of: PieceOf::Caps,
        vertices,
        indices,
        coarse: Arc::default(),
        first_row: 0,
        rows: 1,
        place: ChunkPlace { chunk: 0, first_vertex: 0, first_index: 0 },
        world: qymcad_math::Placement::IDENTITY,
        made: qymcad_scene::PieceMade { entry: 1, part: 0 },
    };
    let grey = Rgb { r: SQUARE_GREY, g: SQUARE_GREY, b: SQUARE_GREY };
    GpuBlocks {
        pieces: vec![piece],
        resting: Vec::new(),
        rooms: vec![ChunkRoom { vertices: 4, indices: 12 }],
        looks: vec![LookRow { tint: grey, paint: Paint::Plain, pass: Pass::Solid, fill: Fill::Flat }],
        stats: BlockStats::default(),
        geometry: GeometryKey { digest: 1 },
    }
}

/// The camera of the self-test: looking down on the square, which spans [`SQUARE_SHARE`] of the picture.
fn square_camera() -> Camera {
    let side = f64::from(TEST_SIDE);
    let scale = Scale::px_per_mm(side * 0.5 * SQUARE_SHARE);
    Camera {
        frame: qymcad_math::Placement::IDENTITY,
        orbit: orbit_of(StandardView::Top),
        target: Point3::ORIGIN,
        scale,
        framed_at: scale,
        projection: Projection::Ortho,
        viewport: ScreenRect { min: ScreenPoint { x: 0.0, y: 0.0 }, max: ScreenPoint { x: side, y: side } },
        scene: SceneExtent::Unmeasured,
    }
}
