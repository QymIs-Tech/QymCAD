//! THE GRAPHICS OF THE RUN, chosen ON THE WINDOW: the toolkit makes the window and its surface, then asks the program
//! which adapter draws into it ([`WgpuSetup::CreateNew`] with an adapter selector). Every adapter the system offers is
//! kept only where it gives the surface a format, probed and drawn on by the graphics crate
//! ([`qymcad_gpu::choose_graphics`]) at the step of the safe-graphics ladder the last run's journal asks for, and the
//! device the window opens on the adapter planned is the one the 3D view draws with. A window that does not open on the
//! adapter planned is opened again in the same run with that adapter left out ([`WindowChoice::refuse`]). When the
//! person chose the processor, or the ladder stepped down to it, the 3D view is drawn by the processor's raster and the
//! window still opens on the card the plan names.
//!
//! Reported behaviour: on laptops with the graphics of the processor and a card of their own the program did not start,
//! because the adapter was chosen before the window, with no surface to ask, and the window's toolkit panicked
//! configuring a surface the adapter could not draw into; people set `WGPU_BACKEND=vulkan` by hand to start at all.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui_wgpu::{self, RenderState, WgpuSetup, WgpuSetupCreateNew};
use egui::mutex::RwLock;
use qymcad_diag::{AdapterOffer, GraphicsPlan, JournalEvent, JournalSink, Lifecycle, OsLine, PlannedAdapter};
use qymcad_gpu::{AfterLoss, ChoiceAsk, GpuDevice, GpuRenderer, GraphicsChoice, WindowChoice};
use qymcad_notice::Notice;
use qymcad_settings::{AdapterPick, Engine, GraphicsStep, Saved, SettingsStore};
use qymcad_viewport::PictureTexture;

use crate::said::AppSaid;
use crate::start::window_texture::WindowTexture;

/// WHAT DRAWS THE 3D VIEW THIS RUN, as the program keeps it to say.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Drawing {
    /// The plan of the run, when the adapters were asked.
    pub(crate) plan: Option<GraphicsPlan>,
    /// Who draws.
    pub(crate) by: DrawnBy,
    /// The adapters a window of this run did not open on before the one that draws.
    pub(crate) refused: Vec<AdapterOffer>,
}

/// Who draws the 3D view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrawnBy {
    /// A graphics card.
    Card,
    /// The processor's raster.
    Processor,
}

impl Drawing {
    /// What draws, in words: the adapter of the plan for a card, the processor's raster otherwise.
    pub(crate) fn said(&self) -> qymcad_phrase::Phrase {
        let what = match (&self.by, self.plan.as_ref().map(|plan| &plan.adapter)) {
            (DrawnBy::Card, Some(PlannedAdapter::Offer(offer))) => qymcad_phrase::Arg::Text(offer.name.clone()),
            (DrawnBy::Card, Some(PlannedAdapter::NoneOffered) | None) => qymcad_phrase::Arg::Phrase(Box::new(
                qymcad_phrase::Phrase::new(qymcad_phrase::key!("settings-graphics-unknown")),
            )),
            (DrawnBy::Processor, _) => qymcad_phrase::Arg::Phrase(Box::new(qymcad_phrase::Phrase::new(
                qymcad_phrase::key!("settings-engine-cpu"),
            ))),
        };
        qymcad_phrase::Phrase::new(qymcad_phrase::key!("settings-graphics-drawing-with")).with("what", what)
    }

    /// Whether a graphics card was offered this run: a card the plan names, whether or not the person chose to draw
    /// on the processor.
    pub(crate) fn card(&self) -> qymcad_ui::Card {
        match self.plan.as_ref().map(|plan| &plan.adapter) {
            Some(PlannedAdapter::Offer(offer)) if offer.kind != qymcad_diag::DeviceKind::Cpu => {
                qymcad_ui::Card::Offered
            }
            Some(PlannedAdapter::Offer(_) | PlannedAdapter::NoneOffered) | None => qymcad_ui::Card::Absent,
        }
    }

    /// The adapter that drew this run, for the machine's memory: kept once the first frame is drawn on it, so a card
    /// that opens the window and dies on its first frame is not tried first again. None when the processor draws.
    pub(crate) fn drew(&self) -> Option<AdapterPick> {
        match (self.plan.as_ref().map(|plan| &plan.adapter), self.by) {
            (Some(PlannedAdapter::Offer(offer)), DrawnBy::Card) => Some(offer.pick()),
            (Some(PlannedAdapter::Offer(_) | PlannedAdapter::NoneOffered) | None, _) => None,
        }
    }

    /// KEEP THE ADAPTER THAT DREW in the machine's memory of `store`, for the next start to try first; written only
    /// when it changed. The refusal of a machine file that could not be written, to say.
    pub(crate) fn keep_drew(&self, store: &mut SettingsStore) -> Option<qymcad_home::Refusal> {
        let drew = self.drew()?;
        if store.machine().drew.as_ref() == Some(&drew) {
            return None;
        }
        match store.remember(|machine| machine.drew = Some(drew)) {
            Saved::NotWritten(refusal) => Some(refusal),
            Saved::Written | Saved::Unchanged => None,
        }
    }

