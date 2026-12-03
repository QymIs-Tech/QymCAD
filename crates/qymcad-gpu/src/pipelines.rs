//! THE PIPELINES OF THE CARD: the shader, the layouts of what it reads, and the seven ways it draws - the solid bodies,
//! the depth of the ghosts, the colour of the ghosts, the floor, the edges, and the lines and the fills of the
//! overlays a body may hide. The one job owned here: build them once, for the samples of the plan, which every
//! pipeline bakes in.
//!
//! The order of the passes is the processor raster's: the solid bodies (and the caps of the section) against the
//! reversed depth, the floor where no body stands, the edges hidden behind nearer bodies, the overlays a body may hide,
//! the ghosts as one pane.

use crate::numbers::FRAME_BYTES;
use crate::overlays::{MARK_FILL_STRIDE, MARK_LINE_STRIDE};

/// The format of the picture: standard RGB bytes kept as they are, premultiplied, as the processor's raster lays them
/// down. A target that converted to linear light would make the two pictures differ by the conversion.
pub(crate) const COLOUR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The format of the depth: the camera's REVERSED depth number, a float, cleared to 0 and compared greater, which keeps
/// the same relative precision at every distance.
pub(crate) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The bytes of one vertex of a body: the point, the row, the packed normal ([`qymcad_scene::VERTEX_BYTES`]).
const MESH_STRIDE: u64 = qymcad_scene::VERTEX_BYTES;
/// The bytes of one segment of an edge: both ends, the width in points, the colour.
pub(crate) const EDGE_STRIDE: u64 = 32;
/// The bytes of what a piece reads: its rows (four numbers) and its placement (the three columns of its turn and its
/// shift, a vec4 each).
pub(crate) const PIECE_BYTES: u64 = 80;

/// The pipelines and the layouts of the card.
#[derive(Debug)]
pub(crate) struct Pipelines {
    /// The frame's uniform block, the look table and the light table.
    pub(crate) frame_layout: wgpu::BindGroupLayout,
    /// The rows of one piece, at a dynamic offset.
    pub(crate) piece_layout: wgpu::BindGroupLayout,
    /// The solid bodies and the caps.
    pub(crate) solid: wgpu::RenderPipeline,
    /// The depth of the ghosts alone, drawn before their colour.
    pub(crate) ghost_depth: wgpu::RenderPipeline,
    /// The colour of the ghosts, only at the depth the pass before left.
    pub(crate) ghost_colour: wgpu::RenderPipeline,
    /// The floor.
    pub(crate) floor: wgpu::RenderPipeline,
    /// The edges.
    pub(crate) edges: wgpu::RenderPipeline,
    /// The lines of the overlays a body may hide.
    pub(crate) mark_lines: wgpu::RenderPipeline,
    /// The fills of the overlays a body may hide.
    pub(crate) mark_fills: wgpu::RenderPipeline,
}

/// Whether a pass writes the depth it draws at.
#[derive(Clone, Copy)]
enum DepthWrite {
    /// It does: what it draws hides what comes after.
    Writes,
    /// It does not: it is tested and leaves the depth as it was.
    Keeps,
}

/// How a pipeline of bodies treats depth and colour.
#[derive(Clone, Copy)]
struct BodyPass {
    label: &'static str,
    depth_write: DepthWrite,
    compare: wgpu::CompareFunction,
    blend: Option<wgpu::BlendState>,
    writes: wgpu::ColorWrites,
}

/// What every pipeline shares.
struct Common<'a> {
    device: &'a wgpu::Device,
    shader: &'a wgpu::ShaderModule,
    samples: u32,
}

/// The depth state of a pass.
fn depth(write: DepthWrite, compare: wgpu::CompareFunction) -> wgpu::DepthStencilState {
    let writes = match write {
        DepthWrite::Writes => true,
        DepthWrite::Keeps => false,
    };
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(writes),
        depth_compare: Some(compare),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}

