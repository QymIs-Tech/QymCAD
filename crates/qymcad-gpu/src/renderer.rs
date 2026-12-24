//! THE RENDERER OF THE CARD: a [`FrameInput`] drawn into an offscreen picture by the pipelines of the plan, and the
//! picture read back. The one job owned here: [`Renderer`] for the graphics card, from the same input as the
//! processor's renderer, with every way the card goes wrong a typed answer.

use qymcad_diag::{GraphicsPlan, Lifecycle};
use qymcad_raster::{
    Canvas, CardTrouble, DrawResult, DrawStats, Factor, FloorDrawn, FrameInput, Grid, LayAsk, MarksAsked, OverDepth,
    PaintLit, Picture, PictureRefused, PixelGrid, PixelSize, Renderer, Rgba8, lay_overlays, light_whole,
};
use qymcad_scene::{BlockAsk, BlockCache, BufferLimits, GpuBlocks, Pass, PieceOf, gpu_blocks};
use qymcad_scheme::{Palette, Role};
use qymcad_settings::{GhostAlpha, Samples};
use qymcad_threads::ThreadBudget;
use qymcad_view::Camera;

use crate::device::fault_of;
use crate::edges::{EdgeAsk, EdgeBuffer};
use crate::kept::{KEPT_STRIDE, KeptAsk, KeptBuffers, KeptDrawnOf};
use crate::numbers::{FrameAsk, frame_bytes};
use crate::overlays::{MARK_FILL_STRIDE, MARK_LINE_STRIDE, MarkAsk, MarkBuffers, MarkCount};
use crate::pipelines::{COLOUR_FORMAT, DEPTH_FORMAT, EDGE_STRIDE, Pipelines};
use crate::seen::{Seen, SeenItems};
use crate::targets::Targets;
use crate::upload::{SceneBuffers, TableAsk, Tables};
use crate::{GpuDevice, GpuFault, GpuRefused, Health};

/// The bytes of a pixel of the picture.
const PIXEL_BYTES: u32 = 4;

/// Whether the journal was told the device was lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Told {
    /// Not yet.
    Nothing,
    /// It was: a lost device is told once.
    Lost,
}

/// THE RENDERER OF THE GRAPHICS CARD. Made once from a device and the plan of the run, whose samples every pipeline
/// bakes in; owned by its taker; it keeps the blocks of the scene, the geometry on the card and the last frame drawn.
#[derive(Debug)]
pub struct GpuRenderer {
    gpu: GpuDevice,
    plan: GraphicsPlan,
    samples: u32,
    pipes: Pipelines,
    tables: Tables,
    scene: SceneBuffers,
    blocks: BlockCache,
    edges: EdgeBuffer,
    marks: MarkBuffers,
    under: MarkBuffers,
    kept: KeptBuffers,
    threads: Option<ThreadBudget>,
    targets: Option<Targets>,
    drawn: Option<PixelSize>,
    faults: Vec<GpuFault>,
    told: Told,
}

/// What one frame on the card is drawn from, once the blocks and the edges are made.
pub(crate) struct Work<'a> {
    /// The blocks of the scene.
    pub(crate) blocks: &'a GpuBlocks,
    /// What of them the camera sees.
    pub(crate) seen: &'a SeenItems,
    /// The camera.
    pub(crate) camera: &'a Camera,
    /// The colours.
    pub(crate) palette: &'a Palette,
    /// Whether the floor is drawn.
    pub(crate) grid: Grid,
    /// What lies under everything.
    pub(crate) canvas: Canvas,
    /// How much of a pixel a ghost covers.
    pub(crate) ghost: GhostAlpha,
    /// The pixels of the frame.
    pub(crate) pixels: PixelSize,
    /// Where the body of each run of edges stands, then where each kept list is drawn from the centre of the view.
    pub(crate) places: &'a [qymcad_math::Placement],
    /// How they lie over the camera's viewport.
    pub(crate) pixel_grid: PixelGrid,
    /// The straight pieces of the edges written for this frame.
    pub(crate) segments: u32,
    /// The marks of the overlays a body may hide written for this frame.
    pub(crate) marks: MarkCount,
    /// The fills under a kept list written for this frame.
    pub(crate) under: MarkCount,
}

/// The indices a piece is drawn by: the first in its buffer, and how many.
#[derive(Clone, Copy)]
struct Drawn {
    first: u32,
    count: u32,
}

