//! The graphics ladder and plan, the cases `tests/graphics.rs` does not hold: whichever backend of a card died, the
//! third step takes another backend of the same card (Vulkan dead -> GL, as on NVK); of two adapters that both draw
//! the first is taken with its samples; the processor ranks below every other kind of device and is still taken, and
//! said, when it is all there is; and a lost device steps down even when the run closed cleanly after it.
//!
//! A module of `tests/graphics.rs` (`#[path = "graphics/graphics_more.rs"] mod graphics_more;`): it calls that file's
//! `offer`, `ask`, `started`, `step`, `graphics`, `drew`, `ended` and its rows `Pick`, not copies of them.

use qymcad_diag::{
    AdapterOffer, DeviceKind, Draws, EndedBy, GraphicsLadder, JournalEvent, PlannedAdapter, plan_graphics, ranked,
};
use qymcad_settings::{Backend, GraphicsStep, Samples};

use super::{Pick, ask, drew, ended, graphics, offer, started, step};

/// The four steps, top first.
const STEPS: [GraphicsStep; 4] =
    [GraphicsStep::AsChosen, GraphicsStep::NoAntialiasing, GraphicsStep::OtherBackend, GraphicsStep::Processor];

/// An offer of `kind` on `backend` that the self-test found drawing with its samples, under its own `name`.
fn drawing(name: &str, kind: DeviceKind, backend: Backend) -> AdapterOffer {
    AdapterOffer { name: name.to_owned(), draws: Draws::Yes, ..offer(kind, backend) }
}

#[test]
fn the_third_step_takes_another_backend_of_the_same_card_whichever_died() {
    let rx480 = vec![
        offer(DeviceKind::Discrete, Backend::Vulkan),
        offer(DeviceKind::Discrete, Backend::Dx12),
        offer(DeviceKind::Cpu, Backend::Dx12),
        offer(DeviceKind::Other, Backend::Gl),
    ];
    let nvk = vec![
        offer(DeviceKind::Discrete, Backend::Vulkan),
        offer(DeviceKind::Discrete, Backend::Gl),
        offer(DeviceKind::Cpu, Backend::Vulkan),
    ];
    let first = drawing("first", DeviceKind::Discrete, Backend::Dx12);
    let second = drawing("second", DeviceKind::Discrete, Backend::Dx12);
    let rows = [
        Pick {
            why: "Vulkan died on the RX 480: its DX12",
            ask: ask(rx480, GraphicsStep::OtherBackend, Some(Backend::Vulkan)),
            adapter: Some(offer(DeviceKind::Discrete, Backend::Dx12)),
            samples: Samples::Off,
        },
        Pick {
            why: "Vulkan died on NVK: GL of the same card, not the processor",
            ask: ask(nvk, GraphicsStep::OtherBackend, Some(Backend::Vulkan)),
            adapter: Some(offer(DeviceKind::Discrete, Backend::Gl)),
            samples: Samples::Off,
        },
        Pick {
            why: "two that draw: the first, with its samples",
            ask: ask(vec![first.clone(), second], GraphicsStep::AsChosen, None),
            adapter: Some(first),
            samples: Samples::Eight,
        },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let plan = plan_graphics(&row.ask);
        let adapter = match plan.adapter {
            PlannedAdapter::Offer(chosen) => Some(chosen),
            PlannedAdapter::NoneOffered => None,
        };
        if adapter != row.adapter || plan.samples != row.samples {
            failures.push(format!("{}: {adapter:?} at {:?}", row.why, plan.samples));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn the_processor_ranks_below_every_device_and_is_still_taken_and_said_when_it_is_all_there_is() {
    let kinds = vec![
        offer(DeviceKind::Cpu, Backend::Vulkan),
        offer(DeviceKind::Other, Backend::Vulkan),
        offer(DeviceKind::Virtual, Backend::Vulkan),
        offer(DeviceKind::Integrated, Backend::Vulkan),
        offer(DeviceKind::Discrete, Backend::Vulkan),
    ];
    let order: Vec<DeviceKind> =
        ranked(&ask(kinds, GraphicsStep::AsChosen, None)).iter().map(|offered| offered.kind).collect();
    let mut failures = Vec::new();
    let best_first =
        vec![DeviceKind::Discrete, DeviceKind::Integrated, DeviceKind::Virtual, DeviceKind::Other, DeviceKind::Cpu];
    if order != best_first {
        failures.push(format!("the kinds rank {order:?}"));
    }
    let processor = offer(DeviceKind::Cpu, Backend::Vulkan);
    for at in STEPS {
        let plan = plan_graphics(&ask(vec![processor.clone()], at, None));
        if plan.adapter != PlannedAdapter::Offer(processor.clone()) {
            failures.push(format!("{at:?}: the processor alone was refused: {:?}", plan.adapter));
        }
        if !plan.told().iter().any(|key| key.as_str() == "gpu-on-the-processor") {
            failures.push(format!("{at:?}: drawing on the processor is not said"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_lost_device_steps_down_at_every_step_even_when_the_run_closed_after_it() {
    let mut failures = Vec::new();
    for had in STEPS {
        let journal = vec![
            started(),
            step(had),
            graphics(Backend::Dx12),
            drew(),
            JournalEvent::DeviceLost { reason: "the graphics device was lost (Unknown): device removed".to_owned() },
            ended(EndedBy::Closed),
        ];
        let got = GraphicsLadder::after(&journal);
        if got != had.down() {
            failures.push(format!("{had:?}: {got:?}, want {:?}", had.down()));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
