//! Rotations, rigid placements and general affine maps.
//!
//! A [`Placement`] is what the document stores for a component and what the kernel receives for a moved body: a
//! rotation and a shift, nothing else. Scale and mirror exist only in [`Affine3`], which file formats need on the way
//! in and split back into a rigid part and a rest ([`Affine3::split`]). The twelve stored numbers are
//! [`PlacementRows`] and nowhere else; every conversion from a file format's matrix goes through `From`/`TryFrom` on
//! these types.

use serde::{Deserialize, Serialize};

use crate::{Angle, AxisLine, Plane, Point3, Unit3, Vec3, tol};

/// A general 3x3 linear map, written as the images of the three world axes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Matrix3 {
    /// Where the X axis goes.
    pub x: Vec3,
    /// Where the Y axis goes.
    pub y: Vec3,
    /// Where the Z axis goes.
    pub z: Vec3,
}

/// A proper rotation: orthonormal, determinant +1. Private fields; made by [`Rotation3::about`],
/// [`Rotation3::from_axes`] or [`Rotation3::nearest`], so a scaled or sheared matrix cannot pose as a rotation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rotation3 {
    m: Matrix3,
}

/// Three turns about the world axes, applied about X first, then Y, then Z: how a person types a rotation (the six
/// numbers of a move are these three and a shift). Made into a rotation by [`Rotation3::from_turns`] and read back by
/// [`Rotation3::turns`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XyzTurns {
    /// The turn about X, applied first.
    pub x: Angle,
    /// The turn about Y, applied second.
    pub y: Angle,
    /// The turn about Z, applied last.
    pub z: Angle,
}

/// A rigid placement: first rotate, then shift.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    /// The rotation, applied first.
    pub rotation: Rotation3,
    /// The shift, applied after the rotation.
    pub shift: Vec3,
}

/// The stored form of a [`Placement`]: twelve numbers, row-major 3x4 (`r00 r01 r02 tx r10 ... tz`). This is the one
/// array of numbers allowed to stand for a meaning, because it is the file format; it is read back only through
/// [`Placement::from_rows`], which repairs a matrix that drifted from a rotation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlacementRows {
    /// The twelve numbers, row-major 3x4.
    pub values: [f64; 12],
}

/// The twelve numbers of a general affine map as files write it: row-major 3x4, applied to a column vector
/// (`r00 r01 r02 tx r10 ...`), the form of an IGES type 124 transform. Like [`PlacementRows`] it is the one array
/// allowed to stand for a meaning, because it is the file format; it is read only through [`Affine3::from_rows`],
/// which keeps scale, shear and mirror as written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AffineRows {
    /// The twelve numbers, row-major 3x4.
    pub values: [f64; 12],
}

/// A general affine map: a linear part (which may scale, shear or mirror) and a shift.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Affine3 {
    /// The linear part.
    pub linear: Matrix3,
    /// The shift, applied after the linear part.
    pub shift: Vec3,
}

/// An affine map split into the rigid placement closest to it and the rest (`affine = rigid after rest`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AffineParts {
    /// The rigid part: the nearest rotation and the shift.
    pub rigid: Placement,
    /// What is left: scale and shear, symmetric positive when the map does not mirror.
    pub rest: Matrix3,
    /// Whether the map turns space inside out (negative determinant).
    pub handedness: Handedness,
}

/// Whether a linear map keeps or swaps the handedness of space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handedness {
    /// Determinant positive.
    Kept,
    /// Determinant negative: a mirror. Mesh winding must be flipped when such a map is applied.
    Mirrored,
}

impl Matrix3 {
    /// The identity map.
    pub const IDENTITY: Matrix3 = Matrix3 {
        x: Vec3 { x: 1.0, y: 0.0, z: 0.0 },
        y: Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        z: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
    };

    /// The map applied to a vector.
    #[must_use]
    pub fn apply(self, v: Vec3) -> Vec3 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }

    /// `self` after `first`: the map that applies `first`, then `self`.
    #[must_use]
    pub fn after(self, first: Matrix3) -> Matrix3 {
        Matrix3 { x: self.apply(first.x), y: self.apply(first.y), z: self.apply(first.z) }
    }

    /// The determinant.
    #[must_use]
    pub fn determinant(self) -> f64 {
        self.x.dot(self.y.cross(self.z))
    }

    fn to_nalgebra(self) -> nalgebra::Matrix3<f64> {
        nalgebra::Matrix3::new(
            self.x.x, self.y.x, self.z.x, //
            self.x.y, self.y.y, self.z.y, //
            self.x.z, self.y.z, self.z.z,
        )
    }

    fn of_nalgebra(m: &nalgebra::Matrix3<f64>) -> Matrix3 {
        let column = |c: usize| Vec3 { x: m[(0, c)], y: m[(1, c)], z: m[(2, c)] };
        Matrix3 { x: column(0), y: column(1), z: column(2) }
    }
}

