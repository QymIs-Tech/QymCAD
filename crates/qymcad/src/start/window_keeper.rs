//! THE WINDOW KEPT THROUGH THE LOSS OF ITS CARD. The one job owned here: before a frame goes to the toolkit's own
//! renderer, ask whether the device of the window still draws, and take the shapes out of a frame it cannot draw - the
//! toolkit panics writing them into the buffers of a lost device; and hold the textures the toolkit was sent, so a
//! window opened on another device gets every one of them again: the toolkit itself sends each once.
//!
//! The window whose device is lost is closed and another opened in the same run (`crate::window`), the program, its
//! document and what is in hand untouched.

use egui::FullOutput;
use qymcad_diag::Lifecycle;
use qymcad_gpu::{GpuDevice, Health};

use crate::window_picture::WindowTextures;

/// Which textures the next frame brings to the renderer of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Brings {
    /// Those that changed, as the toolkit sends them.
    Changes,
    /// Every one: the renderer is new and holds none.
    Everything,
}

/// THE KEEPER OF THE WINDOW, a plugin of the toolkit's context: it sees every frame on its way to the renderer.
pub struct WindowKeeper {
    gpu: GpuDevice,
    textures: WindowTextures,
    brings: Brings,
}

impl WindowKeeper {
    /// Keeps the window of `ctx`, drawn on `gpu`: the first window of the run, or one opened after another was lost,
    /// whose renderer is brought every texture.
    pub fn keep(ctx: &egui::Context, gpu: &GpuDevice) {
        let moved = ctx.with_plugin(|keeper: &mut WindowKeeper| {
            keeper.gpu = gpu.clone();
            keeper.brings = Brings::Everything;
        });
        if moved.is_none() {
            ctx.add_plugin(WindowKeeper {
                gpu: gpu.clone(),
                textures: WindowTextures::default(),
                brings: Brings::Changes,
            });
        }
    }

    /// Whether the device of the window of `ctx` still draws; its loss is told to `lifecycle`, once. A window nobody
    /// keeps - a check without one - draws.
    #[must_use]
    pub fn health(ctx: &egui::Context, lifecycle: &Lifecycle) -> Health {
        ctx.with_plugin(|keeper: &mut WindowKeeper| keeper.gpu.report_to(lifecycle)).unwrap_or(Health::Ready)
    }
}

impl egui::Plugin for WindowKeeper {
    fn debug_name(&self) -> &'static str {
        "qymcad-window-keeper"
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut FullOutput) {
        self.textures.take(&output.textures_delta);
        if self.brings == Brings::Everything {
            self.brings = Brings::Changes;
            self.textures.bring(&mut output.textures_delta);
        }
        self.textures.forget(&output.textures_delta);
        if let Health::Lost(_) = self.gpu.asked() {
            output.shapes.clear();
            // the next frame closes the window: nothing else may ask for one
            ctx.request_repaint();
        }
    }
}