impl Pipelines {
    /// Builds the shader and every pipeline for `samples` a pixel.
    pub(crate) fn new(device: &wgpu::Device, samples: u32) -> Pipelines {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("qymcad-view"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let frame_layout = frame_layout(device);
        let piece_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("qymcad-piece"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(PIECE_BYTES),
                },
                count: None,
            }],
        });
        let common = Common { device, shader: &shader, samples };
        let bodies = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("qymcad-bodies"),
            bind_group_layouts: &[Some(&frame_layout), Some(&piece_layout)],
            immediate_size: 0,
        });
        let alone = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("qymcad-frame-alone"),
            bind_group_layouts: &[Some(&frame_layout)],
            immediate_size: 0,
        });
        let solid = body_pipeline(
            &common,
            &bodies,
            BodyPass {
                label: "qymcad-solid",
                depth_write: DepthWrite::Writes,
                compare: wgpu::CompareFunction::Greater,
                blend: Some(wgpu::BlendState::REPLACE),
                writes: wgpu::ColorWrites::ALL,
            },
        );
        // A GHOST IS SEEN AS ITS NEAREST SURFACE, one pane of glass: this pass writes the depth of the ghosts and no
        // colour, and the colour pass after it blends only what lies at that depth. Blended face over face, the walls
        // of a hole through a ghost and the faces behind them heaped up darker than the rest.
        let ghost_depth = body_pipeline(
            &common,
            &bodies,
            BodyPass {
                label: "qymcad-ghost-depth",
                depth_write: DepthWrite::Writes,
                compare: wgpu::CompareFunction::Greater,
                blend: None,
                writes: wgpu::ColorWrites::empty(),
            },
        );
        let ghost_colour = body_pipeline(
            &common,
            &bodies,
            BodyPass {
                label: "qymcad-ghost-colour",
                depth_write: DepthWrite::Keeps,
                compare: wgpu::CompareFunction::GreaterEqual,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                writes: wgpu::ColorWrites::ALL,
            },
        );
        let floor = floor_pipeline(&common, &alone);
        // the edges are laid in the frames of their bodies and read where each body stands, as a piece does
        let edges = edge_pipeline(&common, &bodies);
        let mark_lines = mark_line_pipeline(&common, &alone);
        let mark_fills = mark_fill_pipeline(&common, &alone);
        Pipelines { frame_layout, piece_layout, solid, ghost_depth, ghost_colour, floor, edges, mark_lines, mark_fills }
    }
}

