//! The graphics ladder over journals of the run before, and the plan over adapter offers: one table each.

use std::collections::BTreeSet;

use qymcad_diag::{
    AdapterOffer, BuildStamp, DeviceKind, Draws, EndedBy, GraphicsAsk, GraphicsLadder, GraphicsPlan, JournalEvent,
    OperationName, PlannedAdapter, ProcessMark, StepWhy, plan_graphics,
};
use qymcad_home::{Platform, UnixSecs};
use qymcad_settings::{AdapterChoice, AdapterPick, Backend, Choice, GraphicsStep, Samples};

#[path = "graphics/graphics_more.rs"]
mod graphics_more;

fn offer(kind: DeviceKind, backend: Backend) -> AdapterOffer {
    AdapterOffer {
        name: format!("{kind:?} card"),
        kind,
        backend,
        draws: Draws::Untested,
        samples: <Samples as Choice>::ALL.iter().copied().collect(),
    }
}

fn started() -> JournalEvent {
    JournalEvent::Started {
        at: UnixSecs(1_800_000_000),
        build: BuildStamp::of_this_build(),
        process: ProcessMark { pid: 1 },
    }
}

fn step(step: GraphicsStep) -> JournalEvent {
    JournalEvent::StepTaken { step, why: StepWhy::Kept, avoid: None }
}

fn graphics(backend: Backend) -> JournalEvent {
    JournalEvent::Graphics {
        plan: GraphicsPlan {
            adapter: PlannedAdapter::Offer(offer(DeviceKind::Discrete, backend)),
            samples: Samples::Four,
            step: GraphicsStep::AsChosen,
        },
    }
}

fn drew() -> JournalEvent {
    JournalEvent::DrewAWhile { frames: 600 }
}

fn ended(how: EndedBy) -> JournalEvent {
    JournalEvent::Ended { how }
}

/// A journal of the run before and the step the next start takes.
struct Climb {
    why: &'static str,
    journal: Vec<JournalEvent>,
    step: GraphicsStep,
}

#[test]
fn the_ladder_steps_down_only_after_a_death_while_drawing() {
    let rows = [
        Climb { why: "a first start", journal: vec![], step: GraphicsStep::AsChosen },
        Climb {
            why: "died in the first seconds of drawing",
            journal: vec![started(), step(GraphicsStep::AsChosen), graphics(Backend::Dx12), JournalEvent::FirstFrame],
            step: GraphicsStep::NoAntialiasing,
        },
        Climb {
            why: "died opening the window",
            journal: vec![started(), step(GraphicsStep::NoAntialiasing), graphics(Backend::Dx12)],
            step: GraphicsStep::OtherBackend,
        },
        Climb {
            why: "below the processor there is nothing",
            journal: vec![started(), step(GraphicsStep::Processor), graphics(Backend::Vulkan)],
            step: GraphicsStep::Processor,
        },
        Climb {
            why: "a run that closed keeps its step",
            journal: vec![
                started(),
                step(GraphicsStep::NoAntialiasing),
                graphics(Backend::Dx12),
                ended(EndedBy::Closed),
            ],
            step: GraphicsStep::NoAntialiasing,
        },
        Climb {
            why: "a run that drew ten seconds keeps its step",
            journal: vec![started(), step(GraphicsStep::OtherBackend), graphics(Backend::Gl), drew()],
            step: GraphicsStep::OtherBackend,
        },
        Climb {
            why: "#298: a shutdown is a clean end",
            journal: vec![started(), step(GraphicsStep::AsChosen), graphics(Backend::Vulkan), ended(EndedBy::Signal)],
            step: GraphicsStep::AsChosen,
        },
        Climb {
            why: "a panic in loading a document is not the driver's",
            journal: vec![
                started(),
                step(GraphicsStep::AsChosen),
                graphics(Backend::Vulkan),
                JournalEvent::Operation { name: OperationName("op-open".to_owned()) },
                JournalEvent::Panicked { report: None },
            ],
            step: GraphicsStep::AsChosen,
        },
        Climb {
            why: "died before its graphics started",
            journal: vec![started(), step(GraphicsStep::AsChosen)],
            step: GraphicsStep::AsChosen,
        },
        Climb {
            why: "a lost device steps down however long it drew",
            journal: vec![
                started(),
                step(GraphicsStep::AsChosen),
                graphics(Backend::Dx12),
                drew(),
                JournalEvent::DeviceLost { reason: "removed".to_owned() },
                ended(EndedBy::Closed),
            ],
            step: GraphicsStep::NoAntialiasing,
        },
        Climb {
            why: "back to normal asked by the person",
            journal: vec![
                started(),
                step(GraphicsStep::Processor),
                graphics(Backend::Dx12),
                JournalEvent::StepTaken { step: GraphicsStep::AsChosen, why: StepWhy::BackToNormal, avoid: None },
                ended(EndedBy::Closed),
            ],
            step: GraphicsStep::AsChosen,
        },
    ];
    for row in rows {
        assert_eq!(GraphicsLadder::after(&row.journal), row.step, "{}", row.why);
    }
}

