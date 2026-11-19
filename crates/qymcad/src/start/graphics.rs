//! THE GRAPHICS OF THE RUN, chosen before the window opens: every adapter the system offers probed and drawn on by the
//! graphics crate ([`choose_graphics`]) at the step of the safe-graphics ladder the last run's journal asks for, the
//! device opened on the adapter planned with the features the picture needs, and that one device handed to the
//! toolkit ([`WgpuSetup::Existing`]) so the window and the 3D picture draw on one card. When no card draws - none
//! offered, the person chose the processor, the ladder stepped down to it, or the device would not open - the 3D view
//! is drawn by the processor's raster, and the toolkit opens its window by its own choice.

use eframe::egui_wgpu::{WgpuSetup, WgpuSetupExisting};
use qymcad_diag::{GraphicsPlan, JournalEvent, Lifecycle, OsLine, PlannedAdapter};
use qymcad_gpu::{ChoiceAsk, GpuRenderer, GraphicsChoice, choose_graphics};
use qymcad_notice::Notice;
use qymcad_settings::{Engine, GraphicsStep, SettingsStore};

use crate::said::AppSaid;

/// WHAT DRAWS THE 3D VIEW THIS RUN, as the program keeps it to say.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Drawing {
    /// The plan of the run, when the adapters were asked.
    pub(crate) plan: Option<GraphicsPlan>,
    /// Who draws.
    pub(crate) by: DrawnBy,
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

    /// The processor draws, and no adapter was asked: a check, or a run without a window.
    pub(crate) fn processor() -> Drawing {
        Drawing { plan: None, by: DrawnBy::Processor }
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
        said
    }
}

/// THE RENDERER the 3D view draws with.
pub(crate) enum Canvas {
    /// The graphics card, on the device the window shares.
    Card(Box<GpuRenderer>),
    /// The processor's raster.
    Processor,
}

/// THE GRAPHICS CHOSEN: what the toolkit opens its window with, what draws the 3D view, and what the program says.
pub(crate) struct Chosen {
    /// The device the toolkit is given, or its own choice.
    pub(crate) setup: Option<WgpuSetup>,
    /// The renderer of the 3D view.
    pub(crate) canvas: Canvas,
    /// What draws, to say.
    pub(crate) drawing: Drawing,
}

/// CHOOSE THE GRAPHICS of this run after the journal `previous` of the run before, as the settings and the machine's
/// memory in `store` ask; every probe and the plan are written to the journal of `lifecycle`.
pub(crate) fn choose(previous: &[JournalEvent], store: &SettingsStore, lifecycle: &Lifecycle) -> Chosen {
    let settings = store.settings();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
    let choice = choose_graphics(&adapters, None, &choice_ask(previous, store));
    let plan = noted(&choice, lifecycle);
    let processor = |plan: GraphicsPlan| Chosen {
        setup: None,
        canvas: Canvas::Processor,
        drawing: Drawing { plan: Some(plan), by: DrawnBy::Processor },
    };
    if settings.graphics.engine == Engine::Processor || plan.step == GraphicsStep::Processor {
        return processor(plan);
    }
    let Some(adapter) = choice.adapter() else { return processor(plan) };
    // An OpenGL adapter of an instance made before the window has no display to draw into: handed to the window it
    // answered "no valid format for the surface" and the program did not start (measured on an RX 580 that ranked its
    // GL adapter first). The window then makes its own device as the released program let it, and the 3D view is
    // drawn by the processor.
    if adapter.get_info().backend == wgpu::Backend::Gl {
        return processor(plan);
    }
    let Ok(device) = choice.open() else { return processor(plan) };
    let setup = WgpuSetup::Existing(WgpuSetupExisting {
        instance,
        adapter: adapter.clone(),
        device: device.device().clone(),
        queue: device.queue().clone(),
    });
    match GpuRenderer::new(device, plan.clone()) {
        Ok(renderer) => Chosen {
            setup: Some(setup),
            canvas: Canvas::Card(Box::new(renderer)),
            drawing: Drawing { plan: Some(plan), by: DrawnBy::Card },
        },
        Err(_) => Chosen { setup: Some(setup), ..processor(plan) },
    }
}

/// What the choice of this run is asked, after the journal `previous` of the run before and the settings and the
/// machine's memory in `store`.
fn choice_ask(previous: &[JournalEvent], store: &SettingsStore) -> ChoiceAsk {
    ChoiceAsk::after(previous, store.machine().adapter.clone(), store.settings().graphics.antialiasing)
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
    offers: Vec<qymcad_diag::AdapterOffer>,
) -> Drawing {
    let choice = GraphicsChoice::among(offers, &choice_ask(previous, store));
    Drawing { plan: Some(noted(&choice, lifecycle)), by: DrawnBy::Processor }
}