/// The colour attachment of a frame: where the pass draws, and what it is resolved into.
struct Attachment<'a> {
    view: &'a wgpu::TextureView,
    resolve: Option<&'a wgpu::TextureView>,
    store: wgpu::StoreOp,
}

/// Whether the samples of a plan are drawn on `device`: the counts every device guarantees, and beyond them the counts
/// the adapter reported when the device was opened with the adapter's own format features.
fn samples_drawn(device: &wgpu::Device, samples: Samples) -> bool {
    let features = device.features();
    let count = samples.count();
    let guaranteed = [COLOUR_FORMAT, DEPTH_FORMAT]
        .iter()
        .all(|format| format.guaranteed_format_features(features).flags.sample_count_supported(count));
    guaranteed || features.contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)
}

/// The fault an error scope caught, if any.
fn popped(scope: wgpu::ErrorScopeGuard) -> Option<GpuFault> {
    pollster::block_on(scope.pop()).map(|error| fault_of(&error))
}

impl GpuRenderer {
    /// A renderer drawing on `gpu` as `plan` says: its samples a pixel, baked into every pipeline.
    ///
    /// # Errors
    /// [`GpuRefused::Lost`] for a lost device, [`GpuRefused::SamplesUnsupported`] for samples the device does not
    /// draw with, [`GpuRefused::Faulted`] when the device refused to build a pipeline.
    pub fn new(gpu: GpuDevice, plan: GraphicsPlan) -> Result<GpuRenderer, GpuRefused> {
        if let Health::Lost(lost) = gpu.health() {
            return Err(GpuRefused::Lost(lost));
        }
        if !samples_drawn(gpu.device(), plan.samples) {
            return Err(GpuRefused::SamplesUnsupported { samples: plan.samples });
        }
        let samples = plan.samples.count();
        let scope = gpu.device().push_error_scope(wgpu::ErrorFilter::Validation);
        let pipes = Pipelines::new(gpu.device(), samples);
        let tables = Tables::new(&gpu, &pipes);
        if let Some(fault) = popped(scope) {
            return Err(GpuRefused::Faulted(fault));
        }
        Ok(GpuRenderer {
            gpu,
            plan,
            samples,
            pipes,
            tables,
            scene: SceneBuffers::default(),
            blocks: BlockCache::default(),
            edges: EdgeBuffer::default(),
            marks: MarkBuffers::default(),
            under: MarkBuffers::default(),
            kept: KeptBuffers::default(),
            threads: None,
            targets: None,
            drawn: None,
            faults: Vec::new(),
            told: Told::Nothing,
        })
    }

    /// The renderer making the blocks of the scene and the kept lists on `threads`.
    #[must_use]
    pub fn on(self, threads: ThreadBudget) -> GpuRenderer {
        GpuRenderer { blocks: BlockCache::on(threads.clone()), threads: Some(threads), ..self }
    }

    /// The plan the renderer draws by.
    #[must_use]
    pub fn plan(&self) -> &GraphicsPlan {
        &self.plan
    }

    /// Whether the device still draws.
    #[must_use]
    pub fn health(&self) -> Health {
        self.gpu.health()
    }

    /// THE LOST DEVICE TOLD TO THE JOURNAL, once: the graphics ladder of the next start reads it and steps down.
    /// Answers the health of the device.
    pub fn report_to(&mut self, lifecycle: &Lifecycle) -> Health {
        let health = self.gpu.health();
        if let Health::Lost(lost) = &health
            && self.told == Told::Nothing
        {
            lifecycle.note(&lost.journal_event());
            self.told = Told::Lost;
        }
        health
    }

    /// The faults the device raised since the last call, the frames that failed by them refused: what a scope caught
    /// in a frame and what no scope caught, oldest first.
    pub fn take_faults(&mut self) -> Vec<GpuFault> {
        let mut faults = std::mem::take(&mut self.faults);
        faults.extend(self.gpu.take_faults());
        faults
    }

    /// The picture of the last frame on the card, one sample a pixel, for the window to show as a texture; none
    /// before the first frame.
    #[must_use]
    pub fn frame_view(&self) -> Option<&wgpu::TextureView> {
        self.drawn.and(self.targets.as_ref()).map(|t| &t.colour_view)
    }