#[test]
fn the_backend_that_died_stays_avoided_from_the_third_step() {
    let died_on_dx12 = vec![started(), step(GraphicsStep::NoAntialiasing), graphics(Backend::Dx12)];
    assert_eq!(GraphicsLadder::avoided(&died_on_dx12), Some(Backend::Dx12));
    let closed_on_vulkan = vec![
        started(),
        JournalEvent::StepTaken {
            step: GraphicsStep::OtherBackend,
            why: StepWhy::DiedDrawing,
            avoid: Some(Backend::Dx12),
        },
        graphics(Backend::Vulkan),
        drew(),
        ended(EndedBy::Closed),
    ];
    assert_eq!(
        GraphicsLadder::avoided(&closed_on_vulkan),
        Some(Backend::Dx12),
        "the step held and the avoided changed"
    );
    let second_step = vec![started(), step(GraphicsStep::AsChosen), graphics(Backend::Dx12)];
    assert_eq!(GraphicsLadder::avoided(&second_step), None, "the second step keeps the backend");
}

/// An ask and the adapter and samples the plan must take.
struct Pick {
    why: &'static str,
    ask: GraphicsAsk,
    adapter: Option<AdapterOffer>,
    samples: Samples,
}

fn ask(offers: Vec<AdapterOffer>, step: GraphicsStep, avoid: Option<Backend>) -> GraphicsAsk {
    GraphicsAsk {
        offers,
        wanted: AdapterChoice::Automatic,
        step,
        avoid,
        asked: Samples::Eight,
        drew: None,
        platform: Platform::Windows,
        named: None,
    }
}