impl Rotation3 {
    /// No rotation.
    pub const IDENTITY: Rotation3 = Rotation3 { m: Matrix3::IDENTITY };

    /// The rotation by the rotation vector `w` (radians): about its direction by its length. The exponential map of
    /// rotations; [`Rotation3::vector`] is its inverse.
    #[must_use]
    pub fn of_vector(w: Vec3) -> Rotation3 {
        match w.unit() {
            Some(axis) => Rotation3::about(axis, Angle::radians(w.length())),
            None => Rotation3::IDENTITY,
        }
    }

    /// The rotation vector of a rotation, its length in [0, pi]. Read through the unit quaternion of the rotation (the
    /// largest of its four parts taken first), so it stays exact near a half turn, where the trace form loses half its
    /// digits.
    #[must_use]
    pub fn vector(self) -> Vec3 {
        let Matrix3 { x, y, z } = self.m;
        let (m00, m10, m20) = (x.x, x.y, x.z);
        let (m01, m11, m21) = (y.x, y.y, y.z);
        let (m02, m12, m22) = (z.x, z.y, z.z);
        let trace = m00 + m11 + m22;
        let quarter = |s: f64| s * 0.25;
        let q = if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            Quaternion { w: quarter(s), x: (m21 - m12) / s, y: (m02 - m20) / s, z: (m10 - m01) / s }
        } else if m00 > m11 && m00 > m22 {
            let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
            Quaternion { w: (m21 - m12) / s, x: quarter(s), y: (m01 + m10) / s, z: (m02 + m20) / s }
        } else if m11 > m22 {
            let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
            Quaternion { w: (m02 - m20) / s, x: (m01 + m10) / s, y: quarter(s), z: (m12 + m21) / s }
        } else {
            let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
            Quaternion { w: (m10 - m01) / s, x: (m02 + m20) / s, y: (m12 + m21) / s, z: quarter(s) }
        };
        let sign = if q.w < 0.0 { -1.0 } else { 1.0 };
        let v = Vec3 { x: q.x * sign, y: q.y * sign, z: q.z * sign };
        let half_sine = v.length();
        if half_sine <= tol::DIRECTION {
            return v * 2.0;
        }
        let angle = 2.0 * half_sine.atan2(q.w * sign);
        v * (angle / half_sine)
    }

    /// The rotation by `angle` about `axis` (right hand rule). The axis is a [`Unit3`], so a degenerate axis cannot
    /// reach here.
    #[must_use]
    pub fn about(axis: Unit3, angle: Angle) -> Rotation3 {
        let k = axis.get();
        let (s, c) = (angle.sin(), angle.cos());
        let turn = |v: Vec3| v * c + k.cross(v) * s + k * (k.dot(v) * (1.0 - c));
        Rotation3 {
            m: Matrix3 { x: turn(Matrix3::IDENTITY.x), y: turn(Matrix3::IDENTITY.y), z: turn(Matrix3::IDENTITY.z) },
        }
    }

    /// The rotation taking the world axes to a right-handed frame whose Z is `normal` and whose X is the part of
    /// `x_hint` square to it. `None` when the hint is parallel to the normal.
    #[must_use]
    pub fn from_axes(axes: crate::FrameAxes) -> Option<Rotation3> {
        let z = axes.normal.get();
        let x = (axes.x_hint.get() - z * axes.x_hint.get().dot(z)).unit()?.get();
        let y = z.cross(x);
        Some(Rotation3 { m: Matrix3 { x, y, z } })
    }

    /// The proper rotation nearest to `m` in the Frobenius sense (polar decomposition through the SVD). A matrix that
    /// drifted by rounding comes back orthonormal; a mirror comes back as the nearest proper rotation.
    #[must_use]
    pub fn nearest(m: Matrix3) -> Rotation3 {
        let svd = m.to_nalgebra().svd(true, true);
        match (svd.u, svd.v_t) {
            (Some(u), Some(v_t)) => {
                let mut r = u * v_t;
                if r.determinant() < 0.0 {
                    let mut u_flipped = u;
                    u_flipped.column_mut(2).neg_mut();
                    r = u_flipped * v_t;
                }
                Rotation3 { m: Matrix3::of_nalgebra(&r) }
            }
            (None, _) | (_, None) => Rotation3::IDENTITY,
        }
    }

    /// The rotation as a linear map.
    #[must_use]
    pub fn matrix(self) -> Matrix3 {
        self.m
    }

    /// The rotation applied to a vector.
    #[must_use]
    pub fn apply(self, v: Vec3) -> Vec3 {
        self.m.apply(v)
    }

    /// The rotation applied to a direction. A rotation keeps length, so the result is renormalised only to absorb
    /// rounding.
    #[must_use]
    pub fn apply_unit(self, d: Unit3) -> Unit3 {
        self.apply(d.get()).unit().unwrap_or(d)
    }

    /// The inverse rotation (the transpose).
    #[must_use]
    pub fn inverse(self) -> Rotation3 {
        let Matrix3 { x, y, z } = self.m;
        Rotation3 {
            m: Matrix3 {
                x: Vec3 { x: x.x, y: y.x, z: z.x },
                y: Vec3 { x: x.y, y: y.y, z: z.y },
                z: Vec3 { x: x.z, y: y.z, z: z.z },
            },
        }
    }

    /// `self` after `first`.
    #[must_use]
    pub fn after(self, first: Rotation3) -> Rotation3 {
        Rotation3 { m: self.m.after(first.m) }
    }

    /// True when the rotation differs from identity by less than [`tol::SAME_ROTATION`] in every entry.
    #[must_use]
    pub fn is_identity(self) -> bool {
        let d = |a: Vec3, b: Vec3| (a - b).length() < tol::SAME_ROTATION;
        d(self.m.x, Matrix3::IDENTITY.x) && d(self.m.y, Matrix3::IDENTITY.y) && d(self.m.z, Matrix3::IDENTITY.z)
    }

    /// The rotation of three turns: about X, then about Y, then about Z, all about the world axes.
    #[must_use]
    pub fn from_turns(turns: XyzTurns) -> Rotation3 {
        let x = Rotation3::about(Unit3::X, turns.x);
        let y = Rotation3::about(Unit3::Y, turns.y);
        let z = Rotation3::about(Unit3::Z, turns.z);
        z.after(y.after(x))
    }

    /// The three turns, about X, then Y, then Z, that make the rotation: the inverse of [`Rotation3::from_turns`], the
    /// turn about Y in [-90, 90] deg. With the turn about Y at a quarter either way only the difference of the other
    /// two is fixed (the two axes line up); the turn about X is taken as zero there. The quarter is told by the cosine
    /// of the turn about Y falling below `sqrt(tol::DIRECTION)`: the sine is read off one entry of the matrix, and near
    /// a quarter a rounding of `tol::DIRECTION` in that entry moves the cosine by its square root.
    #[must_use]
    pub fn turns(self) -> XyzTurns {
        let m = self.m;
        let y = (-m.x.z).clamp(-1.0, 1.0).asin();
        if y.cos() > tol::DIRECTION.sqrt() {
            XyzTurns {
                x: Angle::radians(m.y.z.atan2(m.z.z)),
                y: Angle::radians(y),
                z: Angle::radians(m.x.y.atan2(m.x.x)),
            }
        } else {
            XyzTurns { x: Angle::ZERO, y: Angle::radians(y), z: Angle::radians((-m.y.x).atan2(m.y.y)) }
        }
    }
}

