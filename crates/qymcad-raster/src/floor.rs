//! THE FLOOR OF THE 3D VIEW: the plane Z = 0 under a grid, and the world axes, round what is looked at, worked out
//! pixel by pixel from the rays of the camera. The one job owned here: the picture of the floor for a camera, a
//! palette and a size.
//!
//! Reported behaviour: "in the 3D view the table, the grid and the axes are not endless - one sees the plane end as the
//! view moves". A square of lines round the middle of the view, faded by the number of a line, stopped 117 to 151 rows
//! under the horizon in perspective; run to the horizon instead, the grid became a ripple over the whole frame. So
//! every pixel casts its ray onto the plane: a line is drawn where the point met lies near it, its width measured in
//! pixels from the size of a pixel on the plane there; a level of the grid fades out as its lines close in under 30
//! points, the next level, five times coarser, taking its place; the whole floor fades out round the point looked at
//! (three times the view), the axes further out, the Z axis with its height. There is no edge to see.
//!
//! Along a row the ray changes by the same step from pixel to pixel, so the point met and the size of a pixel there
//! come from the row's first ray and two steps. Cast three times a pixel, the floor of a frame of 1100 x 800 took
//! 2.15 s of one thread in an unoptimised build.

use qymcad_math::{Point3, Rgb, Vec3};
use qymcad_scheme::{Palette, Role};
use qymcad_view::{Camera, ScreenPoint};

use crate::grid::{PixelGrid, PixelPlace};
use crate::ink::Ink;
use crate::{FloorNumbers, VIEW_NUMBERS};

/// The numbers of the floor, named once in [`crate::VIEW_NUMBERS`] and read by the graphics card too.
const FLOOR: FloorNumbers = VIEW_NUMBERS.floor;
const FIRST_STEP_MM: f64 = FLOOR.first_step_mm;
const STEP_FLOOR_POINTS: f64 = FLOOR.step_floor_points;
const LEVEL_RATIO: f64 = FLOOR.level_ratio;
const LEVELS: u32 = FLOOR.levels;
const LINE_POINTS: f64 = FLOOR.line_points;
const AXIS_POINTS: f64 = FLOOR.axis_points;
const AXIS_Z_POINTS: f64 = FLOOR.axis_z_points;
const FADE_GONE_POINTS: f64 = FLOOR.fade_gone_points;
const FADE_WHOLE_POINTS: f64 = FLOOR.fade_whole_points;
const GRAZING: f64 = FLOOR.grazing;
const AXIS_LEVEL: f64 = FLOOR.axis_level;
const REACH: f64 = FLOOR.reach;
const WHOLE_TO: f64 = FLOOR.whole_to;
const Z_REACH: f64 = FLOOR.z_reach;
const MINOR_ALPHA: f32 = FLOOR.minor_alpha;
const MAJOR_ALPHA: f32 = FLOOR.major_alpha;
/// A ray running closer than this to level meets the plane nowhere.
const LEVEL_RAY: f64 = 1e-12;
/// The pixels round the Z axis looked at, besides its width.
const Z_BOX_SLACK_PX: f64 = 2.0;

/// A ray of sight: where it starts and where it runs. In perspective it starts at the eye and runs one unit along the
/// line of sight per unit of `along`, so the distance gone along it is the depth from the eye.
#[derive(Clone, Copy, Debug)]
struct Sight {
    from: Vec3,
    along: Vec3,
}

impl Sight {
    fn plus(self, step: Sight, times: f64) -> Sight {
        Sight { from: self.from + step.from * times, along: self.along + step.along * times }
    }
}

/// A fade from nothing at `gone` to the whole at `whole`, smooth at both ends.
#[derive(Clone, Copy, Debug)]
struct Fade {
    gone: f64,
    whole: f64,
}

impl Fade {
    fn at(self, x: f64) -> f64 {
        let span = self.whole - self.gone;
        let t = if span.abs() > 0.0 { ((x - self.gone) / span).clamp(0.0, 1.0) } else { 1.0 };
        t * t * (3.0 - 2.0 * t)
    }
}

/// A coordinate of the point met on the plane and the pixels a millimetre along it spans there: the lines across X and the
/// lines across Y each fade by their own spacing on screen, so looked at low the lines running away from the eye stay
/// apart while those across the view close in.
#[derive(Clone, Copy, Debug)]
struct Across {
    value: f64,
    per_mm: f64,
}