#[test]
fn the_plan_takes_the_adapter_the_step_allows_and_clamps_samples_after_probing() {
    let rx480 = vec![
        offer(DeviceKind::Discrete, Backend::Vulkan),
        offer(DeviceKind::Discrete, Backend::Dx12),
        offer(DeviceKind::Cpu, Backend::Dx12),
        offer(DeviceKind::Other, Backend::Gl),
    ];
    let four_only = AdapterOffer {
        samples: [Samples::Off, Samples::Four].into_iter().collect(),
        ..offer(DeviceKind::Integrated, Backend::Vulkan)
    };
    let blank_with_samples =
        AdapterOffer { draws: Draws::NoAntialiasing, ..offer(DeviceKind::Discrete, Backend::Dx12) };
    let dead = AdapterOffer { draws: Draws::No, ..offer(DeviceKind::Discrete, Backend::Dx12) };
    let picked = AdapterChoice::Named(AdapterPick { name: "Discrete card".to_owned(), backend: Backend::Vulkan });
    let rows = [
        Pick {
            why: "the card before the processor, Vulkan before DX12",
            ask: ask(rx480.clone(), GraphicsStep::AsChosen, None),
            adapter: Some(offer(DeviceKind::Discrete, Backend::Vulkan)),
            samples: Samples::Eight,
        },
        Pick {
            why: "the backend changes from the third step only",
            ask: ask(rx480.clone(), GraphicsStep::NoAntialiasing, Some(Backend::Vulkan)),
            adapter: Some(offer(DeviceKind::Discrete, Backend::Vulkan)),
            samples: Samples::Off,
        },
        Pick {
            why: "Vulkan died: DX12 of the same card",
            ask: ask(rx480.clone(), GraphicsStep::OtherBackend, Some(Backend::Vulkan)),
            adapter: Some(offer(DeviceKind::Discrete, Backend::Dx12)),
            samples: Samples::Off,
        },
        Pick {
            why: "DX12 died: Vulkan of the same card",
            ask: ask(rx480.clone(), GraphicsStep::OtherBackend, Some(Backend::Dx12)),
            adapter: Some(offer(DeviceKind::Discrete, Backend::Vulkan)),
            samples: Samples::Off,
        },
        Pick {
            why: "the fourth step draws on the processor",
            ask: ask(rx480.clone(), GraphicsStep::Processor, Some(Backend::Dx12)),
            adapter: Some(offer(DeviceKind::Cpu, Backend::Dx12)),
            samples: Samples::Off,
        },
        Pick {
            why: "eight asked, four probed: four, not a fixed list's guess",
            ask: ask(vec![four_only.clone()], GraphicsStep::AsChosen, None),
            adapter: Some(four_only),
            samples: Samples::Four,
        },
        Pick {
            why: "a card that drew only without antialiasing draws with one sample",
            ask: ask(vec![blank_with_samples.clone()], GraphicsStep::AsChosen, None),
            adapter: Some(blank_with_samples),
            samples: Samples::Off,
        },
        Pick {
            why: "a card that drew nothing yields to one that draws",
            ask: ask(vec![dead.clone(), offer(DeviceKind::Integrated, Backend::Vulkan)], GraphicsStep::AsChosen, None),
            adapter: Some(offer(DeviceKind::Integrated, Backend::Vulkan)),
            samples: Samples::Eight,
        },
        Pick {
            why: "none drew: the best is taken all the same",
            ask: ask(vec![dead.clone()], GraphicsStep::AsChosen, None),
            adapter: Some(dead),
            samples: Samples::Eight,
        },
        Pick {
            why: "the pick of the settings comes first while it holds",
            ask: GraphicsAsk { wanted: picked.clone(), ..ask(rx480.clone(), GraphicsStep::NoAntialiasing, None) },
            adapter: Some(offer(DeviceKind::Discrete, Backend::Vulkan)),
            samples: Samples::Off,
        },
        Pick {
            why: "the pick yields from the third step: it may be what died",
            ask: GraphicsAsk { wanted: picked, ..ask(rx480, GraphicsStep::OtherBackend, Some(Backend::Vulkan)) },
            adapter: Some(offer(DeviceKind::Discrete, Backend::Dx12)),
            samples: Samples::Off,
        },
        Pick {
            why: "nothing offered",
            ask: ask(vec![], GraphicsStep::AsChosen, None),
            adapter: None,
            samples: Samples::Off,
        },
    ];
    for row in rows {
        let plan = plan_graphics(&row.ask);
        let adapter = match plan.adapter {
            PlannedAdapter::Offer(chosen) => Some(chosen),
            PlannedAdapter::NoneOffered => None,
        };
        assert_eq!(adapter, row.adapter, "{}", row.why);
        assert_eq!(plan.samples, row.samples, "{}", row.why);
    }
}

#[test]
fn the_person_is_told_every_step_and_the_processor_apart() {
    let on_cpu = GraphicsPlan {
        adapter: PlannedAdapter::Offer(offer(DeviceKind::Cpu, Backend::Vulkan)),
        samples: Samples::Off,
        step: GraphicsStep::Processor,
    };
    let told: BTreeSet<&str> = on_cpu.told().iter().map(|key| key.as_str()).collect();
    assert_eq!(told, ["gpu-on-the-processor", "gpu-safe-processor"].into_iter().collect(), "one warning ate the other");
    for step in [GraphicsStep::NoAntialiasing, GraphicsStep::OtherBackend, GraphicsStep::Processor] {
        assert!(step.key().is_some(), "{step:?} says nothing");
    }
    assert_eq!(GraphicsStep::AsChosen.key(), None);
}

