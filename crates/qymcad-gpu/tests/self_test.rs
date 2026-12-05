//! THE SELF-TEST OF THE GRAPHICS SEES A DEVICE THAT DRAWS: on the adapters this machine offers, the choice of the
//! graphics of a run draws a square on them in the order it ranks them, and one of them draws it - with four samples
//! or, where four draw nothing, with one. A machine that offers no adapter passes over.

use qymcad_diag::Draws;
use qymcad_gpu::{ChoiceAsk, choose_graphics};
use qymcad_settings::{MachineState, Samples};

#[test]
fn the_self_test_sees_a_device_that_draws() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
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
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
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
