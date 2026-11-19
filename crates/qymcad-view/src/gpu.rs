//! The numbers the graphics card projects with, made from the same camera math as [`Camera::project`] and
//! [`Camera::depth_ndc`]. The one job owned here: hand the card the camera, so the shader cannot hold a formula of its
//! own.
//!
//! The shader's vertex step, written once in WGSL by the graphics crate, is: `rel = p - target`; `side = rel . right`,
//! `height = rel . up`, `depth = rel . forward`; `shrink = 1 / max(1 + depth * inv_d_eye, floor)`;
//! `ndc = (side * shrink * scale / half_width, height * shrink * scale / half_height)`; the depth number is
//! `near / max(depth + 1 / inv_d_eye, near)` in perspective and `0.5 - depth / (2 * depth_half)` in orthographic.

use qymcad_math::{Point3, Unit3};

use crate::Camera;
use crate::camera::PERSPECTIVE_FLOOR;

/// Four `f32` of a direction or a point, as the card's `vec4<f32>`: `w` is 1 for a point and 0 for a direction.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct GpuVec4 {
    /// X.
    pub x: f32,
    /// Y.
    pub y: f32,
    /// Z.
    pub z: f32,
    /// 1 for a point, 0 for a direction.
    pub w: f32,
}

/// How the card turns a camera offset into the viewport's normalised coordinates.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct GpuLens {
    /// Points per millimetre in the plane of the centre.
    pub scale: f32,
    /// `1 / d_eye`; zero in orthographic.
    pub inv_d_eye: f32,
    /// Half the viewport's width, points.
    pub half_width: f32,
    /// Half the viewport's height, points.
    pub half_height: f32,
}

/// How the card turns a depth into the reversed depth number.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct GpuDepth {
    /// The near plane in perspective, millimetres from the eye; zero in orthographic.
    pub near: f32,
    /// Half the orthographic depth range round the centre, millimetres.
    pub depth_half: f32,
    /// The floor of the perspective divisor.
    pub floor: f32,
    /// Padding to sixteen bytes.
    pub pad: f32,
}

/// THE camera as the card reads it, laid out as the shader's uniform block.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct CameraUniforms {
    /// The centre of the view.
    pub target: GpuVec4,
    /// Rightwards on screen.
    pub right: GpuVec4,
    /// Upwards on screen.
    pub up: GpuVec4,
    /// Into the screen.
    pub forward: GpuVec4,
    /// The lens.
    pub lens: GpuLens,
    /// The depth.
    pub depth: GpuDepth,
}

fn point(p: Point3) -> GpuVec4 {
    GpuVec4 { x: qymcad_math::single(p.x), y: qymcad_math::single(p.y), z: qymcad_math::single(p.z), w: 1.0 }
}

fn direction(d: Unit3) -> GpuVec4 {
    let v = d.get();
    GpuVec4 { x: qymcad_math::single(v.x), y: qymcad_math::single(v.y), z: qymcad_math::single(v.z), w: 0.0 }
}

impl Camera {
    /// THE uniforms of the card, from the same numbers [`Camera::project`] and [`Camera::depth_ndc`] use.
    #[must_use]
    pub fn uniforms(&self) -> CameraUniforms {
        let basis = self.basis();
        CameraUniforms {
            target: point(self.target),
            right: direction(basis.right),
            up: direction(basis.up),
            forward: direction(basis.forward),
            lens: GpuLens {
                scale: qymcad_math::single(self.scale.px_per_mm),
                inv_d_eye: qymcad_math::single(self.inv_d_eye()),
                half_width: qymcad_math::single(self.viewport.width() * 0.5),
                half_height: qymcad_math::single(self.viewport.height() * 0.5),
            },
            depth: GpuDepth {
                near: qymcad_math::single(self.near()),
                depth_half: qymcad_math::single(self.depth_half()),
                floor: qymcad_math::single(PERSPECTIVE_FLOOR),
                pad: 0.0,
            },
        }
    }
}
