//! THE TABLES THE SHADER READS BESIDE THE GEOMETRY: the look table, the light table, where the edges and the kept lists
//! stand and the frame's uniform block. The one job owned here: write them for a frame. A change of look (a highlight,
//! a ghost, a colour) rewrites the look table alone, bytes and not megabytes; the geometry stands as it was sent
//! ([`crate::sending`]).

use qymcad_math::Placement;
use qymcad_scene::{Fill, GpuBlocks, LookRow, Paint, Pass};
use qymcad_scheme::Palette;
use qymcad_view::Camera;

use crate::GpuDevice;
use crate::numbers::{Bytes, FRAME_BYTES, LIGHT_SIDE, LightKey, light_levels};
use crate::pipelines::{PLACE_BYTES, Pipelines};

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
    places: wgpu::Buffer,
    place_room: u64,
    stride: u64,
    frame_group: wgpu::BindGroup,
    place_group: wgpu::BindGroup,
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
    /// Where the body of each run of edges stands ([`crate::edges::EdgeRun`]), then where each kept list is drawn
    /// ([`crate::kept::KeptBuffers::stands`]).
    pub(crate) places: &'a [Placement],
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
        // a dynamic offset is a multiple of the device's alignment (32, 64 or 256): the stride is the next multiple of it
        // past the 64 bytes of a place
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment).max(1);
        let stride = PLACE_BYTES.next_multiple_of(alignment);
        let places = place_buffer(device, stride);
        let frame_group =
            frame_group(device, pipes, &FrameParts { frame: &frame, looks: &looks.texture, lights: &lights });
        let place_group = place_group(device, pipes, &places);
        Tables { frame, looks, lights, light_key: None, places, place_room: 1, stride, frame_group, place_group }
    }

    /// Writes the tables of a frame: the uniform block, the look table and the places every frame, the light table
    /// when the camera turned or the palette changed its floor of light.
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
        let places = len(ask.places.len()).max(1);
        if places > self.place_room {
            self.places = place_buffer_of(device, PlaceRoom { stride: self.stride, places });
            self.place_room = places;
            self.place_group = place_group(device, pipes, &self.places);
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
        let mut stands = Bytes::with_capacity(usize::try_from(self.stride * places).unwrap_or(0));
        for world in ask.places {
            place(&mut stands, *world);
            pad_to(&mut stands, self.stride);
        }
        let stands = stands.done();
        if !stands.is_empty() {
            queue.write_buffer(&self.places, 0, &stands);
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

    /// The bind group of the places, read at [`Tables::place_offset`].
    pub(crate) fn place_group(&self) -> &wgpu::BindGroup {
        &self.place_group
    }

    /// The dynamic offset of place `index` in the bind group of the places.
    pub(crate) fn place_offset(&self, index: usize) -> Option<u32> {
        u32::try_from(len(index).checked_mul(self.stride)?).ok()
    }
}

/// The [`PLACE_BYTES`] of where a thing stands: the columns of the turn of `world` and its shift, each a vec4 of the
/// card.
pub(crate) fn place(out: &mut Bytes, world: Placement) {
    let turn = world.rotation;
    let columns = [
        turn.apply_unit(qymcad_math::Unit3::X).get(),
        turn.apply_unit(qymcad_math::Unit3::Y).get(),
        turn.apply_unit(qymcad_math::Unit3::Z).get(),
        world.shift,
    ];
    for column in columns {
        out.f32(qymcad_math::single(column.x));
        out.f32(qymcad_math::single(column.y));
        out.f32(qymcad_math::single(column.z));
        out.f32(0.0);
    }
}

/// Words of nothing after the [`PLACE_BYTES`] of a place, up to the stride of the places.
fn pad_to(out: &mut Bytes, stride: u64) {
    let mut written = PLACE_BYTES;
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

/// The buffer of one place.
fn place_buffer(device: &wgpu::Device, stride: u64) -> wgpu::Buffer {
    place_buffer_of(device, PlaceRoom { stride, places: 1 })
}

/// The places of a frame: how many, and how many bytes apart.
#[derive(Clone, Copy)]
struct PlaceRoom {
    stride: u64,
    places: u64,
}

/// The buffer of `room.places` places, `room.stride` bytes apart.
fn place_buffer_of(device: &wgpu::Device, room: PlaceRoom) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("qymcad-places"),
        size: room.stride.saturating_mul(room.places.max(1)),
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

/// The bind group of the places: one place, moved along by the dynamic offset.
fn place_group(device: &wgpu::Device, pipes: &Pipelines, places: &wgpu::Buffer) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("qymcad-places"),
        layout: &pipes.place_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: places,
                offset: 0,
                size: wgpu::BufferSize::new(PLACE_BYTES),
            }),
        }],
    })
}
