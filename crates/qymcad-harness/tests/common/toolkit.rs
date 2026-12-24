//! What the toolkit of a window paints, read off the card: its own renderer drawing the shapes of a frame, as the
//! window's painter does, into a picture of a check.

use eframe::egui_wgpu::{Renderer, ScreenDescriptor};

/// The side of the picture the toolkit paints into, pixels: a row of it holds a whole number of the 256 bytes a copy
/// off the card is laid by.
pub(crate) const TOOLKIT_SIDE: u32 = 512;

/// The renderer of the toolkit on the device `gpu`, as a window makes it.
pub(crate) fn toolkit_on(gpu: &qymcad_gpu::GpuDevice) -> Renderer {
    let options = eframe::egui_wgpu::RendererOptions { dithering: false, ..Default::default() };
    Renderer::new(gpu.device(), wgpu::TextureFormat::Rgba8Unorm, options)
}

/// The bytes of what `toolkit` paints of `jobs` over black, a point a pixel.
pub(crate) fn painted(gpu: &qymcad_gpu::GpuDevice, toolkit: &mut Renderer, jobs: &[egui::ClippedPrimitive]) -> Vec<u8> {
    let (width, height) = (TOOLKIT_SIDE, TOOLKIT_SIDE);
    let screen = ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point: 1.0 };
    let device = gpu.device();
    let extent = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(width * height * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let before = toolkit.update_buffers(device, gpu.queue(), &mut encoder, jobs, &screen);
    let mut pass = encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..wgpu::RenderPassDescriptor::default()
        })
        .forget_lifetime();
    toolkit.render(&mut pass, jobs, &screen);
    drop(pass);
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None },
        },
        extent,
    );
    gpu.queue().submit(before.into_iter().chain([encoder.finish()]));
    buffer.slice(..).map_async(wgpu::MapMode::Read, |mapped| mapped.expect("the picture mapped"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("the card answers");
    buffer.slice(..).get_mapped_range().to_vec()
}
