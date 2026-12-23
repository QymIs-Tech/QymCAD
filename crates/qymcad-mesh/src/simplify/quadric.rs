//! The quadric error of a corner: the planes of the triangles it stood on, summed, and the place of least error for the
//! corner a collapsed side leaves.

use qymcad_math::{Matrix3, Point3, Unit3, Vec3};

/// A quadric whose 3 x 3 part has a determinant under this share of the cube of its trace has no single point of
/// least error (the planes are parallel or meet in a line); the side's ends and middle are tried instead.
const SINGULAR_SHARE: f64 = 1e-9;

/// A symmetric 4 x 4 quadric of planes `a x + b y + c z + d = 0`, its ten distinct products summed with weights,
/// and the sum of the weights.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Quadric {
    aa: f64,
    ab: f64,
    ac: f64,
    ad: f64,
    bb: f64,
    bc: f64,
    bd: f64,
    cc: f64,
    cd: f64,
    dd: f64,
    weight: f64,
}

impl Quadric {
    /// The quadric of the plane through `through` square to `normal`, weighted by `weight` (the triangle's area).
    pub(super) fn of_plane(normal: Unit3, through: Point3, weight: f64) -> Quadric {
        let n = normal.get();
        let d = -n.dot(through.to_vec());
        Quadric {
            aa: n.x * n.x * weight,
            ab: n.x * n.y * weight,
            ac: n.x * n.z * weight,
            ad: n.x * d * weight,
            bb: n.y * n.y * weight,
            bc: n.y * n.z * weight,
            bd: n.y * d * weight,
            cc: n.z * n.z * weight,
            cd: n.z * d * weight,
            dd: d * d * weight,
            weight,
        }
    }

    pub(super) fn plus(self, o: Quadric) -> Quadric {
        Quadric {
            aa: self.aa + o.aa,
            ab: self.ab + o.ab,
            ac: self.ac + o.ac,
            ad: self.ad + o.ad,
            bb: self.bb + o.bb,
            bc: self.bc + o.bc,
            bd: self.bd + o.bd,
            cc: self.cc + o.cc,
            cd: self.cd + o.cd,
            dd: self.dd + o.dd,
            weight: self.weight + o.weight,
        }
    }

    /// The mean squared distance of `p` from the planes held, by their weights. The plain sum grows with every
    /// collapse however near the planes the point stays: on a ball of 57 120 triangles the sum held it at 19 254
    /// within 0.01 mm where the triangles' own sag allowed a tenth of that.
    fn error(self, p: Point3) -> f64 {
        let Point3 { x, y, z } = p;
        let sum = self.aa * x * x
            + 2.0 * self.ab * x * y
            + 2.0 * self.ac * x * z
            + 2.0 * self.ad * x
            + self.bb * y * y
            + 2.0 * self.bc * y * z
            + 2.0 * self.bd * y
            + self.cc * z * z
            + 2.0 * self.cd * z
            + self.dd;
        sum / self.weight.max(f64::MIN_POSITIVE)
    }

    /// The point of least error, where the 3 x 3 system has one (Cramer's rule over the determinants of
    /// [`Matrix3`]).
    fn optimum(self) -> Option<Point3> {
        let system = Matrix3 {
            x: Vec3 { x: self.aa, y: self.ab, z: self.ac },
            y: Vec3 { x: self.ab, y: self.bb, z: self.bc },
            z: Vec3 { x: self.ac, y: self.bc, z: self.cc },
        };
        let right = Vec3 { x: -self.ad, y: -self.bd, z: -self.cd };
        let determinant = system.determinant();
        let trace = (self.aa + self.bb + self.cc).abs();
        if !determinant.is_finite() || determinant.abs() < SINGULAR_SHARE * trace * trace * trace {
            return None;
        }
        let x = Matrix3 { x: right, ..system }.determinant() / determinant;
        let y = Matrix3 { y: right, ..system }.determinant() / determinant;
        let z = Matrix3 { z: right, ..system }.determinant() / determinant;
        Some(Point3 { x, y, z })
    }
}

/// Where a collapsed side's corner goes and what it costs.
#[derive(Clone, Copy)]
pub(super) struct Placed {
    pub(super) at: Point3,
    pub(super) cost: f64,
}

/// The two ends of a side.
pub(super) struct Ends {
    pub(super) start: Point3,
    pub(super) end: Point3,
}

/// The best place for the corner of a collapsed side with quadric `q`: the quadric's own optimum when it has one,
/// the side's two ends and its middle, whichever costs least.
pub(super) fn place(q: &Quadric, ends: &Ends) -> Placed {
    let middle = ends.start.lerp(ends.end, 0.5);
    let mut best = Placed { at: middle, cost: q.error(middle) };
    for at in q.optimum().into_iter().chain([ends.start, ends.end]) {
        let cost = q.error(at);
        if cost < best.cost {
            best = Placed { at, cost };
        }
    }
    best
}
