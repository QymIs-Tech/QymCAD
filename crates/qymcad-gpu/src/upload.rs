//! WHAT THE CARD HOLDS BETWEEN FRAMES: the buffers of the scene's blocks, the look table, the light table, the rows of
//! every piece and the frame's uniform block. The one job owned here: put on the card what changed and nothing else.
//!
//! The geometry is uploaded again only when its identity changes ([`GeometryKey`]), and then, while the pieces lie
//! where they lay, only the pieces made anew ([`qymcad_scene::HeldPieces`]): a part of a board dragged sends its own
//! piece, not the board. A change of look (a highlight, a
//! ghost, a colour) rewrites the look table alone, bytes and not megabytes. Reported behaviour: with the highlight
//! baked into every vertex, the pointer over a part sent an engine of 23 million vertices (739 MB) to the card again,
//! and the window froze.

use qymcad_math::Placement;
use qymcad_scene::{Fill, GeometryKey, GpuBlocks, LookRow, Paint, Pass};
use qymcad_scheme::Palette;
use qymcad_view::Camera;

use crate::GpuDevice;
use crate::numbers::{Bytes, FRAME_BYTES, LIGHT_SIDE, LightKey, light_levels};
use crate::pipelines::{PIECE_BYTES, Pipelines};

/// Texels in one row of the look table: 2048, the smallest width a device may limit a texture to. The shader reads
/// the width back from the texture.
const LOOK_ROW: u32 = 2048;
/// The bytes of one texel of the look table: the colour and the bits of the look.
const LOOK_TEXEL: u32 = 8;
/// The bit of a row painted as selected; the shader's `HOT`.
const HOT: u32 = 1;
/// The bit of a row drawn see-through; the shader's `GHOST`.
const GHOST: u32 = 2;
/// The bit of a row filled flat, not lit; the shader's `FLAT`.
const FLAT: u32 = 4;

/// One buffer of vertices and its buffer of indices.
#[derive(Debug)]
pub(crate) struct Chunk {
    /// The vertices.
    pub(crate) vertices: wgpu::Buffer,
    /// The indices, local to each piece.
    pub(crate) indices: wgpu::Buffer,
}

/// The buffers of the scene, laid as the blocks place their pieces.
#[derive(Debug, Default)]
pub(crate) struct SceneBuffers {
    chunks: Vec<Chunk>,
    geometry: Option<GeometryKey>,
    /// The pieces the chunks hold, where each lies and what it was made under.
    held: qymcad_scene::HeldPieces,
}

/// How much one chunk holds.
#[derive(Clone, Copy, Debug, Default)]
struct Filled {
    vertices: u64,
    indices: u64,
}

impl SceneBuffers {
    /// Uploads the geometry of `blocks` when it is not what the card holds. Answers whether it was uploaded.
    pub(crate) fn upload(&mut self, gpu: &GpuDevice, blocks: &GpuBlocks) -> Uploaded {
        if self.geometry == Some(blocks.geometry) {
            return Uploaded::Kept;
        }
        // the pieces laid as the chunks hold them: only those made anew (a part dragged) are written, over their own
        // place; a board of hundreds of parts sends one part a step of a drag, not the whole board
        if let qymcad_scene::Sending::Pieces(changed) = self.held.sending(blocks)
            && !self.chunks.is_empty()
        {
            let now = qymcad_scene::HeldPieces::of(blocks);
            for at in changed {
                if let Some(piece) = blocks.pieces.get(at) {
                    self.write_piece(gpu, piece);
                }
            }
            self.geometry = Some(blocks.geometry);
            self.held = now;
            return Uploaded::Pieces;
        }
        let mut filled: Vec<Filled> = Vec::new();
        for piece in &blocks.pieces {
            let chunk = usize::try_from(piece.place.chunk).unwrap_or(usize::MAX);
            if chunk == usize::MAX {
                continue;
            }
            if filled.len() <= chunk {
                filled.resize(chunk + 1, Filled::default());
            }
            let ends = Filled {
                vertices: u64::from(piece.place.first_vertex) + len(piece.vertices.len()),
                indices: u64::from(piece.place.first_index) + len(piece.indices.len()),
            };
            if let Some(slot) = filled.get_mut(chunk) {
                slot.vertices = slot.vertices.max(ends.vertices);
                slot.indices = slot.indices.max(ends.indices);
            }
        }
        let device = gpu.device();
        self.chunks = filled
            .iter()
            .map(|f| Chunk {
                vertices: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("qymcad-vertices"),
                    size: (f.vertices * qymcad_scene::VERTEX_BYTES).max(4),
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                indices: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("qymcad-indices"),
                    size: (f.indices * qymcad_scene::INDEX_BYTES).max(4),
                    usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
            })
            .collect();
        // Every piece goes straight from the blocks into the chunk that holds it, whole: its vertices at one offset,
        // its indices at another, the indices local to the piece and its first vertex the base vertex of the draw.
        // Pieces of one making lie in one place, written once.
        let mut written = std::collections::HashSet::new();
        for piece in blocks.pieces.iter().filter(|piece| written.insert(piece.made)) {
            self.write_piece(gpu, piece);
        }
        self.geometry = Some(blocks.geometry);
        self.held = qymcad_scene::HeldPieces::of(blocks);
        Uploaded::Sent
    }

