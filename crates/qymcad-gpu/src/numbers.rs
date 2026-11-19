//! THE NUMBERS A FRAME IS DRAWN WITH, laid out byte by byte as the shader's uniform block `Frame`, and the light
//! table. The one job owned here: turn the camera, the palette and the view's settings into what the card reads, from
//! the doors that own each number - the camera's own uniforms ([`Camera::uniforms`]), the palette's colours and
//! shading, the light rule of the view ([`Lights::on`]) - so the card holds no formula of the view twice.
//!
//! The floor, the shading of ghosts and of the selection and the lift of a line are read from the one value both
//! renderers draw with ([`VIEW_NUMBERS`]), and the picture of the card is checked against the raster's.

use qymcad_math::{Rgb, Unit3, Vec3};
use qymcad_raster::{FloorNumbers, Lights, PixelGrid, PixelSize, ShadeNumbers, VIEW_NUMBERS};
use qymcad_scheme::{Lighting, Palette, Role, lit};
use qymcad_settings::GhostAlpha;
use qymcad_view::{Camera, CameraUniforms, GpuVec4, Orbit};

/// The bytes of the uniform block `Frame`: twenty-four rows of four `f32`.
pub(crate) const FRAME_BYTES: u64 = 24 * 16;

/// The entries of a side of the light table. A normal is read between its four nearest entries, which lie 1/128 of
/// the square apart; the light rule bends only where a light turns away from a face, and there a step of 1/128 moves
/// the light of a face by a share of a byte.
pub(crate) const LIGHT_SIDE: u32 = 128;

/// The numbers of the floor, the shading and the lines: the processor raster's, read from the one value both
/// renderers draw with.
const FLOOR: FloorNumbers = VIEW_NUMBERS.floor;
/// See [`FLOOR`].
const SHADE: ShadeNumbers = VIEW_NUMBERS.shade;

/// Four numbers of a row of the block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Four {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}

/// The bytes of a uniform block being written, little-endian as every card reads them.
#[derive(Debug, Default)]
pub(crate) struct Bytes {
    bytes: Vec<u8>,
}

impl Bytes {
    /// Room for `capacity` bytes.
    pub(crate) fn with_capacity(capacity: usize) -> Bytes {
        Bytes { bytes: Vec::with_capacity(capacity) }
    }

    /// One `f32`.
    pub(crate) fn f32(&mut self, value: f32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    /// One `u32`.
    pub(crate) fn u32(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    /// A row of four.
    fn four(&mut self, row: Four) {
        self.f32(row.x);
        self.f32(row.y);
        self.f32(row.z);
        self.f32(row.w);
    }

    /// A row of the camera's uniforms.
    fn gpu(&mut self, row: GpuVec4) {
        self.four(Four { x: row.x, y: row.y, z: row.z, w: row.w });
    }

    /// The bytes written.
    pub(crate) fn done(self) -> Vec<u8> {
        self.bytes
    }
}

/// What a frame's numbers are made from.
#[derive(Clone, Copy)]
pub(crate) struct FrameAsk<'a> {
    /// The camera.
    pub(crate) camera: &'a Camera,
    /// The colours.
    pub(crate) palette: &'a Palette,
    /// How much of a pixel a ghost covers.
    pub(crate) ghost: GhostAlpha,
    /// The pixels of the frame.
    pub(crate) pixels: PixelSize,
    /// How they lie over the camera's viewport.
    pub(crate) grid: PixelGrid,
}

/// A colour as shares of its bytes, covering `alpha` of a pixel and premultiplied by it.
fn covering(colour: Rgb, alpha: f32) -> Four {
    let share = |channel: u8| f32::from(channel) / 255.0 * alpha;
    Four { x: share(colour.r), y: share(colour.g), z: share(colour.b), w: alpha }
}

/// The coverage of a ghost, 0..1.
fn ghost_alpha(ghost: GhostAlpha) -> f32 {
    let held = u16::try_from(ghost.0.min(255)).unwrap_or(u16::MAX);
    f32::from(held) / 255.0
}

/// THE UNIFORM BLOCK OF A FRAME: the camera's own uniforms, the shading, the floor and the pixels.
pub(crate) fn frame_bytes(ask: &FrameAsk<'_>) -> Vec<u8> {
    let camera = ask.camera;
    let palette = ask.palette;
    let uniforms: CameraUniforms = camera.uniforms();
    let grid = ask.grid;
    let ppp = grid.mean();
    let mut out = Bytes::with_capacity(usize::try_from(FRAME_BYTES).unwrap_or(0));
    // The camera.
    out.gpu(uniforms.target);
    out.gpu(uniforms.right);
    out.gpu(uniforms.up);
    out.gpu(uniforms.forward);
    let lens = uniforms.lens;
    out.four(Four { x: lens.scale, y: lens.inv_d_eye, z: lens.half_width, w: lens.half_height });
    let depth = uniforms.depth;
    out.four(Four { x: depth.near, y: depth.depth_half, z: depth.floor, w: depth.pad });
    // The shading.
    let ghost = covering(palette.colour(Role::GhostTarget), 1.0);
    out.four(Four { w: ghost_alpha(ask.ghost), ..ghost });
    let emphasis = covering(palette.colour(Role::Emphasis), 1.0);
    out.four(Four { w: SHADE.hot_lift, ..emphasis });
    out.four(Four { x: SHADE.ghost_own, ..Four::default() });
    // The floor.
    let scale = camera.scale.px_per_mm.max(f64::MIN_POSITIVE);
    let mut step = FLOOR.first_step_mm;
    while step * scale < FLOOR.step_floor_points {
        step *= FLOOR.level_ratio;
    }
    let half_diagonal = camera.viewport.width().hypot(camera.viewport.height()) * 0.5 / scale;
    out.four(Four {
        x: qymcad_math::single(step),
        y: qymcad_math::single(FLOOR.reach * half_diagonal),
        z: qymcad_math::single(FLOOR.whole_to),
        w: 0.0,
    });
    out.four(Four {
        x: qymcad_math::single(FLOOR.fade_gone_points),
        y: qymcad_math::single(FLOOR.fade_whole_points),
        z: qymcad_math::single(FLOOR.grazing),
        w: qymcad_math::single(FLOOR.axis_level),
    });
    out.four(Four {
        x: qymcad_math::single(FLOOR.line_points * ppp),
        y: qymcad_math::single(FLOOR.axis_points * ppp),
        z: qymcad_math::single(FLOOR.axis_z_points * ppp),
        w: qymcad_math::single(FLOOR.z_reach),
    });
    // the floor is the plane of the level worked in: read through the camera in the level's frame
    let level = camera.in_level();
    out.four(Four {
        x: qymcad_math::single(level.target.x),
        y: qymcad_math::single(level.target.y),
        z: qymcad_math::single(FLOOR.level_ratio),
        w: qymcad_math::single(f64::from(FLOOR.levels)),
    });
    out.four(covering(palette.colour(Role::GridMinor), FLOOR.minor_alpha));
    out.four(covering(palette.colour(Role::Grid), FLOOR.major_alpha));
    out.four(covering(palette.colour(Role::GridAxisX), 1.0));
    out.four(covering(palette.colour(Role::GridAxisY), 1.0));
    out.four(covering(palette.colour(Role::GridAxisZ), 1.0));
    let seat = level.uniforms();
    out.gpu(seat.target);
    out.gpu(seat.right);
    out.gpu(seat.up);
    out.gpu(seat.forward);
    // The pixels.
    out.four(Four {
        x: qymcad_math::single(f64::from(ask.pixels.width)),
        y: qymcad_math::single(f64::from(ask.pixels.height)),
        z: qymcad_math::single(grid.across()),
        w: qymcad_math::single(grid.down()),
    });
    out.four(Four { x: qymcad_math::single(ppp), y: qymcad_math::single(VIEW_NUMBERS.lines.lift_px), z: 0.0, w: 0.0 });
    out.done()
}

/// What the light table was made from: it is made again only when one of them changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LightKey {
    /// The camera's angles: the lights are carried with the camera.
    orbit: Orbit,
    /// The turn of the frame of the level worked in, the orbit is read in.
    turn: qymcad_math::Rotation3,
    /// The light the darkest face keeps.
    floor: f32,
}

