//! THE SELF-TEST OF THE GRAPHICS SEES A DEVICE THAT DRAWS: on the adapters this machine offers, the choice of the
//! graphics of a run draws a square on them in the order it ranks them, and one of them draws it - with four samples
//! or, where four draw nothing, with one. A machine that offers no adapter passes over.

use qymcad_diag::Draws;
use qymcad_gpu::{ChoiceAsk, choose_graphics};
use qymcad_settings::{MachineState, Samples};

mod common;

#[test]
fn the_self_test_sees_a_device_that_draws() {
    let adapters = common::adapters();
    if adapters.is_empty() {
        eprintln!("PASSED OVER: this machine offers no graphics adapter");
        return;
    }
    let choice = choose_graphics(&adapters, None, &ChoiceAsk::after(&[], &MachineState::default(), Samples::Four));
    let drawn: Vec<_> = choice.offers().iter().map(|offer| offer.draws).collect();
    assert!(
        drawn.iter().any(|d| matches!(d, Draws::Yes | Draws::NoAntialiasing)),
        "no adapter of {} drew the square: {drawn:?}",
        adapters.len()
    );
}

/// A WINDOW THAT DID NOT OPEN ON AN ADAPTER LEAVES IT OUT OF THE NEXT, UNTIL NONE IS LEFT: on the adapters this machine
/// offers, each choice of the windows of a run is refused in turn; every refusal names the adapter chosen, no adapter
/// is chosen twice, the refusals count every adapter offered, and the choice after the last one is refused in words.
#[test]
fn a_window_that_did_not_open_on_an_adapter_leaves_it_out_until_none_is_left() {
    let adapters = common::adapters();
    if adapters.is_empty() {
        println!("PASSED OVER: this machine offers no adapter");
        return;
    }
    let choice = qymcad_gpu::WindowChoice::new(ChoiceAsk::after(&[], &MachineState::default(), Samples::Off));
    let mut chosen = Vec::new();
    let mut faults = Vec::new();
    while let Ok(adapter) = choice.select(&adapters, None) {
        let info = adapter.get_info();
        let name = format!("{:?} {}", info.backend, info.name);
        if chosen.contains(&name) {
            faults.push(format!("{name} chosen twice"));
            break;
        }
        chosen.push(name);
        if choice.refuse("the window did not open").is_none() {
            faults.push("a refusal of a chosen adapter named none".to_owned());
            break;
        }
        if chosen.len() > adapters.len() {
            faults.push("more choices than adapters".to_owned());
            break;
        }
    }
    // one adapter offered through one backend under one name is one to refuse, however often it is listed
    let mut offered: Vec<String> = adapters
        .iter()
        .map(|adapter| format!("{:?} {}", adapter.get_info().backend, adapter.get_info().name))
        .collect();
    offered.sort();
    offered.dedup();
    if choice.refused().len() != offered.len() {
        faults.push(format!("{} refused of {} offered", choice.refused().len(), offered.len()));
    }
    if choice.refuse("again").is_some() {
        faults.push("a refusal with nothing chosen named an adapter".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}\nchosen: {chosen:?}");
}

/// A WINDOW WHOSE CARD IS LOST AGAIN AND AGAIN IS NOT OPENED ON IT WITHOUT END: after a first loss the next window
/// opens on the same adapter; every loss after it leaves the adapter out, however long the window lived, and a window
/// lost at once leaves it out the first time; after the second loss the processor comes first; the losses end, the
/// choice refused in words once no adapter is left.
#[test]
fn a_card_lost_again_is_left_out_and_the_windows_of_the_run_end_with_the_processor() {
    use std::time::Duration;

    use qymcad_gpu::{AfterLoss, WindowChoice};
    use qymcad_settings::GraphicsStep;

    let adapters = common::adapters();
    if adapters.is_empty() {
        println!("PASSED OVER: this machine offers no adapter");
        return;
    }
    let name = |adapter: &wgpu::Adapter| format!("{:?} {}", adapter.get_info().backend, adapter.get_info().name);
    let choice = || WindowChoice::new(ChoiceAsk::after(&[], &MachineState::default(), Samples::Off));
    let mut faults = Vec::new();
    let hour = Duration::from_secs(3600);

    let long = choice();
    let first = name(&long.select(&adapters, None).expect("an adapter"));
    if long.lost(hour) != AfterLoss::AsBefore {
        faults.push("a card lost once after an hour is left out".to_owned());
    }
    let again = name(&long.select(&adapters, None).expect("an adapter"));
    if again != first {
        faults.push(format!("after one loss the window opens on {again}, not on {first}"));
    }
    let mut opened = vec![again];
    for turn in 0..=adapters.len() {
        if !matches!(long.lost(hour), AfterLoss::WithoutIt(_)) {
            faults.push(format!("loss {turn} after the first leaves no adapter out"));
        }
        let Ok(next) = long.select(&adapters, None) else { break };
        if opened.contains(&name(&next)) {
            faults.push(format!("{} opened again after it was lost twice", name(&next)));
        }
        opened.push(name(&next));
        let step = long.choice().map(|choice| choice.plan().step);
        if step != Some(GraphicsStep::Processor) {
            faults.push(format!("after {} losses the window is planned at {step:?}", turn + 2));
        }
    }
    if long.select(&adapters, None).is_ok() {
        faults.push("the losses do not end".to_owned());
    }
    if long.lost(hour) != AfterLoss::Nowhere {
        faults.push("a loss with nothing chosen names an adapter".to_owned());
    }

    let short = choice();
    let _first = short.select(&adapters, None).expect("an adapter");
    if !matches!(short.lost(Duration::from_secs(1)), AfterLoss::WithoutIt(_)) {
        faults.push("a card lost as the window opened is not left out".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