    /// Writes one piece into the chunk that holds it, whole: its vertices at one offset, its indices at another, the
    /// indices local to the piece and its first vertex the base vertex of the draw.
    fn write_piece(&self, gpu: &GpuDevice, piece: &qymcad_scene::GpuPiece) {
        let Some(chunk) = usize::try_from(piece.place.chunk).ok().and_then(|c| self.chunks.get(c)) else {
            return;
        };
        let mut vertices = Bytes::with_capacity(piece.vertices.len().saturating_mul(20));
        for v in piece.vertices.iter() {
            vertices.f32(v.at.x);
            vertices.f32(v.at.y);
            vertices.f32(v.at.z);
            vertices.u32(v.slot);
            vertices.u32(v.normal.bits);
        }
        let mut indices = Bytes::with_capacity(piece.indices.len().saturating_mul(4));
        for i in piece.indices.iter() {
            indices.u32(*i);
        }
        let queue = gpu.queue();
        let vertex_at = u64::from(piece.place.first_vertex) * qymcad_scene::VERTEX_BYTES;
        let index_at = u64::from(piece.place.first_index) * qymcad_scene::INDEX_BYTES;
        let vertices = vertices.done();
        let indices = indices.done();
        if !vertices.is_empty() {
            queue.write_buffer(&chunk.vertices, vertex_at, &vertices);
        }
        if !indices.is_empty() {
            queue.write_buffer(&chunk.indices, index_at, &indices);
        }
    }

    /// The chunk `chunk`.
    pub(crate) fn chunk(&self, chunk: u32) -> Option<&Chunk> {
        usize::try_from(chunk).ok().and_then(|c| self.chunks.get(c))
    }
}

/// Whether a frame sent the geometry to the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Uploaded {
    /// It did, every piece into buffers made anew.
    Sent,
    /// Only the pieces made anew, each over its own place.
    Pieces,
    /// The card held it already.
    Kept,
}

/// A count of elements as a `u64`.
fn len(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// The look table on the card and how many rows it has room for.
#[derive(Debug)]
struct LookTexture {
    texture: wgpu::Texture,
    rows: u32,
}

/// The tables the shader reads beside the geometry and the bind groups that hand them over.
#[derive(Debug)]
pub(crate) struct Tables {
    frame: wgpu::Buffer,
    looks: LookTexture,
    lights: wgpu::Texture,
    light_key: Option<LightKey>,
    pieces: wgpu::Buffer,
    piece_room: u64,
    stride: u64,
    frame_group: wgpu::BindGroup,
    piece_group: wgpu::BindGroup,
}

/// What the tables of a frame are made from.
#[derive(Clone, Copy)]
pub(crate) struct TableAsk<'a> {
    /// The blocks of the frame.
    pub(crate) blocks: &'a GpuBlocks,
    /// The camera: the lights are carried with it.
    pub(crate) camera: &'a Camera,
    /// The palette: the floor of light.
    pub(crate) palette: &'a Palette,
    /// The frame's uniform block.
    pub(crate) frame: &'a [u8],
    /// Where the body of each run of edges stands, written after the pieces ([`crate::edges::EdgeRun`]).
    pub(crate) edge_worlds: &'a [Placement],
}

