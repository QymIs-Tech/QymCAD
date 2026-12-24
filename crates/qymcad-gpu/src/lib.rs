//! The picture of the 3D view on the graphics card, and the choice of the card it is drawn on.
//!
//! - [`GpuRenderer`]: the second renderer behind THE renderer contract ([`qymcad_raster::Renderer`]): the same
//!   [`qymcad_raster::FrameInput`] the processor draws from, drawn into an offscreen picture and read back. The scene
//!   reaches the card through [`qymcad_scene::gpu_blocks`], the very blocks the processor's raster draws, uploaded
//!   again only when their geometry changes (the reuse of the blocks is counted in the frame's stats), whole or so
//!   many bytes a frame ([`Pace`]); the look table
//!   is rewritten every frame; the floor, the edges within their budget and the ghosts as one pane are drawn in the
//!   raster's order. Of the overlays the card draws the marks a body may hide, laid by the raster's one layout
//!   ([`qymcad_raster::lay_overlays`]) and tested against its own depth; the window paints the marks drawn over
//!   everything and the captions over its picture. A lost device or a fault in a frame is answered as
//!   [`qymcad_raster::PictureRefused::Card`].
//! - [`choose_graphics`], [`ChoiceAsk`], [`GraphicsChoice`]: every adapter the system offers probed for the sample
//!   counts the picture takes on it and drawn on before it is trusted, then the one plan of the run
//!   ([`qymcad_diag::plan_graphics`]: adapter, backend, samples, step) and the adapter it names. The plan is given to
//!   the renderer when it is made; no sample count, step or adapter lives anywhere else.
//! - [`GpuDevice`], [`Health`], [`DeviceLost`], [`GpuFault`]: the device with a watch on it. A device the driver
//!   takes away is [`Health::Lost`], told once to the run journal ([`GpuRenderer::report_to`]) so the next start
//!   steps down; an error no scope caught is a [`GpuFault`]. Neither is a panic.
//! - [`shader_clip`], [`shader_facing`]: the shader's vertex step and its back-face rule on the processor, in the
//!   shader's own arithmetic, so a check holds them against [`qymcad_view::Camera::project`] and
//!   [`qymcad_view::Camera::facing_triangle`] without a card.
//!
//! The shader (`shader.wgsl`) projects with the numbers [`qymcad_view::Camera::uniforms`] gives, lights with a table
//! made by the view's one light rule ([`qymcad_raster::Lights::on`]) and shades with the palette's floor of light, so
//! it holds no formula of the view twice. No egui: the window shows [`GpuRenderer::frame_view`] through its toolkit.

mod choose;
mod device;
mod draws;
mod edges;
mod kept;
mod mirror;
mod numbers;
mod overlays;
mod pipelines;
mod refused;
mod renderer;
mod seen;
mod sending;
mod targets;
mod upload;

pub use choose::{AfterLoss, ChoiceAsk, GraphicsChoice, WindowChoice, choose_graphics};
pub use device::{DeviceLost, FaultKind, GpuDevice, GpuFault, Health, LostWhy};
pub use mirror::{ClipPoint, shader_clip, shader_facing};
pub use refused::GpuRefused;
pub use renderer::GpuRenderer;
pub use sending::Pace;