impl Placement {
    /// Leaves everything where it is.
    pub const IDENTITY: Placement = Placement { rotation: Rotation3::IDENTITY, shift: Vec3::ZERO };

    /// A pure shift.
    #[must_use]
    pub fn shift(by: Vec3) -> Placement {
        Placement { rotation: Rotation3::IDENTITY, shift: by }
    }

    /// THE PLACEMENT OF A MOVE OF SIX NUMBERS: the turns about X, then Y, then Z through the origin
    /// ([`Rotation3::from_turns`]), then the shift. The one reading of the six numbers of a rigid move, its rebuild, its
    /// step and its gizmo alike.
    #[must_use]
    pub fn of_turns_and_shift(turns: XyzTurns, shift: Vec3) -> Placement {
        Placement { rotation: Rotation3::from_turns(turns), shift }
    }

    /// The rotation by `angle` about a line in space.
    #[must_use]
    pub fn about_line(line: AxisLine, angle: Angle) -> Placement {
        let rotation = Rotation3::about(line.direction, angle);
        let origin = line.origin.to_vec();
        Placement { rotation, shift: origin - rotation.apply(origin) }
    }

    /// The placement applied to a point. The identity gives the point back bit for bit: the sums of the rotation turn
    /// `-0.0` into `+0.0`, and a vertex placed by the identity would change the key of the document it is stored in.
    #[must_use]
    pub fn point(self, p: Point3) -> Point3 {
        if self == Placement::IDENTITY {
            return p;
        }
        Point3::from_vec(self.rotation.apply(p.to_vec()) + self.shift)
    }

