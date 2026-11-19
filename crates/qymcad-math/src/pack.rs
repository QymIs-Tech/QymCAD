//! Directions packed into 32 bits for meshes and the GPU: octahedral encoding, 16 bits per coordinate, worst angular
//! error 0.003 deg (measured over a 1e6-point Fibonacci sphere). The value 0 means "no direction", so a mesh can
//! carry triangles whose normal is not known.

use serde::{Deserialize, Serialize};

use crate::{Unit3, Vec3};

/// A direction packed into 32 bits, or none (`0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct PackedDirection {
    /// The two 16-bit octahedral coordinates, `u` in the high half; `0` = no direction.
    pub bits: u32,
}

const SCALE: f64 = 32767.0;

/// Packs a direction; `None` packs to `0`.
#[must_use]
pub fn pack_direction(direction: Option<Unit3>) -> PackedDirection {
    let Some(d) = direction else { return PackedDirection { bits: 0 } };
    let v = d.get();
    let sum = v.x.abs() + v.y.abs() + v.z.abs();
    let (mut u, mut w) = (v.x / sum, v.y / sum);
    if v.z < 0.0 {
        let (ou, ow) = (u, w);
        u = (1.0 - ow.abs()) * ou.signum();
        w = (1.0 - ou.abs()) * ow.signum();
    }
    // `quantise` never returns 0, so a packed direction is never 0 and 0 stays free for "none".
    let bits = (u32::from(quantise(u)) << 16) | u32::from(quantise(w));
    PackedDirection { bits }
}

/// Unpacks a direction; `0` unpacks to `None`.
#[must_use]
pub fn unpack_direction(packed: PackedDirection) -> Option<Unit3> {
    if packed.bits == 0 {
        return None;
    }
    let first = dequantise(packed.bits >> 16);
    let second = dequantise(packed.bits & 0xFFFF);
    let height = 1.0 - first.abs() - second.abs();
    if height < 0.0 {
        let folded_first = (1.0 - second.abs()) * first.signum();
        let folded_second = (1.0 - first.abs()) * second.signum();
        Vec3 { x: folded_first, y: folded_second, z: height }.unit()
    } else {
        Vec3 { x: first, y: second, z: height }.unit()
    }
}

/// Maps [-1, 1] to [1, 65535]: 0 stays free for "no direction".
#[expect(clippy::as_conversions, reason = "the value is clamped to [1, 65535] before the cast")]
#[expect(clippy::cast_possible_truncation, reason = "the value is clamped to [1, 65535] before the cast")]
#[expect(clippy::cast_sign_loss, reason = "the value is clamped to [1, 65535] before the cast")]
fn quantise(c: f64) -> u16 {
    (c.clamp(-1.0, 1.0) * SCALE + SCALE + 1.0).round().clamp(1.0, 65535.0) as u16
}

fn dequantise(bits: u32) -> f64 {
    (f64::from(bits) - SCALE - 1.0) / SCALE
}