    /// Draws a frame of `work`, or says why not.
    pub(crate) fn draw_work(&mut self, work: &Work<'_>) -> Result<DrawStats, PictureRefused> {
        if let Health::Lost(_) = self.gpu.health() {
            return Err(PictureRefused::Card { trouble: CardTrouble::DeviceLost });
        }
        let device = self.gpu.device().clone();
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let _uploaded = self.scene.upload(&self.gpu, work.blocks);
        let frame = frame_bytes(&FrameAsk {
            camera: work.camera,
            palette: work.palette,
            ghost: work.ghost,
            pixels: work.pixels,
            grid: work.pixel_grid,
        });
        self.tables.write(
            &self.gpu,
            &self.pipes,
            &TableAsk {
                blocks: work.blocks,
                camera: work.camera,
                palette: work.palette,
                frame: &frame,
                places: work.places,
            },
        );
        if self.targets.as_ref().is_none_or(|t| t.size != work.pixels) {
            self.targets = Some(Targets::new(&device, work.pixels, self.samples));
        }
        // the floor is worked out in its shader every frame: nothing of it is kept
        let floor = if work.grid == Grid::Shown { FloorDrawn::Made } else { FloorDrawn::Hidden };
        let mut stats = DrawStats { blocks: work.blocks.stats, floor, ..DrawStats::default() };
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("qymcad-frame") });
        if let Some(targets) = &self.targets {
            self.encode(&mut encoder, targets, work, &mut stats);
        }
        self.gpu.queue().submit(Some(encoder.finish()));
        // the loss of a device is told when the device is asked: asked here, the frame it did not draw says so itself
        let _asked = device.poll(wgpu::PollType::Poll);
        let caught: Vec<GpuFault> = [popped(memory), popped(validation)].into_iter().flatten().collect();
        let failed = !caught.is_empty();
        self.faults.extend(caught);
        if let Health::Lost(_) = self.gpu.health() {
            self.drawn = None;
            return Err(PictureRefused::Card { trouble: CardTrouble::DeviceLost });
        }
        if failed {
            self.drawn = None;
            return Err(PictureRefused::Card { trouble: CardTrouble::Faulted });
        }
        self.drawn = Some(work.pixels);
        Ok(stats)
    }

    /// The passes of a frame, in the raster's order: solid, floor, edges, the overlays a body may hide, the depth of
    /// the ghosts, their colour, the kept lists over everything.
    fn encode(&self, encoder: &mut wgpu::CommandEncoder, targets: &Targets, work: &Work<'_>, stats: &mut DrawStats) {
        let attachment = match &targets.multisample {
            // The multisample picture is needed only for the resolve, so it is not kept.
            Some(view) => Attachment { view, resolve: Some(&targets.colour_view), store: wgpu::StoreOp::Discard },
            None => Attachment { view: &targets.colour_view, resolve: None, store: wgpu::StoreOp::Store },
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("qymcad-frame"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: attachment.view,
                resolve_target: attachment.resolve,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(canvas(work)), store: attachment.store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, self.tables.frame_group(), &[]);
        stats.solid = self.pieces(&mut pass, work, Pass::Solid, &self.pipes.solid);
        if work.grid == Grid::Shown {
            pass.set_pipeline(&self.pipes.floor);
            pass.draw(0..3, 0..1);
        }
        if let Some(instances) = self.edges.instances()
            && work.segments > 0
        {
            // a run of the edges of one body each, carried by where the body stands: its place after the pieces'
            pass.set_pipeline(&self.pipes.edges);
            pass.set_vertex_buffer(0, instances.slice(..u64::from(work.segments) * EDGE_STRIDE));
            for (at, run) in self.edges.runs().iter().enumerate() {
                if work.seen.item(run.item()) == Seen::Out {
                    continue;
                }
                let Some(offset) = self.tables.piece_offset(work.blocks.pieces.len().saturating_add(at)) else {
                    continue;
                };
                pass.set_bind_group(1, self.tables.piece_group(), &[offset]);
                pass.draw(0..6, run.first..run.first.saturating_add(run.count));
            }
        }
        self.fills(&mut pass, &self.marks, work.marks);
        if let Some(lines) = self.marks.lines()
            && work.marks.lines > 0
        {
            pass.set_pipeline(&self.pipes.mark_lines);
            pass.set_vertex_buffer(0, lines.slice(..u64::from(work.marks.lines) * MARK_LINE_STRIDE));
            pass.draw(0..6, 0..work.marks.lines);
        }
        self.kept_lists(&mut pass, work, OverDepth::Hidden);
        let _depth = self.pieces(&mut pass, work, Pass::Ghost, &self.pipes.ghost_depth);
        stats.ghosts = self.pieces(&mut pass, work, Pass::Ghost, &self.pipes.ghost_colour);
        self.fills(&mut pass, &self.under, work.under);
        self.kept_lists(&mut pass, work, OverDepth::OnTop);
    }

    /// The fills of `marks`, `count` of them written for this frame.
    fn fills(&self, pass: &mut wgpu::RenderPass<'_>, marks: &MarkBuffers, count: MarkCount) {
        if let Some(fills) = marks.fills()
            && count.corners > 0
        {
            pass.set_pipeline(&self.pipes.mark_fills);
            pass.set_vertex_buffer(0, fills.slice(..u64::from(count.corners) * MARK_FILL_STRIDE));
            pass.draw(0..count.corners, 0..1);
        }
    }

    /// The marks of the depth `over` of the kept lists, each list where the frame draws it moved to: its place after
    /// the pieces' and the edges'.
    fn kept_lists(&self, pass: &mut wgpu::RenderPass<'_>, work: &Work<'_>, over: OverDepth) {
        let first = work.blocks.pieces.len().saturating_add(self.edges.runs().len());
        let pipe = match over {
            OverDepth::Hidden => &self.pipes.kept_hidden,
            OverDepth::OnTop => &self.pipes.kept,
        };
        for KeptDrawnOf { list, drawn } in self.kept.instances(over) {
            let Some(offset) = self.tables.piece_offset(first.saturating_add(list)) else { continue };
            pass.set_pipeline(pipe);
            pass.set_vertex_buffer(0, drawn.buffer.slice(..u64::from(drawn.count) * KEPT_STRIDE));
            pass.set_bind_group(1, self.tables.piece_group(), &[offset]);
            pass.draw(0..6, 0..drawn.count);
        }
    }

    /// Draws every piece of `pass` the camera sees with `pipeline`, a small one by its coarse triangles; answers the
    /// triangles drawn.
    fn pieces(
        &self,
        render: &mut wgpu::RenderPass<'_>,
        work: &Work<'_>,
        pass: Pass,
        pipeline: &wgpu::RenderPipeline,
    ) -> u32 {
        render.set_pipeline(pipeline);
        let blocks = work.blocks;
        let mut triangles = 0_u32;
        for (index, piece) in blocks.pieces.iter().enumerate() {
            let of_pass = match piece.of {
                PieceOf::Caps => Pass::Solid,
                PieceOf::Item(_) => {
                    let row = usize::try_from(piece.first_row).ok().and_then(|r| blocks.looks.get(r));
                    row.map_or(Pass::Solid, |r| r.pass)
                }
            };
            let seen = work.seen.piece(piece.of);
            if of_pass != pass || seen == Seen::Out {
                continue;
            }
            let Some(chunk) = self.scene.chunk(piece.place.chunk) else { continue };
            let Some(offset) = self.tables.piece_offset(index) else { continue };
            let Ok(base) = i32::try_from(piece.place.first_vertex) else { continue };
            let whole = qymcad_value::count32(piece.indices.len());
            // the coarse indices lie after the whole ones, over the same vertices
            let Drawn { first, count } = if seen == Seen::Small && !piece.coarse.is_empty() {
                let first = piece.place.first_index.saturating_add(whole);
                Drawn { first, count: qymcad_value::count32(piece.coarse.len()) }
            } else {
                Drawn { first: piece.place.first_index, count: whole }
            };
            render.set_bind_group(1, self.tables.piece_group(), &[offset]);
            render.set_vertex_buffer(0, chunk.vertices.slice(..));
            render.set_index_buffer(chunk.indices.slice(..), wgpu::IndexFormat::Uint32);
            render.draw_indexed(first..first.saturating_add(count), base, 0..1);
            triangles = triangles.saturating_add(count / 3);
        }
        triangles
    }

    /// The pixels of the colour of the last frame, read off the card.
    fn read_colour(&self, size: PixelSize) -> Option<Picture> {
        let targets = self.targets.as_ref()?;
        let device = self.gpu.device();
        let row = size.width.checked_mul(PIXEL_BYTES)?;
        let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("qymcad-read-back"),
            size: u64::from(padded) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("qymcad-read") });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &targets.colour,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(size.height),
                },
            },
            wgpu::Extent3d { width: size.width, height: size.height, depth_or_array_layers: 1 },
        );
        self.gpu.queue().submit(Some(encoder.finish()));
        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |mapped| {
            let _sent = sender.send(mapped);
        });
        device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        receiver.recv().ok()?.ok()?;
        let width = usize::try_from(size.width).ok()?;
        let height = usize::try_from(size.height).ok()?;
        let mut pixels = Vec::with_capacity(width.saturating_mul(height));
        {
            let mapped = slice.get_mapped_range();
            for line in mapped.chunks(usize::try_from(padded).ok()?).take(height) {
                let (texels, _) = line.as_chunks::<4>();
                for [r, g, b, a] in texels.iter().take(width) {
                    pixels.push(Rgba8 { r: *r, g: *g, b: *b, a: *a });
                }
            }
        }
        buffer.unmap();
        Picture::new(size, pixels).ok()
    }
}

