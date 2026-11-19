//! THE OFFSCREEN PICTURE: the colour a frame ends in, the multisample colour it is drawn into when the plan holds
//! several samples, and the depth. The one job owned here: keep them at the size of the frame, made again only when
//! the size changes.

use qymcad_raster::PixelSize;

use crate::pipelines::{COLOUR_FORMAT, DEPTH_FORMAT};

/// The pictures of one size.
#[derive(Debug)]
pub(crate) struct Targets {
    /// Their size.
    pub(crate) size: PixelSize,
    /// The colour of one sample a pixel: the frame itself, or what the multisample colour is resolved into. Copied
    /// out for the picture and shown by the window.
    pub(crate) colour: wgpu::Texture,
    /// Its view.
    pub(crate) colour_view: wgpu::TextureView,
    /// The multisample colour, when there is something to resolve. With one sample the pass draws straight into the
    /// colour: a target of one sample resolved into another is refused by the toolkit, and it closed the window on
    /// start.
    pub(crate) multisample: Option<wgpu::TextureView>,
    /// The depth.
    pub(crate) depth: wgpu::TextureView,
}

impl Targets {
    /// The pictures of `size` for `samples` a pixel.
    pub(crate) fn new(device: &wgpu::Device, size: PixelSize, samples: u32) -> Targets {
        let extent = wgpu::Extent3d { width: size.width.max(1), height: size.height.max(1), depth_or_array_layers: 1 };
        let texture = |label: &'static str, format: wgpu::TextureFormat, count: u32, usage: wgpu::TextureUsages| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count: count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        // COPY_SRC so the picture can be taken off the card: a mistake in the culling, the shading or the look table
        // does not fail, it draws the body wrong, and only the picture shows it.
        let colour = texture(
            "qymcad-colour",
            COLOUR_FORMAT,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        );
        let multisample = (samples > 1).then(|| {
            texture("qymcad-multisample", COLOUR_FORMAT, samples, wgpu::TextureUsages::RENDER_ATTACHMENT)
                .create_view(&wgpu::TextureViewDescriptor::default())
        });
        let depth = texture("qymcad-depth", DEPTH_FORMAT, samples, wgpu::TextureUsages::RENDER_ATTACHMENT)
            .create_view(&wgpu::TextureViewDescriptor::default());
        let colour_view = colour.create_view(&wgpu::TextureViewDescriptor::default());
        Targets { size, colour, colour_view, multisample, depth }
    }
}