    /// The placement applied to a displacement (the shift does not act on it).
    #[must_use]
    pub fn direction(self, d: Vec3) -> Vec3 {
        self.rotation.apply(d)
    }

    /// The placement that applies `self`, then `next`.
    #[must_use]
    pub fn then(self, next: Placement) -> Placement {
        Placement { rotation: next.rotation.after(self.rotation), shift: next.rotation.apply(self.shift) + next.shift }
    }

    /// The inverse placement. Exact for any placement, because the rotation is orthonormal by construction.
    #[must_use]
    pub fn inverse(self) -> Placement {
        let back = self.rotation.inverse();
        Placement { rotation: back, shift: -back.apply(self.shift) }
    }

    /// True when the two placements move every point of a unit ball by less than `within`.
    #[must_use]
    pub fn same_as(self, other: Placement, within: crate::Length) -> bool {
        let d = |a: Vec3, b: Vec3| (a - b).length() <= within.mm;
        d(self.shift, other.shift)
            && d(self.rotation.m.x, other.rotation.m.x)
            && d(self.rotation.m.y, other.rotation.m.y)
            && d(self.rotation.m.z, other.rotation.m.z)
    }

    /// The placement read from its stored form; a rotation part off a proper rotation by more than
    /// [`tol::STORED_ROTATION`] is repaired to the nearest one, so a file written by hand or a matrix drifted by a chain
    /// of products still gives a rigid placement: a drift of 1e-12 comes back orthonormal to under 1e-15.
    ///
    /// A rotation part within that tolerance is kept bit for bit: the repair through the SVD moves the last bits of a
    /// matrix that is a rotation already, so a placement saved and opened was not the placement saved, and the
    /// document read back had another key. Reported behaviour (a generated chain): a part turned by 3.47 rad about Z,
    /// saved and opened, read back with its Z axis `(0, -0, 0.9999999999999999)` as `(0, 0, 1)`.
    #[must_use]
    pub fn from_rows(rows: PlacementRows) -> Placement {
        let v = rows.values;
        let m = Matrix3 {
            x: Vec3 { x: v[0], y: v[4], z: v[8] },
            y: Vec3 { x: v[1], y: v[5], z: v[9] },
            z: Vec3 { x: v[2], y: v[6], z: v[10] },
        };
        let rotation = if is_rotation(m) { Rotation3 { m } } else { Rotation3::nearest(m) };
        Placement { rotation, shift: Vec3 { x: v[3], y: v[7], z: v[11] } }
    }

    /// The stored form.
    #[must_use]
    pub fn rows(self) -> PlacementRows {
        let Matrix3 { x, y, z } = self.rotation.m;
        let t = self.shift;
        PlacementRows { values: [x.x, y.x, z.x, t.x, x.y, y.y, z.y, t.y, x.z, y.z, z.z, t.z] }
    }
}

/// Whether `m` is a proper rotation within [`tol::STORED_ROTATION`]: unit columns square to each other, right-handed.
fn is_rotation(m: Matrix3) -> bool {
    let near = |value: f64, wanted: f64| (value - wanted).abs() <= tol::STORED_ROTATION;
    near(m.x.dot(m.x), 1.0)
        && near(m.y.dot(m.y), 1.0)
        && near(m.z.dot(m.z), 1.0)
        && near(m.x.dot(m.y), 0.0)
        && near(m.y.dot(m.z), 0.0)
        && near(m.z.dot(m.x), 0.0)
        && m.determinant() > 0.0
}

impl Affine3 {
    /// The map that moves nothing.
    pub const IDENTITY: Affine3 = Affine3 { linear: Matrix3::IDENTITY, shift: Vec3::ZERO };

