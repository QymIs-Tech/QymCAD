//! Mosaics of small regions that are one surface together: a spring's wire ([`coiled`]) and a smooth free form
//! ([`free_form`]). Both gather the tiles joined across edges that are not sharp - the one tile rule ([`is_tile`]) and
//! the one grouping ([`groups`]) - and both count the ways tiles bend by one rule ([`ways_of_bending`]).

use core::f64::consts::TAU;
use std::collections::BTreeMap;

use qymcad_math::fit::rms;
use qymcad_math::linalg::{self, DenseMatrix, Equations, Place};
use qymcad_math::{Groups, Joined, Matrix3, Point3, Vec3, tol};

use crate::Stopped;
use crate::geometry::{across, radial};
use crate::grower::{Grower, Sample};
use crate::partition::Partition;
use crate::prep::Across;
use crate::refine::{GiveUp, Miss, Run, refine};
use crate::surface::{Coil, Kind, Screw, Surface};
use qymcad_value::real;

/// How many triangles a plane may have and still be a tile of a free form: a flat bit of one, not a face beside it.
const TILE_UP_TO: usize = 40;

/// How few tiles make a free form or a coil.
const TILES_FROM: usize = 6;

/// How many ways of bending the tiles of a free form show at the least: a rounding and its corner spheres bend alike.
pub(crate) const BENDS_FROM: usize = 3;

/// Two bends more than this factor apart are two ways of bending.
const ANOTHER_BEND: f64 = 1.25;

/// A WIRE IS ROUND BEFORE IT IS REFINED: the corners of a spring's mesh stood 0.16 % of the wire apart in their
/// distance from the first middle line, those of every smooth patch whose normals let a screw through 8 % and more;
/// refining each of those to turn it down took a mesh of hearts and gears from 0.84 s to 2.2 s to split.
const ROUND_WIRE: f64 = 0.04;

/// A coil's turns must stand this many distance tolerances apart.
const TURNS_APART: f64 = 10.0;

/// A coil is refined on at most 600 corners in 20 steps, to a tenth of the distance tolerance.
const COIL_STEPS: u32 = 20;
const COIL_CORNERS: usize = 600;
const COIL_TIGHTER: f64 = 10.0;

/// The step of the central differences a coil's derivatives are taken by, as a share of each number's size.
const COIL_DIFFERENCE: f64 = 1e-6;

/// What a region with no surface counts as when tiles are gathered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unfitted {
    /// A tile: a coil's wire leaves regions no surface took.
    Tile,
    /// No tile: a free form is made of fitted tiles.
    Apart,
}

/// THE ONE TILE RULE: region `r` is a tile of a mosaic when it is curved by one of the five primitives, a small plane,
/// or - where `unfitted` says so - a region with no surface.
pub(crate) fn is_tile(part: &Partition, r: usize, unfitted: Unfitted) -> bool {
    if part.size(r) == 0 {
        return false;
    }
    match part.surface(r) {
        None => unfitted == Unfitted::Tile,
        Some(Surface::Plane(_)) => part.size(r) <= TILE_UP_TO,
        Some(Surface::Cylinder { .. } | Surface::Cone { .. } | Surface::Sphere { .. } | Surface::Torus { .. }) => true,
        Some(
            Surface::Helix(_) | Surface::RoundHelix(_) | Surface::Coil(_) | Surface::Spline(_) | Surface::Free { .. },
        ) => false,
    }
}

/// THE ONE COUNT OF WAYS OF BENDING: bends sorted, a step of more than [`ANOTHER_BEND`] starting a new way.
pub(crate) fn ways_of_bending<'s>(surfaces: impl Iterator<Item = &'s Surface>) -> usize {
    let mut bends: Vec<f64> = surfaces.filter_map(Surface::bend).map(super::surface::Bend::value).collect();
    bends.sort_by(f64::total_cmp);
    bends.windows(2).filter(|w| w[1] > ANOTHER_BEND * w[0]).count() + usize::from(!bends.is_empty())
}

