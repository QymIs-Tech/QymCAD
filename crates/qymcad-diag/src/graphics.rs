//! The graphics decision of a start: which adapter, which backend, how many samples a pixel, and how safely to draw
//! after a run that died drawing.
//!
//! Reported behaviour: on some cards the program dies in the graphics driver, at the start or in the first seconds of
//! drawing, and every start after it dies the same way, with nothing a person can change from inside a window that
//! never opens. The journal of the run before tells how it ended, and [`GraphicsLadder::after`] takes one step down:
//!
//! 1. as chosen - the best card, the antialiasing of the settings;
//! 2. no antialiasing - the multisample pass is where several drivers failed (an RX 580 under DX12 drew nothing);
//! 3. another backend of the same card - the one the run that died drew with is avoided;
//! 4. the processor - slow, and it draws.
//!
//! [`plan_graphics`] is pure: the GPU crate probes the adapters (sample counts each supports, a self-test draw) and
//! hands the offers in; the plan comes back as one value instead of three process flags.

use std::collections::BTreeSet;

use qymcad_home::Platform;
use qymcad_phrase::{Key, key};
use qymcad_settings::{AdapterChoice, AdapterPick, Backend, GraphicsStep, Samples};
use serde::{Deserialize, Serialize};

use crate::journal::{EndedBy, JournalEvent};

/// What kind of device an adapter is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceKind {
    /// A graphics card of its own.
    Discrete,
    /// Graphics inside the processor.
    Integrated,
    /// A virtual machine's device.
    Virtual,
    /// Drawing on the processor in software.
    Cpu,
    /// Anything else.
    Other,
}

impl DeviceKind {
    /// How good a device kind is for drawing on `platform`, highest first. On Linux a card of its own and the graphics
    /// of the processor rank alike, so the order the driver lists them in stands: the driver lists first the card the
    /// session draws on (Mesa's device-select layer, `DRI_PRIME`, `prime-run`), and a card of its own put first on a
    /// hybrid laptop is the one that does not show in the window under Wayland (gfx-rs/wgpu#2290, zed#21245).
    const fn rank(self, platform: Platform) -> u16 {
        match (self, platform) {
            (DeviceKind::Discrete, Platform::Windows | Platform::Mac) => 5,
            (DeviceKind::Discrete | DeviceKind::Integrated, _) => 4,
            (DeviceKind::Virtual, _) => 3,
            (DeviceKind::Other, _) => 2,
            (DeviceKind::Cpu, _) => 1,
        }
    }
}

/// What a self-test draw found an adapter able to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Draws {
    /// It drew with [`Samples::Four`].
    Yes,
    /// It drew nothing with several samples and something with one (the RX 580 of wgpu issue 3838).
    NoAntialiasing,
    /// It drew nothing.
    No,
    /// Not tested: taken as drawing, in rank order.
    Untested,
}

/// One adapter the system offered, as the GPU crate probed it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterOffer {
    /// The adapter's name as the driver gives it.
    pub name: String,
    /// The kind of device.
    pub kind: DeviceKind,
    /// The backend it is offered through.
    pub backend: Backend,
    /// What the self-test found.
    pub draws: Draws,
    /// The sample counts the window's formats support on it, probed on the device. The plan clamps the setting
    /// against these and nothing else: clamping against a fixed list before probing made 8 become 4 on hardware that
    /// does 8.
    pub samples: BTreeSet<Samples>,
}

impl AdapterOffer {
    /// The adapter as a person or the machine state names it: its name and its backend.
    #[must_use]
    pub fn pick(&self) -> AdapterPick {
        AdapterPick { name: self.name.clone(), backend: self.backend }
    }

    /// Whether `pick` names this adapter.
    #[must_use]
    pub fn is(&self, pick: &AdapterPick) -> bool {
        pick.name == self.name && pick.backend == self.backend
    }
}

/// Why a run took its step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepWhy {
    /// No run before.
    FirstStart,
    /// The run before ended well, died after drawing a while, or died before it drew anything: the step it had holds.
    Kept,
    /// The run before died opening the window or in its first seconds of drawing.
    DiedDrawing,
    /// The run before lost its graphics device: the window cannot make another, so drawing was over for it.
    DeviceLost,
    /// The person asked to draw as usual from the next start.
    BackToNormal,
}