/// A line and a pixel: how wide the line is and how far the pixel is from its middle, both in pixels.
#[derive(Clone, Copy, Debug)]
struct Cover {
    width: f64,
    off: f64,
}

/// How much of a pixel `off` pixels from the middle of a line `width` pixels wide the line covers.
fn covers(cover: Cover) -> f64 {
    (cover.width * 0.5 + 0.5 - cover.off).clamp(0.0, 1.0)
}

/// The floor of one frame.
#[derive(Clone, Debug)]
pub(crate) struct FloorGrid {
    first: Sight,
    right: Sight,
    down: Sight,
    perspective: Perspective,
    scale: f64,
    px_per_point: f64,
    levels: Vec<Spacing>,
    centre: Vec3,
    reach: f64,
    minor: Rgb,
    major: Rgb,
    axis_x: Rgb,
    axis_y: Rgb,
    axis_z: Rgb,
    z_box: Option<PixelBox>,
}

/// The spacing of the lines of one level of the grid, mm, and its inverse: a pixel multiplies by the inverse instead of
/// dividing, eight times.
#[derive(Clone, Copy, Debug)]
struct Spacing {
    mm: f64,
    inverse: f64,
}

/// Whether rays start at an eye, and where the near plane is along them.
#[derive(Clone, Copy, Debug)]
enum Perspective {
    /// Parallel rays.
    Ortho,
    /// From an eye.
    Eye {
        /// The near plane, mm along the line of sight from the eye.
        near: f64,
        /// `1 / d_eye`.
        inv_d_eye: f64,
    },
}

/// A box of pixels.
#[derive(Clone, Copy, Debug)]
struct PixelBox {
    min: ScreenPoint,
    max: ScreenPoint,
}

impl FloorGrid {
    /// The floor for `camera` and `palette` over pixels laid by `grid`.
    pub(crate) fn of(camera: &Camera, palette: &Palette, grid: PixelGrid) -> FloorGrid {
        let scale = camera.scale.px_per_mm.max(f64::MIN_POSITIVE);
        let mut step = FIRST_STEP_MM;
        while step * scale < STEP_FLOOR_POINTS {
            step *= LEVEL_RATIO;
        }
        let half_diagonal = camera.viewport.width().hypot(camera.viewport.height()) * 0.5 / scale;
        let inv = camera.inv_d_eye();
        let perspective = if inv > 0.0 {
            Perspective::Eye { near: f64::from(camera.uniforms().depth.near), inv_d_eye: inv }
        } else {
            Perspective::Ortho
        };
        let sight = |column: f64, row: f64| sight_of(camera, grid.screen(camera, PixelPlace { column, row }));
        let first = sight(0.0, 0.0);
        let step_of = |s: Sight| Sight { from: s.from - first.from, along: s.along - first.along };
        let target = camera.target.to_vec();
        let mut floor = FloorGrid {
            first,
            right: step_of(sight(1.0, 0.0)),
            down: step_of(sight(0.0, 1.0)),
            perspective,
            scale,
            px_per_point: grid.mean(),
            levels: (0..LEVELS)
                .scan(step, |spacing, _| {
                    let level = Spacing { mm: *spacing, inverse: 1.0 / *spacing };
                    *spacing *= LEVEL_RATIO;
                    Some(level)
                })
                .collect(),
            centre: Vec3 { x: target.x, y: target.y, z: 0.0 },
            reach: REACH * half_diagonal,
            minor: palette.colour(Role::GridMinor),
            major: palette.colour(Role::Grid),
            axis_x: palette.colour(Role::GridAxisX),
            axis_y: palette.colour(Role::GridAxisY),
            axis_z: palette.colour(Role::GridAxisZ),
            z_box: None,
        };
        floor.z_box = floor.z_box_of(camera, grid);
        floor
    }