/// THE ONE GROUPING OF TILES: the tiles joined across edges that are not sharp, in groups of [`TILES_FROM`] or more,
/// each group by region place, the groups in order of their first region.
fn groups(g: &Grower<'_>, part: &Partition, unfitted: Unfitted) -> Vec<Vec<usize>> {
    let mut union = Groups::new(part.places());
    for r in part.ids().filter(|&r| is_tile(part, r, unfitted)) {
        for &t in part.tris(r) {
            for u in g.around(t).filter(|&u| !g.sharp(Across { here: t, there: u })) {
                if let Some(other) = part.owner(u).filter(|&o| o != r && is_tile(part, o, unfitted)) {
                    union.join(Joined { one: r, other });
                }
            }
        }
    }
    let mut by_root: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for r in part.ids().filter(|&r| is_tile(part, r, unfitted)) {
        by_root.entry(union.group(r)).or_default().push(r);
    }
    let mut out: Vec<Vec<usize>> = by_root.into_values().filter(|members| members.len() >= TILES_FROM).collect();
    out.sort();
    out
}

/// The triangles of a group, region by region.
fn triangles_of(part: &Partition, members: &[usize]) -> Vec<usize> {
    members.iter().flat_map(|&r| part.tris(r).iter().copied()).collect()
}

/// A SPRING'S WIRE IS ONE COIL, NOT A MOSAIC. A round wire swept along a helix is no surface of revolution, and it
/// came apart into tiles of tori, spheres and cylinders: measured on three turns of radius 10 rising 4, wire 1, 1 768
/// regions and 4 993 faces. The tiles joined across edges that are not sharp are taken together, the coil fitted to
/// them, and taken where every triangle lies on it.
pub(crate) fn coiled(g: &Grower<'_>, part: &mut Partition) -> Result<(), Stopped> {
    for members in groups(g, part, Unfitted::Tile) {
        g.heard()?;
        let tris = triangles_of(part, &members);
        let Some(coil) = coil_about(g, &tris) else { continue };
        if g.all_fit(&tris, &coil) {
            part.gather(members[0], &tris);
            part.set_surface(members[0], Some(coil));
        }
    }
    Ok(())
}

/// A FREE FORM IS ONE REGION, NOT A MOSAIC. A smooth wall no plane, cylinder, cone, sphere or torus is - a loft, a
/// styled cover - is split into tiles, each within the tolerance of a surface of its own: measured on a smooth loft
/// through squares of 10, 6 and 10, 178 regions and 494 faces for the six the loft has. The tiles become one region of
/// a free form where they are many, bend in at least three ways, all face one side, and no single surface takes them
/// whole. A rounded bar stays itself: its roundings and corner spheres bend alike.
pub(crate) fn free_form(g: &Grower<'_>, part: &mut Partition) -> Result<(), Stopped> {
    for members in groups(g, part, Unfitted::Apart) {
        g.heard()?;
        if ways_of_bending(members.iter().filter_map(|&r| part.surface(r))) < BENDS_FROM {
            continue;
        }
        let tris = triangles_of(part, &members);
        let Some(mean) = g.mean_normal(&tris) else { continue };
        if tris.iter().any(|&t| !g.sliver(t) && g.normal(t).dot(mean.get()) <= 0.0) {
            continue;
        }
        let sample = Sample::of(g, &tris);
        let kinds = [Kind::Plane, Kind::Cylinder, Kind::Cone, Kind::Sphere, Kind::Torus];
        let one = |kind: Kind| g.fit_sample(&sample, kind).is_some_and(|s| g.all_fit(&tris, &s));
        if kinds.into_iter().any(|kind| !g.stop.asked() && one(kind)) {
            continue;
        }
        // a kind a stop left untried is no kind turned down
        g.heard()?;
        part.gather(members[0], &tris);
        part.set_surface(members[0], Some(Surface::Free { normal: mean }));
    }
    Ok(())
}