/// The colour the frame is cleared to: what lies under everything, premultiplied.
fn canvas(work: &Work<'_>) -> wgpu::Color {
    let opaque = |role: Role| {
        let c = work.palette.colour(role);
        wgpu::Color { r: f64::from(c.r) / 255.0, g: f64::from(c.g) / 255.0, b: f64::from(c.b) / 255.0, a: 1.0 }
    };
    match work.canvas {
        Canvas::Viewport => opaque(Role::ViewportBg),
        Canvas::Thumbnail => opaque(Role::ThumbnailBg),
        Canvas::Clear => wgpu::Color::TRANSPARENT,
    }
}

impl Renderer for GpuRenderer {
    fn draw(&mut self, input: &FrameInput<'_>) -> DrawResult {
        if let Err(refused) = input.pixels.checked() {
            return DrawResult::Refused(refused);
        }
        let Some(grid) = PixelGrid::of(input.camera, input.pixels) else {
            return DrawResult::Refused(PictureRefused::Empty { size: input.pixels });
        };
        let limits = self.gpu.device().limits();
        let side = limits.max_texture_dimension_2d;
        if input.pixels.width > side || input.pixels.height > side {
            return DrawResult::Refused(PictureRefused::TooLarge {
                size: input.pixels,
                most: u64::from(side) * u64::from(side),
            });
        }
        let ask = BlockAsk {
            limits: BufferLimits { max_buffer_bytes: limits.max_buffer_size },
            shading: input.faces.shading,
        };
        let mut blocks = gpu_blocks(input.scene, ask, &mut self.blocks);
        light_whole(&mut blocks, &PaintLit { overlays: input.overlays, scene: input.scene, palette: input.palette });
        let edges =
            self.edges.write(&self.gpu, &EdgeAsk { scene: input.scene, look: input.edges, palette: input.palette });
        self.kept.write(
            &self.gpu,
            &KeptAsk {
                overlays: input.overlays,
                scene: input.scene,
                palette: input.palette,
                camera: input.camera,
                threads: self.threads.as_ref(),
            },
        );
        let mut places = self.edges.worlds(input.scene);
        places.extend(self.kept.stands());
        let ask = LayAsk {
            overlays: input.overlays,
            scene: input.scene,
            camera: input.camera,
            palette: input.palette,
            px_per_point: grid.mean(),
            marks: MarksAsked::Hidden,
        };
        let laid = lay_overlays(&ask);
        let hidden = MarkAsk { laid: &laid, camera: input.camera, grid, over: OverDepth::Hidden };
        let marks = self.marks.write(&self.gpu, &hidden);
        let filled = lay_overlays(&LayAsk { marks: MarksAsked::UnderKept, ..ask });
        let under = self.under.write(&self.gpu, &MarkAsk { laid: &filled, over: OverDepth::OnTop, ..hidden });
        let seen = SeenItems::of(input.scene, input.camera, grid);
        let work = Work {
            blocks: &blocks,
            seen: &seen,
            camera: input.camera,
            palette: input.palette,
            grid: input.floor.grid,
            canvas: input.floor.canvas,
            ghost: input.faces.ghost,
            pixels: input.pixels,
            pixel_grid: grid,
            segments: edges.segments,
            marks,
            under,
            places: &places,
        };
        match self.draw_work(&work) {
            Ok(stats) => DrawResult::Drawn(DrawStats {
                edges: edges.drawn,
                edges_left_out: edges.left_out,
                overlays: laid.drawn,
                ..stats
            }),
            Err(refused) => DrawResult::Refused(refused),
        }
    }

    fn read_back(&mut self, size: PixelSize) -> Option<Picture> {
        if let Health::Lost(_) = self.gpu.health() {
            return None;
        }
        let drawn = self.drawn?;
        if size.width == 0 || size.height == 0 {
            return None;
        }
        if drawn == size {
            return self.read_colour(drawn);
        }
        let factor = Factor::new(drawn.width / size.width)?;
        if size.times(factor) != drawn {
            return None;
        }
        self.read_colour(drawn).map(|picture| picture.downscale(factor))
    }
}
