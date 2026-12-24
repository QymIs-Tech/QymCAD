//! THE WINDOW OUTLIVES ITS CARD: a frame laid out after the device of the window was lost goes through the toolkit's
//! own renderer, which panics writing shapes into the buffers of a lost device; and the renderer of the window opened
//! after it, on a device of its own, draws the frame the lost one drew, the font and the icons with it. The device is a
//! real one, taken away by `Device::destroy`.

use qymcad::harness::WindowKeeper;
use qymcad_gpu::{ChoiceAsk, GpuDevice, Health, choose_graphics};
use qymcad_settings::{MachineState, Samples};

#[path = "../../qymcad-gpu/tests/common/mod.rs"]
mod cards;
#[path = "common/toolkit.rs"]
mod toolkit;

use toolkit::{TOOLKIT_SIDE, painted, toolkit_on};

/// A frame of the window of `ctx`: words and a filled box, laid out by the toolkit.
fn frame(ctx: &egui::Context, words: &str) -> egui::FullOutput {
    let side = f32::from(u16::try_from(TOOLKIT_SIDE).expect("a side"));
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(side, side));
    let input = egui::RawInput { screen_rect: Some(area), ..egui::RawInput::default() };
    ctx.run_ui(input, |ui| {
        ui.label(words);
        let place = egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(60.0, 40.0));
        ui.painter().rect_filled(place, 4.0, egui::Color32::LIGHT_BLUE);
    })
}

/// What the painter of a window does with `output`: the textures sent, the shapes drawn, the textures let go.
fn shown(gpu: &GpuDevice, toolkit: &mut eframe::egui_wgpu::Renderer, seen: &Seen<'_>) -> Vec<u8> {
    let Seen { ctx, output } = seen;
    sent(gpu, toolkit, output);
    let jobs = ctx.tessellate(output.shapes.clone(), 1.0);
    painted(gpu, toolkit, &jobs)
}

/// A frame laid out and the context it was laid in.
struct Seen<'a> {
    ctx: &'a egui::Context,
    output: &'a egui::FullOutput,
}

/// The textures of `output` handed to `toolkit`.
fn sent(gpu: &GpuDevice, toolkit: &mut eframe::egui_wgpu::Renderer, output: &egui::FullOutput) {
    for (id, delta) in &output.textures_delta.set {
        toolkit.update_texture(gpu.device(), gpu.queue(), *id, delta);
    }
}

#[test]
fn a_frame_after_the_card_is_lost_is_let_past_and_the_next_window_draws_what_the_lost_one_drew() {
    let ask = ChoiceAsk::after(&[], &MachineState::default(), Samples::Off);
    let choice = choose_graphics(&cards::adapters(), None, &ask);
    let Ok(first) = choice.open() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let ctx = egui::Context::default();
    WindowKeeper::keep(&ctx, &first);
    let mut toolkit = toolkit_on(&first);
    let before = frame(&ctx, "The part of the hour");
    let drawn = shown(&first, &mut toolkit, &Seen { ctx: &ctx, output: &before });
    assert!(drawn.iter().any(|byte| *byte > 0 && *byte < 255), "GUARD: the words are in the picture");
    // letters the atlas does not hold yet, laid out while the card stands: a patch of the font
    let more = frame(&ctx, "The part of the hour 0123456789 QWXYZ");
    let drawn_more = shown(&first, &mut toolkit, &Seen { ctx: &ctx, output: &more });
    assert_ne!(drawn, drawn_more, "GUARD: the second frame is another");

    first.device().destroy();
    let lost = frame(&ctx, "The part of the hour 0123456789 QWXYZ");
    let jobs = ctx.tessellate(lost.shapes.clone(), 1.0);
    sent(&first, &mut toolkit, &lost);
    let mut encoder = first.device().create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let screen =
        eframe::egui_wgpu::ScreenDescriptor { size_in_pixels: [TOOLKIT_SIDE, TOOLKIT_SIDE], pixels_per_point: 1.0 };
    let _commands = toolkit.update_buffers(first.device(), first.queue(), &mut encoder, &jobs, &screen);
    assert!(matches!(first.health(), Health::Lost(_)), "the loss is not heard: {:?}", first.health());

    let second = choice.open().expect("the card opens a device again");
    WindowKeeper::keep(&ctx, &second);
    let mut toolkit = toolkit_on(&second);
    let after = frame(&ctx, "The part of the hour 0123456789 QWXYZ");
    let redrawn = shown(&second, &mut toolkit, &Seen { ctx: &ctx, output: &after });
    assert!(redrawn == drawn_more, "the next window draws other than the lost one drew");
}