    /// The pixels the Z axis can fall on, when both its ends stand in front of the eye; none means every pixel.
    fn z_box_of(&self, camera: &Camera, grid: PixelGrid) -> Option<PixelBox> {
        let foot = Point3::ORIGIN;
        let top = Point3 { x: 0.0, y: 0.0, z: self.reach * Z_REACH };
        let in_front = |p: Point3| match self.perspective {
            Perspective::Ortho => true,
            Perspective::Eye { near, inv_d_eye } => camera.project(p).depth.mm + 1.0 / inv_d_eye > near,
        };
        if !in_front(foot) || !in_front(top) {
            return None;
        }
        let a = grid.pixel(camera, camera.project(foot).screen);
        let b = grid.pixel(camera, camera.project(top).screen);
        let slack = AXIS_Z_POINTS * self.px_per_point + Z_BOX_SLACK_PX;
        Some(PixelBox {
            min: ScreenPoint { x: a.x.min(b.x) - slack, y: a.y.min(b.y) - slack },
            max: ScreenPoint { x: a.x.max(b.x) + slack, y: a.y.max(b.y) + slack },
        })
    }

    /// THE FLOOR ALONG ROW `row` of the picture, into `out`, one ink a pixel: the grid and the axes X and Y where a ray
    /// meets the plane, the Z axis where a ray passes by it; nothing where neither is.
    pub(crate) fn row(&self, row: u32, out: &mut [Ink]) {
        let start = self.first.plus(self.down, f64::from(row));
        let mut column = 0_u32;
        for pixel in out.iter_mut() {
            let sight = start.plus(self.right, f64::from(column));
            let mut ink = self.on_plane(sight);
            let inside = self.z_box.is_none_or(|b| {
                let x = f64::from(column) + 0.5;
                let y = f64::from(row) + 0.5;
                x >= b.min.x && x <= b.max.x && y >= b.min.y && y <= b.max.y
            });
            if inside {
                ink = self.z_axis(sight).over(ink);
            }
            *pixel = ink;
            column = column.saturating_add(1);
        }
    }

    /// The grid and the axes X and Y where `sight` meets the plane.
    fn on_plane(&self, sight: Sight) -> Ink {
        let Sight { from, along } = sight;
        let az = along.z;
        if az.abs() < LEVEL_RAY {
            return Ink::NONE;
        }
        let t = -from.z / az;
        if let Perspective::Eye { near, .. } = self.perspective
            && t <= near
        {
            return Ink::NONE;
        }
        let p = from + along * t;
        let r = (p - self.centre).length();
        if r >= 2.0 * self.reach {
            return Ink::NONE;
        }
        // The size of a pixel on the plane: how far the point met moves a pixel to the right and a pixel down.
        let dtx = -(self.right.from.z * az - from.z * self.right.along.z) / (az * az);
        let dty = -(self.down.from.z * az - from.z * self.down.along.z) / (az * az);
        let moved = |s: Sight, dt: f64| s.from + s.along * t + along * dt;
        let mx = moved(self.right, dtx);
        let my = moved(self.down, dty);
        let fw_x = (mx.x.abs() + my.x.abs()).max(LEVEL_RAY);
        let fw_y = (mx.y.abs() + my.y.abs()).max(LEVEL_RAY);
        let level = (az / along.length()).abs();
        let fade_in = Fade { gone: self.reach, whole: WHOLE_TO * self.reach };
        let fade_out = Fade { gone: 2.0 * self.reach, whole: 2.0 * WHOLE_TO * self.reach };
        let fade = fade_in.at(r) * Fade { gone: 0.0, whole: GRAZING }.at(level);
        let line = LINE_POINTS * self.px_per_point;
        let lod = Fade { gone: FADE_GONE_POINTS, whole: FADE_WHOLE_POINTS };
        let mut colour = Ink::NONE;
        if fade > 0.0 {
            let mut best = 0.0_f64;
            let mut finest = true;
            // Multiplied by inverses, not divided, and rounded by [`nearest_whole`]: the floor of an 887 x 686 view
            // took 90 ms of the processors a turned frame, 60 ms of it in this loop; with the inverses 63 ms, with
            // the rounding 52 ms, the picture the same to the bit.
            let inverse_x = 1.0 / fw_x;
            let inverse_y = 1.0 / fw_y;
            let per_point = 1.0 / self.px_per_point;
            for (level_at, spacing) in self.levels.iter().enumerate() {
                for across in [Across { value: p.x, per_mm: inverse_x }, Across { value: p.y, per_mm: inverse_y }] {
                    let Across { value, per_mm } = across;
                    let off = (value - nearest_whole(value * spacing.inverse) * spacing.mm).abs() * per_mm;
                    let cover = covers(Cover { width: line, off });
                    if cover > 0.0 {
                        let c = cover * lod.at(spacing.mm * per_mm * per_point);
                        if c > best {
                            best = c;
                            finest = level_at == 0;
                        }
                    }
                }
            }
            if best > 0.0 {
                let ink = if finest {
                    Ink::covering(self.minor, MINOR_ALPHA)
                } else {
                    Ink::covering(self.major, MAJOR_ALPHA)
                };
                colour = ink.times(qymcad_math::single(best * fade));
            }
        }
        let near_level = Fade { gone: 0.0, whole: AXIS_LEVEL }.at(level) * fade_out.at(r);
        if near_level > 0.0 {
            let axis = AXIS_POINTS * self.px_per_point;
            let ax = covers(Cover { width: axis, off: p.y.abs() / fw_y });
            if ax > 0.0 {
                colour = Ink::opaque(self.axis_x).times(qymcad_math::single(ax * near_level)).over(colour);
            }
            let ay = covers(Cover { width: axis, off: p.x.abs() / fw_x });
            if ay > 0.0 {
                colour = Ink::opaque(self.axis_y).times(qymcad_math::single(ay * near_level)).over(colour);
            }
        }
        colour
    }