/// The two displacements of an outer product `first second^T`.
#[derive(Clone, Copy, Debug)]
struct Outer {
    first: Vec3,
    second: Vec3,
}

/// A symmetric sum of weighted outer products, as the three columns of a matrix.
fn add_outer(sum: &mut Matrix3, outer: Outer, weight: f64) {
    let Outer { first, second } = outer;
    sum.x += first * (second.x * weight);
    sum.y += first * (second.y * weight);
    sum.z += first * (second.z * weight);
}

/// A matrix's rows, for the dense solve.
fn rows_of(m: Matrix3) -> Vec<Vec<f64>> {
    vec![vec![m.x.x, m.y.x, m.z.x], vec![m.x.y, m.y.y, m.z.y], vec![m.x.z, m.y.z, m.z.z]]
}

/// A column of a dense 3 x 3 solution as a displacement.
fn column_of(m: &DenseMatrix, column: usize) -> Option<Vec3> {
    let at = |row: usize| m.get(Place { row, column });
    Some(Vec3 { x: at(0)?, y: at(1)?, z: at(2)? })
}

/// The screw the normals of `tris` show: a surface carried into itself by a screw motion has every normal square to
/// that motion's velocity, `a x (x - p) + h a`, and that is linear in the normals' lines - (n, x x n) - so the axis
/// and the rise come from the least eigenvector: the least of `a . (S_mm - S_mn S_nn^-1 S_nm) a` over unit `a`, then
/// `c = -S_nn^-1 S_nm a`, rise `a . c` and the axis through `a x c`.
fn screw_of(g: &Grower<'_>, tris: &[usize]) -> Option<Screw> {
    let zero = Matrix3 { x: Vec3::ZERO, y: Vec3::ZERO, z: Vec3::ZERO };
    let mut by_normals = zero;
    let mut mixed = zero;
    let mut by_moments = zero;
    for &t in tris.iter().filter(|&&t| !g.sliver(t)) {
        let normal = g.normal(t);
        let weight = g.area(t);
        let moment = g.centroid(t).to_vec().cross(normal);
        add_outer(&mut by_normals, Outer { first: normal, second: normal }, weight);
        add_outer(&mut mixed, Outer { first: normal, second: moment }, weight);
        add_outer(&mut by_moments, Outer { first: moment, second: moment }, weight);
    }
    let normals = DenseMatrix::from_rows(&rows_of(by_normals))?;
    let solved = linalg::least_squares(
        Equations { matrix: &normals, sides: &DenseMatrix::from_rows(&rows_of(mixed))? },
        tol::RANK,
    )
    .ok()?;
    let carried = Matrix3 { x: column_of(&solved, 0)?, y: column_of(&solved, 1)?, z: column_of(&solved, 2)? };
    // S_mn S_nn^-1 S_nm: column j is S_mn applied to column j of the solution, S_mn the transpose of `mixed`
    let through = |v: Vec3| Vec3 { x: mixed.x.dot(v), y: mixed.y.dot(v), z: mixed.z.dot(v) };
    let reduced = Matrix3 {
        x: by_moments.x - through(carried.x),
        y: by_moments.y - through(carried.y),
        z: by_moments.z - through(carried.z),
    };
    let axis = linalg::symmetric_eigen(reduced).ok()?.vectors.smallest;
    let c = -carried.apply(axis.get());
    let rise = axis.get().dot(c);
    if TAU * rise.abs() <= TURNS_APART * g.tol.distance {
        return None;
    }
    let reference = across(axis).x;
    Some(Screw { on: Point3::from_vec(axis.get().cross(c)), axis, reference, rise })
}