    /// The antialiasing of the card planned this run, for the row of the settings: the counts it takes and the count
    /// drawn with; none when no card was planned, or the processor draws.
    pub(crate) fn samples(&self) -> Option<qymcad_ui::CardSamples> {
        let plan = self.plan.as_ref()?;
        match (&plan.adapter, self.by) {
            (PlannedAdapter::Offer(offer), DrawnBy::Card) => {
                Some(qymcad_ui::CardSamples { takes: offer.samples.clone(), draws: plan.samples })
            }
            (PlannedAdapter::Offer(_) | PlannedAdapter::NoneOffered, _) => None,
        }
    }

    /// The processor draws, and no adapter was asked: a check, or a run without a window.
    pub(crate) fn processor() -> Drawing {
        Drawing { plan: None, by: DrawnBy::Processor, refused: Vec::new() }
    }

    /// What the person should be told about the graphics of this run: the step the ladder took, and the processor
    /// drawing when a card was looked for and none draws.
    pub(crate) fn told(&self) -> Vec<Notice> {
        let mut said: Vec<Notice> = self
            .plan
            .iter()
            .flat_map(GraphicsPlan::told)
            .map(|step| Notice::of(&AppSaid::GraphicsStepped { step }))
            .collect();
        if self.by == DrawnBy::Processor && self.plan.is_some() {
            let name = match self.plan.as_ref().map(|plan| &plan.adapter) {
                Some(PlannedAdapter::Offer(offer)) => offer.name.clone(),
                Some(PlannedAdapter::NoneOffered) | None => OsLine::of_this_machine().as_str().to_owned(),
            };
            said.push(Notice::of(&AppSaid::DrawnByProcessor { name }));
        }
        if let (Some(PlannedAdapter::Offer(drawing)), Some(first)) =
            (self.plan.as_ref().map(|plan| &plan.adapter), self.refused.first())
        {
            said.push(Notice::of(&AppSaid::WindowRefused {
                refused: first.name.clone(),
                drawing: drawing.name.clone(),
            }));
        }
        said
    }
}

/// THE RENDERER the 3D view draws with.
pub(crate) enum Canvas {
    /// The graphics card, on the device the window shares.
    Card(Box<CardCanvas>),
    /// The processor's raster.
    Processor,
}

/// THE GRAPHICS CARD drawing the 3D view, and how the window shows its pictures.
pub(crate) struct CardCanvas {
    /// The renderer.
    pub(crate) renderer: GpuRenderer,
    /// How a picture it drew becomes a texture of the window.
    pub(crate) way: Box<dyn PictureTexture<GpuRenderer>>,
}

/// THE CARD A WINDOW IS DRAWN ON: its device, watched, and the toolkit's own renderer over it.
pub(crate) struct WindowCard {
    /// The device the toolkit opened, the one watch of the window on it.
    pub(crate) gpu: GpuDevice,
    toolkit: Arc<RwLock<egui_wgpu::Renderer>>,
}

impl WindowCard {
    /// The card of the window of `state`. Taken once a window: a device has one watch, and the last one put on it is
    /// the one that hears. The watch is on it whoever draws the 3D view: the window itself draws on the device, and an
    /// error nobody listens for is a panic.
    pub(crate) fn of(state: &RenderState) -> WindowCard {
        WindowCard {
            gpu: GpuDevice::adopt(state.device.clone(), state.queue.clone()),
            toolkit: Arc::clone(&state.renderer),
        }
    }
}

/// The variable of the environment naming a part of the name of the adapter to draw with, as wgpu reads it.
const ADAPTER_NAME: &str = "WGPU_ADAPTER_NAME";
/// The variable of the environment naming the backends to draw through, as wgpu reads it.
const BACKEND: &str = "WGPU_BACKEND";

/// THE GRAPHICS OF THE WINDOWS OF A RUN: how the toolkit makes the device of a window, and what the choice left.
pub(crate) struct Windowing {
    /// The choice of the adapter, shared with the selector of every window of the run.
    choice: Arc<WindowChoice>,
    /// The journal of the run, written by the selector the moment it chooses: a run that dies opening the window
    /// leaves the adapter and the backend it died on for the ladder of the next start.
    journal: JournalSink,
}

impl Windowing {
    /// THE GRAPHICS OF A RUN after the journal `previous` of the run before, as the settings and the machine's memory
    /// in `store` and the variables of the environment ask; what the environment asked is written to the journal of
    /// `lifecycle`.
    pub(crate) fn of(previous: &[JournalEvent], store: &SettingsStore, lifecycle: &Lifecycle) -> Windowing {
        let named = std::env::var(ADAPTER_NAME).ok().filter(|name| !name.trim().is_empty());
        let backends = std::env::var(BACKEND).ok().filter(|names| !names.trim().is_empty());
        if named.is_some() || backends.is_some() {
            lifecycle.note(&JournalEvent::GraphicsAsked { backends, adapter: named.clone() });
        }
        let choice = Arc::new(WindowChoice::new(choice_ask(previous, store).named_by(named)));
        Windowing { choice, journal: lifecycle.sink() }
    }