impl LightKey {
    /// The key of a frame.
    pub(crate) fn of(camera: &Camera, palette: &Palette) -> LightKey {
        LightKey { orbit: camera.orbit, turn: camera.frame.rotation, floor: palette.shading().floor_body }
    }
}

/// A coordinate of the light table's square, -1..1, at the middle of entry `k`.
fn table_coordinate(k: u32) -> f64 {
    (f64::from(k) + 0.5) / f64::from(LIGHT_SIDE) * 2.0 - 1.0
}

/// A point of the light table's square, each coordinate -1..1.
#[derive(Clone, Copy)]
struct SquarePoint {
    u: f64,
    v: f64,
}

/// The direction of the square's point unfolded from the octahedron, in the camera's frame (x right, y up, z towards
/// the eye): the inverse of `octahedral` in the shader.
fn unfolded(point: SquarePoint) -> Option<Unit3> {
    let SquarePoint { u, v } = point;
    let height = 1.0 - u.abs() - v.abs();
    if height < 0.0 {
        Vec3 { x: (1.0 - v.abs()) * u.signum(), y: (1.0 - u.abs()) * v.signum(), z: height }.unit()
    } else {
        Vec3 { x: u, y: v, z: height }.unit()
    }
}

/// THE LIGHT TABLE: for every entry the direction it stands for, turned into the world by the camera's frame, lit by
/// the view's two lights ([`Lights::on`]) over the palette's floor of light ([`lit`]), row after row.
pub(crate) fn light_levels(camera: &Camera, palette: &Palette) -> Vec<f32> {
    let lights = Lights::of(camera);
    let basis = camera.basis();
    let floor = palette.shading().floor_body;
    let side = usize::try_from(LIGHT_SIDE).unwrap_or(0);
    let mut levels = Vec::with_capacity(side * side);
    for row in 0..LIGHT_SIDE {
        for column in 0..LIGHT_SIDE {
            let turn = unfolded(SquarePoint { u: table_coordinate(column), v: table_coordinate(row) })
                .and_then(|seen| {
                    let s = seen.get();
                    (basis.right.get() * s.x + basis.up.get() * s.y - basis.forward.get() * s.z).unit()
                })
                .map_or(0.0, |normal| lights.on(normal));
            levels.push(lit(Lighting { floor, turn: qymcad_math::single(turn) }));
        }
    }
    levels
}