/// The step of a start, from the journal of the run before.
#[derive(Clone, Copy, Debug)]
pub struct GraphicsLadder;

/// What the ladder found in a journal.
struct Verdict {
    step: GraphicsStep,
    why: StepWhy,
}

impl GraphicsLadder {
    /// The step this start draws at.
    ///
    /// The step the run before had is kept when it ended (closed, stopped by a signal, or its panic was a fault of the
    /// program and not of the driver), when it drew ten seconds of frames (a fault then is more likely the kernel's),
    /// or when it died before its graphics started (a fault in loading a document is no reason to draw worse). It
    /// goes one step down when it died opening the window or in the first seconds of drawing, and whenever it lost its
    /// device.
    #[must_use]
    pub fn after(previous: &[JournalEvent]) -> GraphicsStep {
        GraphicsLadder::verdict(previous).step
    }

    /// Why [`GraphicsLadder::after`] answered what it did, for the journal.
    #[must_use]
    pub fn why(previous: &[JournalEvent]) -> StepWhy {
        GraphicsLadder::verdict(previous).why
    }

    /// The backend to keep away from at the step [`GraphicsLadder::after`] gives: from the third step down, the one
    /// the journal already avoids, else the one the run before drew with when it died.
    #[must_use]
    pub fn avoided(previous: &[JournalEvent]) -> Option<Backend> {
        if GraphicsLadder::after(previous) < GraphicsStep::OtherBackend {
            return None;
        }
        let avoided = previous
            .iter()
            .rev()
            .find_map(|event| if let JournalEvent::StepTaken { avoid, .. } = event { Some(*avoid) } else { None });
        avoided.flatten().or_else(|| previous.iter().rev().find_map(JournalEvent::drew_with))
    }

    /// The step and its reason.
    fn verdict(previous: &[JournalEvent]) -> Verdict {
        if previous.is_empty() {
            return Verdict { step: GraphicsStep::AsChosen, why: StepWhy::FirstStart };
        }
        let had = previous.iter().rev().find_map(JournalEvent::step).unwrap_or_default();
        if previous.iter().any(|event| matches!(event, JournalEvent::DeviceLost { .. })) {
            return Verdict { step: had.down(), why: StepWhy::DeviceLost };
        }
        let ended = previous.iter().rev().find_map(JournalEvent::ending);
        let started_graphics = previous.iter().any(|event| matches!(event, JournalEvent::Graphics { .. }));
        let drew_a_while = previous.iter().any(|event| matches!(event, JournalEvent::DrewAWhile { .. }));
        let panicked = previous.iter().any(|event| matches!(event, JournalEvent::Panicked { .. }));
        let kept = match ended {
            Some(EndedBy::Closed | EndedBy::Signal | EndedBy::Panic) => true,
            Some(EndedBy::FailedStart) | None => !started_graphics || drew_a_while || panicked,
        };
        if kept {
            Verdict { step: had, why: StepWhy::Kept }
        } else {
            Verdict { step: had.down(), why: StepWhy::DiedDrawing }
        }
    }
}

/// What the plan is made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicsAsk {
    /// Every adapter the system offered, probed.
    pub offers: Vec<AdapterOffer>,
    /// The adapter the person wants.
    pub wanted: AdapterChoice,
    /// The step of this run.
    pub step: GraphicsStep,
    /// The backend to keep away from.
    pub avoid: Option<Backend>,
    /// The samples of the settings.
    pub asked: Samples,
    /// The adapter that drew the last run that opened its window: taken first while the person leaves the choice to
    /// the program, so a start does not try again every card before the one that works.
    pub drew: Option<AdapterPick>,
    /// The system the program runs on: the order of the backends and of the kinds of device is its own.
    pub platform: Platform,
    /// A part of the name of the adapter the environment asks for (`WGPU_ADAPTER_NAME`, matched as wgpu matches it:
    /// any case, anywhere in the name): an adapter it names comes first of all; none named, nothing changes.
    pub named: Option<String>,
}

/// The adapter a plan draws with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannedAdapter {
    /// One of the offers.
    Offer(AdapterOffer),
    /// The system offered none: almost always a missing graphics driver.
    NoneOffered,
}

/// How this run draws: decided once at start and passed to the renderer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphicsPlan {
    /// The adapter.
    pub adapter: PlannedAdapter,
    /// The samples a pixel.
    pub samples: Samples,
    /// The step.
    pub step: GraphicsStep,
}