impl Tables {
    /// Empty tables on `gpu`.
    pub(crate) fn new(gpu: &GpuDevice, pipes: &Pipelines) -> Tables {
        let device = gpu.device();
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("qymcad-frame"),
            size: FRAME_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let looks = look_texture(device, 1);
        let lights = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("qymcad-lights"),
            size: wgpu::Extent3d { width: LIGHT_SIDE, height: LIGHT_SIDE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        // a dynamic offset is a multiple of the device's alignment (32, 64 or 256): the rows and the placement of a
        // piece take 80 bytes, so the stride is the next multiple of the alignment past them
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment).max(1);
        let stride = PIECE_BYTES.next_multiple_of(alignment);
        let pieces = piece_buffer(device, stride);
        let frame_group =
            frame_group(device, pipes, &FrameParts { frame: &frame, looks: &looks.texture, lights: &lights });
        let piece_group = piece_group(device, pipes, &pieces);
        Tables { frame, looks, lights, light_key: None, pieces, piece_room: 1, stride, frame_group, piece_group }
    }

    /// Writes the tables of a frame: the uniform block and the look table every frame, the rows of every piece, the
    /// light table when the camera turned or the palette changed its floor of light.
    pub(crate) fn write(&mut self, gpu: &GpuDevice, pipes: &Pipelines, ask: &TableAsk<'_>) {
        let device = gpu.device();
        let queue = gpu.queue();
        let rows = u32::try_from(ask.blocks.looks.len().div_ceil(usize::try_from(LOOK_ROW).unwrap_or(1)))
            .unwrap_or(u32::MAX)
            .max(1);
        let mut regroup = false;
        if rows > self.looks.rows {
            self.looks = look_texture(device, rows);
            regroup = true;
        }
        let pieces = len(ask.blocks.pieces.len().saturating_add(ask.edge_worlds.len())).max(1);
        if pieces > self.piece_room {
            self.pieces = piece_buffer_of(device, PieceRows { stride: self.stride, pieces });
            self.piece_room = pieces;
            self.piece_group = piece_group(device, pipes, &self.pieces);
        }
        if regroup {
            self.frame_group = frame_group(
                device,
                pipes,
                &FrameParts { frame: &self.frame, looks: &self.looks.texture, lights: &self.lights },
            );
        }
        queue.write_buffer(&self.frame, 0, ask.frame);
        write_looks(queue, &self.looks, &ask.blocks.looks);
        let mut rows_of = Bytes::with_capacity(usize::try_from(self.stride * pieces).unwrap_or(0));
        for piece in &ask.blocks.pieces {
            piece_row(&mut rows_of, PieceRow { first_row: piece.first_row, rows: piece.rows, world: piece.world });
            pad_to(&mut rows_of, self.stride);
        }
        // the runs of the edges after the pieces: a place each, no row of looks
        for world in ask.edge_worlds {
            piece_row(&mut rows_of, PieceRow { first_row: 0, rows: 0, world: *world });
            pad_to(&mut rows_of, self.stride);
        }
        let rows_of = rows_of.done();
        if !rows_of.is_empty() {
            queue.write_buffer(&self.pieces, 0, &rows_of);
        }
        let key = LightKey::of(ask.camera, ask.palette);
        if self.light_key != Some(key) {
            let mut levels = Bytes::with_capacity(usize::try_from(LIGHT_SIDE * LIGHT_SIDE * 4).unwrap_or(0));
            for level in light_levels(ask.camera, ask.palette) {
                levels.f32(level);
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.lights,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &levels.done(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(LIGHT_SIDE * 4),
                    rows_per_image: Some(LIGHT_SIDE),
                },
                wgpu::Extent3d { width: LIGHT_SIDE, height: LIGHT_SIDE, depth_or_array_layers: 1 },
            );
            self.light_key = Some(key);
        }
    }

    /// The bind group of the frame: the uniform block, the look table, the light table.
    pub(crate) fn frame_group(&self) -> &wgpu::BindGroup {
        &self.frame_group
    }

    /// The bind group of the pieces, read at [`Tables::piece_offset`].
    pub(crate) fn piece_group(&self) -> &wgpu::BindGroup {
        &self.piece_group
    }

    /// The dynamic offset of piece `index` in the bind group of the pieces.
    pub(crate) fn piece_offset(&self, index: usize) -> Option<u32> {
        u32::try_from(len(index).checked_mul(self.stride)?).ok()
    }
}

/// What one piece of the card reads beside its vertices: its rows of the look table and where it stands.
#[derive(Clone, Copy)]
struct PieceRow {
    first_row: u32,
    rows: u32,
    world: Placement,
}

