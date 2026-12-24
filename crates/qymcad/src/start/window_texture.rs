//! THE PICTURE OF THE CARD SHOWN BY THE WINDOW WHERE IT LIES. The one job owned here: the view the renderer of the
//! card drew ([`qymcad_gpu::GpuRenderer::frame_view`]) registered with the toolkit's own renderer, which draws the
//! window on the same device, so no pixel of the 3D view passes through the processor. Read back and uploaded again,
//! a view of 1920 x 1050 took 17 ms of the processor in every frame that drew it, the wait for the card aside.

use std::sync::Arc;

use eframe::egui_wgpu;
use egui::mutex::RwLock;
use qymcad_gpu::{GpuDevice, GpuRenderer};
use qymcad_raster::{PictureRefused, PixelSize};
use qymcad_viewport::PictureTexture;

/// The renderer the toolkit draws the window with, and the picture of the card registered with it.
pub struct WindowTexture {
    /// The device the toolkit and the renderer of the card share.
    gpu: GpuDevice,
    toolkit: Arc<RwLock<egui_wgpu::Renderer>>,
    registered: Option<Registered>,
}

/// A picture registered with the toolkit.
struct Registered {
    view: wgpu::TextureView,
    texture: egui::TextureId,
}

impl WindowTexture {
    /// The pictures drawn on `gpu` shown by `toolkit`, which draws on the same device.
    #[must_use]
    pub fn new(gpu: GpuDevice, toolkit: Arc<RwLock<egui_wgpu::Renderer>>) -> WindowTexture {
        WindowTexture { gpu, toolkit, registered: None }
    }
}

impl PictureTexture<GpuRenderer> for WindowTexture {
    fn texture(
        &mut self,
        renderer: &mut GpuRenderer,
        pixels: PixelSize,
        _ctx: &egui::Context,
    ) -> Result<egui::TextureId, PictureRefused> {
        let view = renderer.frame_view().ok_or(PictureRefused::NotDrawn { size: pixels })?;
        // the renderer draws every frame of one size into one picture: the toolkit is told of a new one alone
        if let Some(registered) = self.registered.as_ref().filter(|registered| registered.view == *view) {
            return Ok(registered.texture);
        }
        let device = self.gpu.device();
        let filter = wgpu::FilterMode::Linear;
        let mut toolkit = self.toolkit.write();
        let texture = if let Some(registered) = &self.registered {
            toolkit.update_egui_texture_from_wgpu_texture(device, view, filter, registered.texture);
            registered.texture
        } else {
            toolkit.register_native_texture(device, view, filter)
        };
        self.registered = Some(Registered { view: view.clone(), texture });
        Ok(texture)
    }
}