/// How far a run before got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Its graphics never started.
    BeforeGraphics,
    /// The plan was taken; the window and its device were being made.
    Opening,
    /// The first frame was drawn.
    FirstSeconds,
    /// Ten seconds of frames were drawn.
    AWhile,
}

/// How a run before ended.
#[derive(Clone, Debug)]
enum Death {
    /// No word at all.
    Silent,
    /// The window or its device did not open, for this reason.
    FailedStart(&'static str),
    /// The driver took the device away, for this reason.
    DeviceLost(&'static str),
    /// A panic with an operation open.
    PanicInOperation,
    /// Closed by the person.
    Closed,
    /// Ended by a signal of the system.
    Signal,
}

/// The reasons a device fails to open or is lost: out of video memory among them, in the words drivers give it.
const REASONS: [&str; 4] = ["Out of Memory", "not enough memory left on the device", "no adapter", "device removed"];

/// The journal of a run at `had` that got to `phase` and ended by `death`.
fn run_before(had: GraphicsStep, phase: Phase, death: &Death) -> Vec<JournalEvent> {
    let mut journal = vec![started(), step(had)];
    if phase != Phase::BeforeGraphics {
        journal.push(graphics(Backend::Dx12));
    }
    if matches!(phase, Phase::FirstSeconds | Phase::AWhile) {
        journal.push(JournalEvent::FirstFrame);
    }
    if phase == Phase::AWhile {
        journal.push(drew());
    }
    match death {
        Death::Silent => {}
        Death::FailedStart(reason) => {
            journal.push(JournalEvent::FailedStart { reason: (*reason).to_owned() });
            journal.push(ended(EndedBy::FailedStart));
        }
        Death::DeviceLost(reason) => journal.push(JournalEvent::DeviceLost { reason: (*reason).to_owned() }),
        Death::PanicInOperation => {
            journal.push(JournalEvent::Operation { name: OperationName("op-extrude".to_owned()) });
            journal.push(JournalEvent::Panicked { report: None });
            journal.push(ended(EndedBy::Panic));
        }
        Death::Closed => journal.push(ended(EndedBy::Closed)),
        Death::Signal => journal.push(ended(EndedBy::Signal)),
    }
    journal
}

#[test]
fn every_way_a_start_dies_at_every_step_and_phase_takes_the_step_its_rule_gives_out_of_video_memory_included() {
    let steps =
        [GraphicsStep::AsChosen, GraphicsStep::NoAntialiasing, GraphicsStep::OtherBackend, GraphicsStep::Processor];
    let phases = [Phase::BeforeGraphics, Phase::Opening, Phase::FirstSeconds, Phase::AWhile];
    let mut deaths = vec![Death::Silent, Death::PanicInOperation, Death::Closed, Death::Signal];
    deaths.extend(REASONS.iter().map(|reason| Death::FailedStart(reason)));
    deaths.extend(REASONS.iter().map(|reason| Death::DeviceLost(reason)));
    let mut failures = Vec::new();
    for had in steps {
        for phase in phases {
            for death in &deaths {
                if matches!(death, Death::DeviceLost(_)) && phase == Phase::BeforeGraphics {
                    continue;
                }
                let journal = run_before(had, phase, death);
                let died_drawing = matches!(death, Death::Silent | Death::FailedStart(_))
                    && matches!(phase, Phase::Opening | Phase::FirstSeconds);
                let (want, why) = if matches!(death, Death::DeviceLost(_)) {
                    (had.down(), StepWhy::DeviceLost)
                } else if died_drawing {
                    (had.down(), StepWhy::DiedDrawing)
                } else {
                    (had, StepWhy::Kept)
                };
                let got = GraphicsLadder::after(&journal);
                let told = GraphicsLadder::why(&journal);
                if got != want || told != why {
                    failures
                        .push(format!("{had:?} x {phase:?} x {death:?}: {got:?} ({told:?}), want {want:?} ({why:?})"));
                }
                if want >= GraphicsStep::OtherBackend
                    && want != had
                    && GraphicsLadder::avoided(&journal) != Some(Backend::Dx12)
                {
                    failures.push(format!("{had:?} x {phase:?} x {death:?}: the backend that died is not avoided"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A hybrid machine's offers in the order its driver lists them, the system, what the plan is asked beside, and the
/// adapter it must take.
struct Hybrid {
    why: &'static str,
    platform: Platform,
    drew: Option<AdapterPick>,
    named: Option<&'static str>,
    step: GraphicsStep,
    takes: AdapterOffer,
}

/// A HYBRID MACHINE TAKES THE ADAPTER THE ENVIRONMENT NAMES, THEN WHAT DREW LAST, THEN ITS SYSTEM'S ORDER: a table over
/// the systems and the steps, on a laptop whose driver lists the graphics of the processor first and the card of its
/// own second, each through Vulkan and its other backend. On Linux the driver's order stands (the card the session
/// draws on comes first); elsewhere the card of its own; the adapter that drew last comes before the kind while the
/// steps keep it; the adapter the environment names comes first of all; both yield from the third step.
#[test]
fn a_hybrid_machine_takes_the_adapter_the_environment_names_then_what_drew_last_then_its_systems_order() {
    let integrated = offer(DeviceKind::Integrated, Backend::Vulkan);
    let discrete = offer(DeviceKind::Discrete, Backend::Vulkan);
    let offers = vec![
        integrated.clone(),
        offer(DeviceKind::Integrated, Backend::Gl),
        discrete.clone(),
        offer(DeviceKind::Discrete, Backend::Dx12),
    ];
    let drew_integrated = Some(AdapterPick { name: integrated.name.clone(), backend: Backend::Vulkan });
    let rows = [
        Hybrid {
            why: "Linux keeps the driver's order",
            platform: Platform::Linux,
            drew: None,
            named: None,
            step: GraphicsStep::AsChosen,
            takes: integrated.clone(),
        },
        Hybrid {
            why: "Windows takes the card of its own",
            platform: Platform::Windows,
            drew: None,
            named: None,
            step: GraphicsStep::AsChosen,
            takes: discrete.clone(),
        },
        Hybrid {
            why: "what drew last comes before the kind",
            platform: Platform::Windows,
            drew: drew_integrated.clone(),
            named: None,
            step: GraphicsStep::NoAntialiasing,
            takes: integrated.clone(),
        },
        Hybrid {
            why: "what drew last yields from the third step",
            platform: Platform::Windows,
            drew: drew_integrated,
            named: None,
            step: GraphicsStep::OtherBackend,
            takes: discrete.clone(),
        },
        Hybrid {
            why: "the environment names the card of its own on Linux",
            platform: Platform::Linux,
            drew: None,
            named: Some("DISCRETE"),
            step: GraphicsStep::AsChosen,
            takes: discrete.clone(),
        },
        Hybrid {
            why: "a name that matches nothing changes nothing",
            platform: Platform::Linux,
            drew: None,
            named: Some("no such card"),
            step: GraphicsStep::AsChosen,
            takes: integrated,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let ask = GraphicsAsk {
            platform: row.platform,
            drew: row.drew.clone(),
            named: row.named.map(str::to_owned),
            ..ask(offers.clone(), row.step, None)
        };
        let took = match plan_graphics(&ask).adapter {
            PlannedAdapter::Offer(offer) => Some(offer),
            PlannedAdapter::NoneOffered => None,
        };
        if took.as_ref() != Some(&row.takes) {
            faults.push(format!("{}: took {took:?}", row.why));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
