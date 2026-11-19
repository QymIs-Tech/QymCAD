//! THE SELF-TEST OF THE GRAPHICS SEES A DEVICE THAT DRAWS: on the adapters this machine offers, the choice of the
//! graphics of a run draws a square on them in the order it ranks them, and one of them draws it - with four samples
//! or, where four draw nothing, with one. A machine that offers no adapter passes over.

use qymcad_diag::Draws;
use qymcad_gpu::{ChoiceAsk, choose_graphics};
use qymcad_settings::{AdapterChoice, Samples};

#[test]
fn the_self_test_sees_a_device_that_draws() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
    if adapters.is_empty() {
        eprintln!("PASSED OVER: this machine offers no graphics adapter");
        return;
    }
    let choice = choose_graphics(&adapters, None, &ChoiceAsk::after(&[], AdapterChoice::Automatic, Samples::Four));
    let drawn: Vec<_> = choice.offers().iter().map(|offer| offer.draws).collect();
    assert!(
        drawn.iter().any(|d| matches!(d, Draws::Yes | Draws::NoAntialiasing)),
        "no adapter of {} drew the square: {drawn:?}",
        adapters.len()
    );
}
