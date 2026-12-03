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
use std::sync::Arc;

use qymcad_diag::{
    AdapterOffer, DeviceKind, Draws, GraphicsAsk, GraphicsLadder, GraphicsPlan, JournalEvent, PlannedAdapter,
    plan_graphics, ranked,
};
use qymcad_math::{PackedDirection, Point3, Rgb};
use qymcad_raster::{Canvas, Grid, PixelAt, PixelGrid, PixelSize};
use qymcad_scene::{
    BlockStats, ChunkPlace, Fill, GeometryKey, GpuBlocks, GpuPiece, GpuPoint, GpuVertex, LookRow, Paint, Pass, PieceOf,
};
use qymcad_settings::{AdapterChoice, Backend, Choice, GhostAlpha, GraphicsStep, Samples};
use qymcad_view::{Camera, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect, StandardView, orbit_of};

use crate::overlays::MarkCount;
use crate::pipelines::{COLOUR_FORMAT, DEPTH_FORMAT};
use crate::renderer::Work;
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
}

impl ChoiceAsk {
    /// The ask of a run after the journal `previous` of the run before: its step and its avoided backend from the
    /// ladder, which reads the same journal the lifecycle took the step from.
    #[must_use]
    pub fn after(previous: &[JournalEvent], wanted: AdapterChoice, asked: Samples) -> ChoiceAsk {
        ChoiceAsk { wanted, step: GraphicsLadder::after(previous), avoid: GraphicsLadder::avoided(previous), asked }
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

    /// The features a device of the plan is opened with: the adapter's own format features when it offers them, so
    /// the samples probed on the adapter are the samples the device draws with. The window's toolkit is given these
    /// when it opens the device itself.
    #[must_use]
    pub fn device_features(&self) -> wgpu::Features {
        self.adapter.as_ref().map_or(wgpu::Features::empty(), device_features)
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
        adapters.iter().filter(|adapter| surface.is_none_or(|s| adapter.is_surface_supported(s))).collect();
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

/// What the plan is made from.
fn graphics_ask(ask: &ChoiceAsk, offers: &[AdapterOffer]) -> GraphicsAsk {
    GraphicsAsk {
        offers: offers.to_vec(),
        wanted: ask.wanted.clone(),
        step: ask.step,
        avoid: ask.avoid,
        asked: ask.asked,
    }
}

/// The features a device on `adapter` is opened with.
pub(crate) fn device_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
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
        backend: match info.backend {
            wgpu::Backend::Dx12 => Backend::Dx12,
            wgpu::Backend::Metal => Backend::Metal,
            wgpu::Backend::Vulkan => Backend::Vulkan,
            wgpu::Backend::Gl => Backend::Gl,
            wgpu::Backend::Noop | wgpu::Backend::BrowserWebGpu => Backend::Other,
        },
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
    let work = Work {
        blocks: &blocks,
        camera: &camera,
        palette: &palette,
        grid: Grid::Hidden,
        canvas: Canvas::Clear,
        ghost: GhostAlpha::default(),
        pixels: side,
        pixel_grid: PixelGrid::of(&camera, side)?,
        segments: 0,
        marks: MarkCount::default(),
        edge_worlds: &[],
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
        first_row: 0,
        rows: 1,
        place: ChunkPlace { chunk: 0, first_vertex: 0, first_index: 0 },
        world: qymcad_math::Placement::IDENTITY,
        made: qymcad_scene::PieceMade { entry: 1, part: 0 },
    };
    let grey = Rgb { r: SQUARE_GREY, g: SQUARE_GREY, b: SQUARE_GREY };
    GpuBlocks {
        pieces: vec![piece],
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