/// The [`PIECE_BYTES`] of `row`: its first row and how many, two words of nothing, then where it stands - the columns
/// of its turn and its shift, each a vec4 of the card.
fn piece_row(out: &mut Bytes, row: PieceRow) {
    out.u32(row.first_row);
    out.u32(row.rows);
    out.u32(0);
    out.u32(0);
    let turn = row.world.rotation;
    let columns = [
        turn.apply_unit(qymcad_math::Unit3::X).get(),
        turn.apply_unit(qymcad_math::Unit3::Y).get(),
        turn.apply_unit(qymcad_math::Unit3::Z).get(),
        row.world.shift,
    ];
    for column in columns {
        out.f32(qymcad_math::single(column.x));
        out.f32(qymcad_math::single(column.y));
        out.f32(qymcad_math::single(column.z));
        out.f32(0.0);
    }
}

/// Words of nothing after the [`PIECE_BYTES`] of a piece, up to the stride of the pieces.
fn pad_to(out: &mut Bytes, stride: u64) {
    let mut written = PIECE_BYTES;
    while written < stride {
        out.u32(0);
        written += 4;
    }
}

/// A look table of `rows` rows.
fn look_texture(device: &wgpu::Device, rows: u32) -> LookTexture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("qymcad-looks"),
        size: wgpu::Extent3d { width: LOOK_ROW, height: rows, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg32Uint,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    LookTexture { texture, rows }
}

/// A row of the look table as the shader reads it: the colour a byte a channel, and the bits of its look.
fn look_texel(row: LookRow, out: &mut Bytes) {
    out.u32(u32::from(row.tint.r) | (u32::from(row.tint.g) << 8) | (u32::from(row.tint.b) << 16));
    let paint = match row.paint {
        Paint::Plain => 0,
        Paint::Hot => HOT,
    };
    let pass = match row.pass {
        Pass::Solid => 0,
        Pass::Ghost => GHOST,
    };
    let fill = match row.fill {
        Fill::Shaded => 0,
        Fill::Flat => FLAT,
    };
    out.u32(paint | pass | fill);
}

/// Writes the look table whole, its last row filled out.
fn write_looks(queue: &wgpu::Queue, table: &LookTexture, looks: &[LookRow]) {
    let row_texels = usize::try_from(LOOK_ROW).unwrap_or(0);
    let all = usize::try_from(table.rows).unwrap_or(0).saturating_mul(row_texels);
    let mut out = Bytes::with_capacity(all.saturating_mul(8));
    for row in looks {
        look_texel(*row, &mut out);
    }
    for _ in looks.len()..all {
        out.u32(0);
        out.u32(0);
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &table.texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &out.done(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(LOOK_ROW * LOOK_TEXEL),
            rows_per_image: Some(table.rows),
        },
        wgpu::Extent3d { width: LOOK_ROW, height: table.rows, depth_or_array_layers: 1 },
    );
}

/// The buffer of the rows of one piece.
fn piece_buffer(device: &wgpu::Device, stride: u64) -> wgpu::Buffer {
    piece_buffer_of(device, PieceRows { stride, pieces: 1 })
}

/// The rows of the pieces of a frame: how many, and how many bytes apart.
#[derive(Clone, Copy)]
struct PieceRows {
    stride: u64,
    pieces: u64,
}

/// The buffer of the rows of `rows.pieces` pieces, `rows.stride` bytes apart.
fn piece_buffer_of(device: &wgpu::Device, rows: PieceRows) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("qymcad-pieces"),
        size: rows.stride.saturating_mul(rows.pieces.max(1)),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// What the bind group of the frame binds.
struct FrameParts<'a> {
    frame: &'a wgpu::Buffer,
    looks: &'a wgpu::Texture,
    lights: &'a wgpu::Texture,
}

/// The bind group of the frame.
fn frame_group(device: &wgpu::Device, pipes: &Pipelines, parts: &FrameParts<'_>) -> wgpu::BindGroup {
    let looks = parts.looks.create_view(&wgpu::TextureViewDescriptor::default());
    let lights = parts.lights.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("qymcad-frame"),
        layout: &pipes.frame_layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: parts.frame.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&looks) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&lights) },
        ],
    })
}

/// The bind group of the pieces: one piece's rows, moved along by the dynamic offset.
fn piece_group(device: &wgpu::Device, pipes: &Pipelines, pieces: &wgpu::Buffer) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("qymcad-pieces"),
        layout: &pipes.piece_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: pieces,
                offset: 0,
                size: wgpu::BufferSize::new(PIECE_BYTES),
            }),
        }],
    })
}