/// The layout of what every pipeline reads of the frame: its uniform block, the look table and the light table.
fn frame_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("qymcad-frame"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(FRAME_BYTES),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

/// The multisampling of every pipeline.
fn multisample(samples: u32) -> wgpu::MultisampleState {
    wgpu::MultisampleState { count: samples, ..wgpu::MultisampleState::default() }
}

/// A pipeline of bodies. Faces turned away from the eye are culled by their winding: counter-clockwise on screen is
/// the face turned to the eye, the camera's back-face rule (see [`crate::shader_facing`]).
fn body_pipeline(common: &Common<'_>, layout: &wgpu::PipelineLayout, pass: BodyPass) -> wgpu::RenderPipeline {
    let attributes = [
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint32, offset: 12, shader_location: 1 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint32, offset: 16, shader_location: 2 },
    ];
    let buffers = [wgpu::VertexBufferLayout {
        array_stride: MESH_STRIDE,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &attributes,
    }];
    let targets = [Some(wgpu::ColorTargetState { format: COLOUR_FORMAT, blend: pass.blend, write_mask: pass.writes })];
    common.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(pass.label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: common.shader,
            entry_point: Some("vs_mesh"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(depth(pass.depth_write, pass.compare)),
        multisample: multisample(common.samples),
        fragment: Some(wgpu::FragmentState {
            module: common.shader,
            entry_point: Some("fs_mesh"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// THE FLOOR: one triangle over the frame at the far end of the depth, passing only where no solid body was drawn,
/// writing no depth, so a ghost drawn after it shows the floor behind through itself.
fn floor_pipeline(common: &Common<'_>, layout: &wgpu::PipelineLayout) -> wgpu::RenderPipeline {
    let targets = [Some(wgpu::ColorTargetState {
        format: COLOUR_FORMAT,
        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    common.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("qymcad-floor"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: common.shader,
            entry_point: Some("vs_floor"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth(DepthWrite::Keeps, wgpu::CompareFunction::GreaterEqual)),
        multisample: multisample(common.samples),
        fragment: Some(wgpu::FragmentState {
            module: common.shader,
            entry_point: Some("fs_floor"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// THE EDGES: a strip of two triangles per segment, one instance a segment, its depth written by the fragment so a
/// line hides behind the solid bodies standing in front of it and writes no depth of its own.
fn edge_pipeline(common: &Common<'_>, layout: &wgpu::PipelineLayout) -> wgpu::RenderPipeline {
    let attributes = [
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32, offset: 24, shader_location: 2 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint32, offset: 28, shader_location: 3 },
    ];
    let buffers = [wgpu::VertexBufferLayout {
        array_stride: EDGE_STRIDE,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &attributes,
    }];
    let targets = [Some(wgpu::ColorTargetState {
        format: COLOUR_FORMAT,
        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    common.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("qymcad-edges"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: common.shader,
            entry_point: Some("vs_edge"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &buffers,
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth(DepthWrite::Keeps, wgpu::CompareFunction::GreaterEqual)),
        multisample: multisample(common.samples),
        fragment: Some(wgpu::FragmentState {
            module: common.shader,
            entry_point: Some("fs_edge"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// How a pipeline over the frame's block alone draws: its entry points, its vertices and how they step.
struct Alone<'a> {
    label: &'static str,
    vertex: &'static str,
    fragment: &'static str,
    buffers: &'a [wgpu::VertexBufferLayout<'a>],
}

/// A pipeline that reads the frame's block alone, blends premultiplied, writes no depth and passes where it stands at
/// or in front of what was drawn.
fn alone_pipeline(common: &Common<'_>, layout: &wgpu::PipelineLayout, alone: &Alone<'_>) -> wgpu::RenderPipeline {
    let targets = [Some(wgpu::ColorTargetState {
        format: COLOUR_FORMAT,
        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    common.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(alone.label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: common.shader,
            entry_point: Some(alone.vertex),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: alone.buffers,
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth(DepthWrite::Keeps, wgpu::CompareFunction::GreaterEqual)),
        multisample: multisample(common.samples),
        fragment: Some(wgpu::FragmentState {
            module: common.shader,
            entry_point: Some(alone.fragment),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// THE LINES OF THE OVERLAYS A BODY MAY HIDE: a strip of two triangles per straight piece, one instance a piece, laid
/// in pixels by the raster's layout; its depth written by the fragment so the line hides behind the solid bodies in
/// front of it.
fn mark_line_pipeline(common: &Common<'_>, layout: &wgpu::PipelineLayout) -> wgpu::RenderPipeline {
    let attributes = [
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32, offset: 24, shader_location: 2 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint32, offset: 28, shader_location: 3 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 32, shader_location: 4 },
    ];
    let buffers = [wgpu::VertexBufferLayout {
        array_stride: MARK_LINE_STRIDE,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &attributes,
    }];
    let alone =
        Alone { label: "qymcad-mark-lines", vertex: "vs_mark_line", fragment: "fs_mark_line", buffers: &buffers };
    alone_pipeline(common, layout, &alone)
}

/// THE FILLS OF THE OVERLAYS A BODY MAY HIDE: the triangles of the fills of faces, in pixels with their depth, both
/// windings drawn, hidden where a body stands in front of the face.
fn mark_fill_pipeline(common: &Common<'_>, layout: &wgpu::PipelineLayout) -> wgpu::RenderPipeline {
    let attributes = [
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint32, offset: 12, shader_location: 1 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32, offset: 16, shader_location: 2 },
    ];
    let buffers = [wgpu::VertexBufferLayout {
        array_stride: MARK_FILL_STRIDE,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &attributes,
    }];
    let alone =
        Alone { label: "qymcad-mark-fills", vertex: "vs_mark_fill", fragment: "fs_mark_fill", buffers: &buffers };
    alone_pipeline(common, layout, &alone)
}
