//! THE SHADER'S VERTEX STEP AND ITS BACK-FACE RULE, written again on the processor in the shader's own `f32`
//! arithmetic, line for line with `vs_mesh` and the rasteriser's winding test. The one job owned here: let a check
//! hold the card's projection and the card's culling against the camera's ([`Camera::project`],
//! [`Camera::depth_ndc`], [`Camera::facing_triangle`]) without a card.
//!
//! The card culls by WINDING: a triangle is kept when its corners, after the vertex step and the divide, turn
//! counter-clockwise in the normalised coordinates (y up), which is `FrontFace::Ccw` with `Face::Back` culled. That is
//! the camera's rule exactly and not an approximation of it: the projection from an eye in front of which every corner
//! stands keeps orientation, so the turn of the projected corners has the sign of `-(a - eye) . n`, where `n` is the
//! normal of the winding, and `Camera::facing_triangle` keeps a face when `n . (a - eye) < 0`. In orthographic the eye is at
//! infinity and both read the sign of `n . forward`. The camera's frame (right, up, forward) is left-handed, which is
//! why counter-clockwise on screen is the face turned to the eye.
//!
//! [`Camera::project`]: qymcad_view::Camera::project
//! [`Camera::depth_ndc`]: qymcad_view::Camera::depth_ndc
//! [`Camera::facing_triangle`]: qymcad_view::Camera::facing_triangle

use qymcad_math::Point3;
use qymcad_mesh::Triangle3;
use qymcad_view::{CameraUniforms, Facing, GpuVec4, ScreenPoint, ScreenRect};

/// A point after the shader's vertex step: the clip coordinates the rasteriser divides by `w`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipPoint {
    /// Across, before the divide.
    pub x: f32,
    /// Up, before the divide.
    pub y: f32,
    /// The reversed depth, before the divide.
    pub z: f32,
    /// The divisor: `1 + depth / d_eye` in perspective, 1 in orthographic.
    pub w: f32,
}

/// A point in the normalised coordinates of the viewport, after the divide: -1..1 across and up.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ndc {
    x: f32,
    y: f32,
}

/// The offset of a point from the camera's target, narrowed as the card holds it.
#[derive(Clone, Copy)]
struct Offset {
    x: f32,
    y: f32,
    z: f32,
}

/// The dot product of the first three components of `v` with the offset, in the order the shader writes it.
fn dot3(v: GpuVec4, r: Offset) -> f32 {
    r.x * v.x + r.y * v.y + r.z * v.z
}

/// THE SHADER'S VERTEX STEP (`clip_of` in the shader): the camera offset of `at` along right, up and forward, scaled
/// by the lens, the perspective divisor in `w` and the reversed depth in `z`, so that after the divide the point lands
/// where [`qymcad_view::Camera::project`] puts it and holds the depth [`qymcad_view::Camera::depth_ndc`] gives it.
///
/// In perspective the divisor is `1 + depth / d_eye` itself, not held at the camera's floor of 0.05: the card clips at
/// the near plane (1/1000 of the eye's distance) instead, so a point closer to the eye than 0.05 of its distance lands
/// where the true perspective puts it. Everywhere else the two are one formula.
#[must_use]
pub fn shader_clip(camera: &CameraUniforms, at: Point3) -> ClipPoint {
    let r = Offset {
        x: qymcad_math::single(at.x) - camera.target.x,
        y: qymcad_math::single(at.y) - camera.target.y,
        z: qymcad_math::single(at.z) - camera.target.z,
    };
    let side = dot3(camera.right, r);
    let height = dot3(camera.up, r);
    let depth = dot3(camera.forward, r);
    let scale = camera.lens.scale;
    let inv = camera.lens.inv_d_eye;
    let x = side * scale / camera.lens.half_width;
    let y = height * scale / camera.lens.half_height;
    if inv > 0.0 {
        let w = 1.0 + depth * inv;
        ClipPoint { x, y, z: camera.depth.near * inv, w }
    } else {
        ClipPoint { x, y, z: 0.5 - depth / (2.0 * camera.depth.depth_half), w: 1.0 }
    }
}

impl ClipPoint {
    /// Whether the rasteriser keeps the point: in front of the eye and not nearer than the near plane.
    #[must_use]
    pub fn in_front(self) -> bool {
        self.w > 0.0 && self.z <= self.w
    }

    /// The normalised coordinates after the divide; none behind the eye.
    fn ndc(self) -> Option<Ndc> {
        (self.w > 0.0).then(|| Ndc { x: self.x / self.w, y: self.y / self.w })
    }

    /// Where the point lands in `viewport`, y down as the screen counts it; none behind the eye.
    #[must_use]
    pub fn screen(self, viewport: ScreenRect) -> Option<ScreenPoint> {
        let ndc = self.ndc()?;
        let centre = viewport.centre();
        Some(ScreenPoint {
            x: centre.x + f64::from(ndc.x) * viewport.width() * 0.5,
            y: centre.y - f64::from(ndc.y) * viewport.height() * 0.5,
        })
    }

    /// The reversed depth the depth buffer takes; none behind the eye.
    #[must_use]
    pub fn depth_ndc(self) -> Option<f32> {
        (self.w > 0.0).then(|| self.z / self.w)
    }
}

/// THE SHADER'S BACK-FACE RULE: [`Facing::Front`] when the corners, after the vertex step, turn counter-clockwise in
/// the normalised coordinates, [`Facing::Back`] when they turn the other way or lie on one line (the rasteriser draws
/// no triangle of no area). `None` when a corner stands behind the eye: the card clips such a triangle at the near
/// plane first, and the part kept turns the same way as the whole.
#[must_use]
pub fn shader_facing(camera: &CameraUniforms, triangle: Triangle3) -> Option<Facing> {
    let [first, second, third] = triangle.corners;
    let a = shader_clip(camera, first).ndc()?;
    let b = shader_clip(camera, second).ndc()?;
    let c = shader_clip(camera, third).ndc()?;
    let turn = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    Some(if turn > 0.0 { Facing::Front } else { Facing::Back })
}