impl GraphicsPlan {
    /// The catalogue keys of what the person is told about this plan, all of them: the step and, apart from it,
    /// drawing on the processor. Reported behaviour: the processor warning was written and then overwritten by the
    /// step warning in the same frame.
    #[must_use]
    pub fn told(&self) -> Vec<Key> {
        let mut keys: Vec<Key> = self.step.key().into_iter().collect();
        if let PlannedAdapter::Offer(offer) = &self.adapter
            && offer.kind == DeviceKind::Cpu
        {
            keys.push(key!("gpu-on-the-processor"));
        }
        keys
    }
}

/// How much a backend is trusted, highest first: Vulkan (Metal on a Mac, its only one), then DX12, then GL - the order
/// of wgpu itself and of the programs that start on every card (rerun, Zed). Reported behaviour: with DX12 first, cards
/// with a broken DX12 driver drew no picture, and people set `WGPU_BACKEND=vulkan` by hand to start at all.
const fn trust(backend: Backend) -> u16 {
    match backend {
        Backend::Vulkan | Backend::Metal => 4,
        Backend::Dx12 => 3,
        Backend::Gl => 2,
        Backend::Other => 1,
    }
}

/// How good an adapter is at a step, highest first: its tier ([`tier`]), then the backend; from the third step the
/// avoided backend falls below every other backend of the same card.
fn rank(ask: &GraphicsAsk, offer: &AdapterOffer) -> u16 {
    let avoided = ask.step >= GraphicsStep::OtherBackend && ask.avoid == Some(offer.backend);
    tier(ask, offer) * 10 + if avoided { 0 } else { trust(offer.backend) }
}

/// THE TIER OF AN ADAPTER AT A STEP, highest first: the adapter the environment names, then the person's pick, then the
/// adapter that drew the last run (the three yield from the third step: they may be what died), then the kind of
/// device; at the fourth step the processor comes first of all.
fn tier(ask: &GraphicsAsk, offer: &AdapterOffer) -> u16 {
    let fresh = ask.step < GraphicsStep::OtherBackend;
    let wanted = match &ask.wanted {
        AdapterChoice::Named(pick) => offer.is(pick),
        AdapterChoice::Automatic => false,
    };
    let drew = ask.drew.as_ref().is_some_and(|pick| offer.is(pick));
    let by_name = ask.named.as_ref().is_some_and(|part| offer.name.to_lowercase().contains(&part.to_lowercase()));
    if ask.step == GraphicsStep::Processor && offer.kind == DeviceKind::Cpu {
        100
    } else if by_name && fresh {
        250
    } else if wanted && fresh {
        200
    } else if drew && fresh {
        150
    } else {
        offer.kind.rank(ask.platform)
    }
}

/// The offers best first, as the plan ranks them; the GPU crate self-tests them in this order and may stop at the
/// first that draws.
#[must_use]
pub fn ranked(ask: &GraphicsAsk) -> Vec<AdapterOffer> {
    let mut offers = ask.offers.clone();
    offers.sort_by_key(|offer| std::cmp::Reverse(rank(ask, offer)));
    offers
}

/// The plan of this run.
///
/// The adapter is the best ranked one that draws; when none drew, the best is taken all the same, as before the
/// self-test existed: a picture read back blank may still be a card that draws on screen, and a program that does not
/// start helps no one. The samples are the setting clamped to the nearest count the chosen device supports, after its
/// probe; one from the second step down or when the device drew only without antialiasing.
#[must_use]
pub fn plan_graphics(ask: &GraphicsAsk) -> GraphicsPlan {
    let order = ranked(ask);
    let drawing =
        order.iter().find(|offer| matches!(offer.draws, Draws::Yes | Draws::NoAntialiasing | Draws::Untested));
    let Some(chosen) = drawing.or_else(|| order.first()).cloned() else {
        return GraphicsPlan { adapter: PlannedAdapter::NoneOffered, samples: Samples::Off, step: ask.step };
    };
    let samples = if ask.step >= GraphicsStep::NoAntialiasing || chosen.draws == Draws::NoAntialiasing {
        Samples::Off
    } else {
        chosen.samples.iter().copied().filter(|samples| *samples <= ask.asked).max().unwrap_or(Samples::Off)
    };
    GraphicsPlan { adapter: PlannedAdapter::Offer(chosen), samples, step: ask.step }
}