    /// The window did not open on the adapter planned, `reason` says how: the adapter is left out of the next window of
    /// the run. The event to journal; `None` when no adapter was planned, so nothing is left to try.
    pub(crate) fn refuse(&self, reason: &str) -> Option<JournalEvent> {
        self.choice.refuse(reason)
    }

    /// The window lost its device `lived` after it opened: where the next window of the run opens
    /// ([`WindowChoice::lost`]).
    pub(crate) fn lost(&self, lived: Duration) -> AfterLoss {
        self.choice.lost(lived)
    }

    /// HOW THE TOOLKIT MAKES THE DEVICE OF A WINDOW: the backends the environment names (all the toolkit draws through
    /// otherwise), the adapter chosen among those that draw into the window's surface, the adapters a window of this
    /// run did not open on left out, and the device asked as every device of the program is
    /// ([`GpuDevice::descriptor`]).
    pub(crate) fn setup(&self) -> WgpuSetup {
        let choice = Arc::clone(&self.choice);
        let journal = self.journal.clone();
        WgpuSetup::CreateNew(WgpuSetupCreateNew {
            native_adapter_selector: Some(Arc::new(move |adapters, surface| {
                let selected = choice.select(adapters, surface);
                for event in choice.choice().iter().flat_map(GraphicsChoice::journal) {
                    journal.note(&event);
                }
                selected
            })),
            device_descriptor: Arc::new(GpuDevice::descriptor),
            ..WgpuSetupCreateNew::without_display_handle()
        })
    }

    /// WHAT DRAWS THE 3D VIEW OF THE WINDOW OPENED on `card`: the renderer made on the
    /// window's device unless the person in `store` or the ladder asks for the processor. The choice was journaled when
    /// made.
    pub(crate) fn canvas(&self, card: Option<&WindowCard>, store: &SettingsStore) -> Chosen {
        let Some(choice) = self.choice.choice() else {
            return Chosen { canvas: Canvas::Processor, drawing: Drawing::processor() };
        };
        let refused = self.choice.refused();
        let plan = choice.plan().clone();
        let processor = |plan: GraphicsPlan| Chosen {
            canvas: Canvas::Processor,
            drawing: Drawing { plan: Some(plan), by: DrawnBy::Processor, refused: refused.clone() },
        };
        if store.settings().graphics.engine == Engine::Processor || plan.step == GraphicsStep::Processor {
            return processor(plan);
        }
        let Some(card) = card else { return processor(plan) };
        let way = Box::new(WindowTexture::new(card.gpu.clone(), Arc::clone(&card.toolkit)));
        match GpuRenderer::new(card.gpu.clone(), plan.clone()) {
            Ok(renderer) => {
                let drawing = Drawing { plan: Some(plan), by: DrawnBy::Card, refused };
                Chosen { canvas: Canvas::Card(Box::new(CardCanvas { renderer, way })), drawing }
            }
            Err(_) => processor(plan),
        }
    }
}

/// THE GRAPHICS CHOSEN for the window opened: what draws the 3D view, and what the program says.
pub(crate) struct Chosen {
    /// The renderer of the 3D view.
    pub(crate) canvas: Canvas,
    /// What draws, to say.
    pub(crate) drawing: Drawing,
}

/// What the choice of this run is asked, after the journal `previous` of the run before and the settings and the
/// machine's memory in `store`.
fn choice_ask(previous: &[JournalEvent], store: &SettingsStore) -> ChoiceAsk {
    ChoiceAsk::after(previous, store.machine(), store.settings().graphics.antialiasing)
}

/// The plan of `choice`, every probe and the plan written to the journal of `lifecycle` first.
fn noted(choice: &GraphicsChoice, lifecycle: &Lifecycle) -> GraphicsPlan {
    for event in choice.journal() {
        lifecycle.note(&event);
    }
    choice.plan().clone()
}

/// THE GRAPHICS OF A RUN WHOSE ADAPTERS WERE PROBED ALREADY, as `offers` (a machine a check describes): planned as the
/// window plans them, after the journal `previous`, and written to the journal of `lifecycle`; the processor draws the
/// pictures, since no device opens on an offer of no adapter.
pub(crate) fn among_offers(
    previous: &[JournalEvent],
    store: &SettingsStore,
    lifecycle: &Lifecycle,
    offers: Vec<AdapterOffer>,
) -> Drawing {
    let choice = GraphicsChoice::among(offers, &choice_ask(previous, store));
    Drawing { plan: Some(noted(&choice, lifecycle)), by: DrawnBy::Processor, refused: Vec::new() }
}