/// The coil the triangles `tris` lie on as nearly as it can be fitted, or `None` where their normals show no screw.
fn coil_about(g: &Grower<'_>, tris: &[usize]) -> Option<Surface> {
    let screw = screw_of(g, tris)?;
    let points = g.corners_of(tris);
    let count = real(points.len());
    // the first coil: the wire's middle at the corners' mean distance from the axis, its height from the corners'
    // heights less the rise, averaged round the turn, and the wire the corners' mean distance from that
    let pitch = TAU * screw.rise;
    let frame = across(screw.axis);
    let mut far = 0.0;
    let mut sum_cos = 0.0;
    let mut sum_sin = 0.0;
    for point in &points {
        let from_axis = *point - screw.on;
        let off_axis = radial(from_axis, screw.axis);
        far += off_axis.length() / count;
        let height = from_axis.dot(screw.axis.get()) - screw.rise * frame.angle(off_axis);
        let (sin, cos) = (TAU * height / pitch).sin_cos();
        sum_cos += cos;
        sum_sin += sin;
    }
    let lift = sum_sin.atan2(sum_cos) * pitch / TAU;
    let first = Coil { screw, radius: far, lift, wire: 0.0 };
    let reach: Vec<f64> = points.iter().map(|point| first.at(*point).out.length()).collect();
    let wire = reach.iter().sum::<f64>() / count;
    let spread = rms(reach.iter().map(|each| each - wire));
    if spread > ROUND_WIRE * wire {
        return None;
    }
    let miss = CoilMiss { screw };
    let mut q = vec![0.0, 0.0, 0.0, 0.0, screw.rise, far, lift, wire];
    let run =
        Run { steps: COIL_STEPS, most: COIL_CORNERS, give_up: GiveUp::Never, enough: g.tol.distance / COIL_TIGHTER };
    refine(&mut q, &points, &miss, &run);
    let coil = miss.make(&q)?;
    (coil.radius > coil.wire && coil.wire > 0.0).then_some(Surface::Coil(coil))
}

/// How far a point lies off a coil of numbers (axis tilted along the two directions across it, the axis moved along
/// them, rise, radius, lift, wire) about a first screw, the derivatives by central differences.
struct CoilMiss {
    screw: Screw,
}

const COIL_TILT_X: usize = 0;
const COIL_TILT_Y: usize = 1;
const COIL_SHIFT_X: usize = 2;
const COIL_SHIFT_Y: usize = 3;
const COIL_RISE: usize = 4;
const COIL_RADIUS: usize = 5;
const COIL_LIFT: usize = 6;
const COIL_WIRE: usize = 7;
const COIL_NUMBERS: usize = 8;

impl CoilMiss {
    fn make(&self, q: &[f64]) -> Option<Coil> {
        let frame = across(self.screw.axis);
        let x = frame.x.get();
        let y = frame.y.get();
        let axis = (self.screw.axis.get() + x * q[COIL_TILT_X] + y * q[COIL_TILT_Y]).unit()?;
        let reference =
            (self.screw.reference.get() - axis.get() * axis.get().dot(self.screw.reference.get())).unit()?;
        let on = self.screw.on + x * q[COIL_SHIFT_X] + y * q[COIL_SHIFT_Y];
        Some(Coil {
            screw: Screw { on, axis, reference, rise: q[COIL_RISE] },
            radius: q[COIL_RADIUS],
            lift: q[COIL_LIFT],
            wire: q[COIL_WIRE],
        })
    }

    fn off(&self, q: &[f64], v: Point3) -> f64 {
        self.make(q).map_or(0.0, |coil| coil.at(v).off)
    }
}

impl Miss for CoilMiss {
    fn unknowns(&self) -> usize {
        COIL_NUMBERS
    }

    fn at(&self, q: &[f64], v: Point3, slope: &mut [f64]) -> f64 {
        let mut moved = q.to_vec();
        for (k, out) in slope.iter_mut().enumerate() {
            let step = COIL_DIFFERENCE * (1.0 + q[k].abs());
            moved[k] = q[k] + step;
            let up = self.off(&moved, v);
            moved[k] = q[k] - step;
            let down = self.off(&moved, v);
            moved[k] = q[k];
            *out = (up - down) / (2.0 * step);
        }
        self.off(q, v)
    }
}