    /// The map that scales every length by `factor` about the origin.
    #[must_use]
    pub fn scale(factor: f64) -> Affine3 {
        Affine3 {
            linear: Matrix3 {
                x: Vec3 { x: factor, y: 0.0, z: 0.0 },
                y: Vec3 { x: 0.0, y: factor, z: 0.0 },
                z: Vec3 { x: 0.0, y: 0.0, z: factor },
            },
            shift: Vec3::ZERO,
        }
    }

    /// THE REFLECTION THROUGH `plane`: every point stands as far behind the plane as it stood before it.
    #[must_use]
    pub fn mirror(plane: Plane) -> Affine3 {
        let normal = plane.normal.get();
        let across = plane.origin.to_vec().dot(normal);
        let image = |axis: Vec3| axis - normal * (2.0 * axis.dot(normal));
        Affine3 {
            linear: Matrix3 {
                x: image(Vec3 { x: 1.0, y: 0.0, z: 0.0 }),
                y: image(Vec3 { x: 0.0, y: 1.0, z: 0.0 }),
                z: image(Vec3 { x: 0.0, y: 0.0, z: 1.0 }),
            },
            shift: normal * (2.0 * across),
        }
    }

    /// The map read from its file form ([`AffineRows`]), as written: nothing is repaired, since a file's map may
    /// scale, shear or mirror.
    #[must_use]
    pub fn from_rows(rows: AffineRows) -> Affine3 {
        let v = rows.values;
        Affine3 {
            linear: Matrix3 {
                x: Vec3 { x: v[0], y: v[4], z: v[8] },
                y: Vec3 { x: v[1], y: v[5], z: v[9] },
                z: Vec3 { x: v[2], y: v[6], z: v[10] },
            },
            shift: Vec3 { x: v[3], y: v[7], z: v[11] },
        }
    }

    /// The map that applies `self`, then `next`.
    #[must_use]
    pub fn then(self, next: Affine3) -> Affine3 {
        Affine3 { linear: next.linear.after(self.linear), shift: next.linear.apply(self.shift) + next.shift }
    }

    /// The map applied to a point.
    #[must_use]
    pub fn point(self, p: Point3) -> Point3 {
        Point3::from_vec(self.linear.apply(p.to_vec()) + self.shift)
    }

    /// Whether the map turns space over: a negative determinant mirrors.
    #[must_use]
    pub fn handedness(self) -> Handedness {
        if self.linear.determinant() < 0.0 { Handedness::Mirrored } else { Handedness::Kept }
    }

    /// Splits the map into the nearest rigid placement and the rest, so a file's scaled or mirrored placement can be
    /// stored as a rigid placement plus a scale applied to the geometry.
    #[must_use]
    pub fn split(self) -> AffineParts {
        let handedness = self.handedness();
        let rotation = Rotation3::nearest(self.linear);
        let rest = rotation.inverse().matrix().after(self.linear);
        AffineParts { rigid: Placement { rotation, shift: self.shift }, rest, handedness }
    }
}

impl From<Placement> for Affine3 {
    fn from(p: Placement) -> Affine3 {
        Affine3 { linear: p.rotation.matrix(), shift: p.shift }
    }
}

/// A unit quaternion, read off a rotation matrix.
struct Quaternion {
    w: f64,
    x: f64,
    y: f64,
    z: f64,
}

/// An arc in space to lay as points: round `axis` through `centre`, from the point `from` off the centre, turning by
/// `sweep`, laid in `pieces` equal steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcSteps {
    /// The centre.
    pub centre: Point3,
    /// The start, as an offset from the centre.
    pub from: Vec3,
    /// The axis it turns round, by the right hand.
    pub axis: Unit3,
    /// How far it turns.
    pub sweep: Angle,
    /// How many steps, one at least.
    pub pieces: u32,
}

impl ArcSteps {
    /// THE POINTS OF THE ARC, from its start to its end, `pieces + 1` of them: the one way a turn round a centre is
    /// laid as a line of points.
    #[must_use]
    pub fn points(self) -> Vec<Point3> {
        let pieces = self.pieces.max(1);
        (0..=pieces)
            .map(|k| {
                let share = f64::from(k) / f64::from(pieces);
                let turn = Rotation3::about(self.axis, Angle::radians(self.sweep.to_radians() * share));
                self.centre + turn.apply(self.from)
            })
            .collect()
    }
}