    /// The Z axis where `sight` passes closest to the line standing up from the origin, fading with its height.
    fn z_axis(&self, sight: Sight) -> Ink {
        let Sight { from: o, along: d } = sight;
        let aa = d.dot(d);
        let b = d.z;
        let den = aa - b * b;
        if den <= LEVEL_RAY * aa {
            return Ink::NONE;
        }
        let dd = d.dot(o);
        let e = o.z;
        let along_ray = (b * e - dd) / den;
        let up_axis = (aa * e - b * dd) / den;
        let per_point = match self.perspective {
            Perspective::Ortho => 1.0 / self.scale,
            Perspective::Eye { near, inv_d_eye } => {
                if along_ray <= near {
                    return Ink::NONE;
                }
                along_ray * inv_d_eye / self.scale
            }
        };
        if up_axis < 0.0 {
            return Ink::NONE;
        }
        let closest = o + d * along_ray;
        let gap = Vec3 { x: closest.x, y: closest.y, z: closest.z - up_axis }.length();
        let width = AXIS_Z_POINTS * self.px_per_point;
        let fade = Fade { gone: self.reach * Z_REACH, whole: WHOLE_TO * self.reach * Z_REACH };
        let cover = covers(Cover { width, off: gap / per_point * self.px_per_point }) * fade.at(up_axis);
        Ink::opaque(self.axis_z).times(qymcad_math::single(cover))
    }
}

/// The ray of sight under a screen point, as the floor walks it: from the eye with a forward share of one in
/// perspective, from the plane of the centre along the line of sight in orthographic. The same rays as
/// [`Camera::ray`], scaled so the distance along them is the depth.
fn sight_of(camera: &Camera, s: ScreenPoint) -> Sight {
    let basis = camera.basis();
    let centre = camera.viewport.centre();
    let scale = camera.scale.px_per_mm.max(f64::MIN_POSITIVE);
    let side = basis.right.get() * ((s.x - centre.x) / scale) + basis.up.get() * (-(s.y - centre.y) / scale);
    let inv = camera.inv_d_eye();
    let target = camera.target.to_vec();
    if inv > 0.0 {
        Sight { from: target - basis.forward.get() * (1.0 / inv), along: basis.forward.get() + side * inv }
    } else {
        Sight { from: target + side, along: basis.forward.get() }
    }
}

/// 1.5 x 2^52: added to a float under 2^51 the sum's last bit is a unit, so the processor rounds it to the nearest
/// whole number, and taking it away again leaves that whole.
const ROUNDING_SHIFT: f64 = 6_755_399_441_055_744.0;

/// 2^51: below it [`ROUNDING_SHIFT`] rounds exactly; past it every float is whole.
const SHIFT_HOLDS: f64 = 2_251_799_813_685_248.0;

/// The whole number nearest `x`, a tie to the even one, without the call into the C library `f64::round` is on the
/// baseline x86-64 build (no SSE4.1): the floor of an 887 x 686 view rounds eight times a pixel, and with this took
/// 52 ms of the processors a turned frame against 63 ms, the picture the same to the bit.
fn nearest_whole(x: f64) -> f64 {
    if x.abs() >= SHIFT_HOLDS { x } else { (x + ROUNDING_SHIFT) - ROUNDING_SHIFT }
}
