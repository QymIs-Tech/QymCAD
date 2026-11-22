//! Regions reshaped as a whole: smooth walls fitted by one B-spline ([`free_walls`]), regions that wind round their
//! axis cut in two ([`unwind`]), and every region made one piece ([`apart`]).

use core::f64::consts::{SQRT_2, TAU};
use std::collections::{BTreeMap, HashSet};

use qymcad_math::{Angle, Point3, Unit3, Vec3};

use crate::bspline::{Param, Samples, SurfaceSpline, Within, fit_held};
use crate::geometry::{across, ceil_count, span};
use crate::grower::Grower;
use crate::partition::Partition;
use crate::prep::{Across, chord_deflection};
use crate::surface::Surface;
use crate::tiles::{BENDS_FROM, Unfitted, is_tile, ways_of_bending};
use crate::{Stop, Stopped, heard};
use qymcad_value::real;

/// How few triangles make a wall worth its own surface.
const WALL_FROM: usize = 30;

/// How far a piece of a wall may turn from where it faces on the whole: a fitted surface lies the wall flat on the
/// plane square to its mean normal, and the fit holds a turn of 75 deg; the piece is cut short of it at 60.
const WALL_TURN: Angle = Angle::radians(core::f64::consts::FRAC_PI_3);

/// How many tiles make a mosaic of strips: a side of a smooth loft, its bend changing slowly, is seven strips of
/// cylinders of radii 56 to 61 (and a sheet of that bend 46 mm across seven too), which the ways of bending take for
/// one; a rounded bar's rim is eight tiles, kept out by the spread of its normals, not by their count.
const MOSAIC_FROM: usize = 7;

/// How far the normals of a curved tile may spread for it to be a strip, from their mean: half of 60 deg. A strip of a
/// free form turns through 10 to 20 deg of its cylinder; a rounding through its quarter turn.
const STRIP_HALF_SPREAD: Angle = Angle::radians(core::f64::consts::FRAC_PI_6);

/// A big triangle is sampled across, a point every fortieth of the piece's extent, at most 16 to a side.
const SAMPLES_ACROSS_PIECE: f64 = 40.0;
const MOST_SAMPLES_ON_A_SIDE: usize = 16;

/// The most points a wall is fitted through. Where sampling at the fortieth would give more, the step widens for the
/// whole piece, so every triangle keeps its share of points: stopping at the budget after one triangle left the
/// remaining triangles of a large piece with no interior samples, and the surface free to bow over them.
const MOST_SAMPLES: usize = 50_000;

/// Under how many triangles a piece fallen off its region is a crumb.
const CRUMB: usize = 6;

/// How far past the square a wall was fitted over a crumb's corner may lie, as a share of it: past it the surface runs
/// off wild - a crumb joined to a wall beyond it put a corner 3.9 of the wall's widths away, where the surface stood
/// 1 155 mm off.
const WALL_MARGIN: f64 = 0.02;

/// How many distance tolerances a crumb's corner may lie off a wall it joins.
const ON_WALL_WITHIN: f64 = 10.0;

/// What making a piece one wall came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wall {
    /// The piece is no mosaic: its tiles are the part's faces, and it is left alone, its parts too.
    NoMosaic,
    /// One surface holds it: it is one region now.
    Held,
    /// No one surface holds it.
    NotHeld,
}

/// A SMOOTH WALL IS ONE SURFACE, NOT A MOSAIC. Where no primitive lies on a smooth wall, the seeds grow each of them
/// over a strip of it: measured on a 178 032-triangle mesh of a smooth handle, 1 887 strips of cylinders and 1 061
/// regions of none, the body built of 54 825 faces in 530 s. So the tiles of such a wall, joined across edges that
/// are not sharp, are cut into pieces that face one way, and on each piece one B-spline surface is fitted; a piece it
/// holds, replacing two tiles or more, becomes one region on it. A piece it does not hold is halved until each part
/// holds or is too small to be worth a surface of its own.
pub(crate) fn free_walls(g: &Grower<'_>, part: &mut Partition, stop: &dyn Stop) -> Result<(), Stopped> {
    let count = g.count();
    let in_wall: Vec<bool> =
        (0..count).map(|t| !g.sliver(t) && part.owner(t).is_some_and(|r| is_tile(part, r, Unfitted::Tile))).collect();
    let mut taken = vec![false; count];
    let mut order: Vec<usize> = (0..count).filter(|&t| in_wall[t]).collect();
    order.sort_by(|&a, &b| g.area(b).total_cmp(&g.area(a)).then(a.cmp(&b)));
    let sag = chord_deflection(g.p, g.tol.sharp);
    // A FREE FORM ONE SPLINE HOLDS IS THAT SPLINE: the gathering of a mosaic into a free form leaves the kernel to fill
    // the wall from its border and a sample of points, and a wall the fit holds is known to the last pole instead.
    // Measured on a wave sheet of 60 x 60, 2 high, of 9 800 triangles: one free form, and one spline holding every
    // corner within the tolerance and the sag.
    let free: Vec<usize> = part.ids().filter(|&r| matches!(part.surface(r), Some(Surface::Free { .. }))).collect();
    for r in free {
        heard(stop)?;
        if let Some(wall) = wall_surface(g, part.tris(r), sag) {
            part.set_surface(r, Some(Surface::Spline(Box::new(wall))));
        }
    }
    for seed in order {
        if taken[seed] {
            continue;
        }
        heard(stop)?;
        let piece = grow_piece(g, seed, &in_wall, &mut taken);
        let mut work = vec![piece];
        while let Some(piece) = work.pop() {
            heard(stop)?;
            if into_wall(g, part, &piece, sag) == Wall::NotHeld && piece.len() >= 2 * WALL_FROM {
                for half in halves(g, &piece) {
                    work.extend(g.components(&half, &|t, u| !g.sharp(Across { here: t, there: u })));
                }
            }
        }
    }
    Ok(())
}

/// PIECES OF A WALL THAT FACE ONE WAY, grown from `seed` over sides that are not sharp, among the triangles `within`
/// and not `taken` yet, while each faces within [`WALL_TURN`] of the mean so far. Taken whole instead, a smooth
/// handle's walls fitted as they stood, and the faces of the cylinders beside them came out of the mending with copies
/// of their edges that nothing else shared: 33 sides left for the sewing, and the body refused.
fn grow_piece(g: &Grower<'_>, seed: usize, within: &[bool], taken: &mut [bool]) -> Vec<usize> {
    let least = WALL_TURN.cos();
    let mut piece = vec![seed];
    taken[seed] = true;
    let mut sum = g.normal(seed) * g.area(seed);
    let mut at = 0;
    while at < piece.len() {
        let t = piece[at];
        at += 1;
        for u in g.around(t) {
            if taken[u] || !within[u] || g.sharp(Across { here: t, there: u }) {
                continue;
            }
            let mean = sum.unit().map_or(g.normal(seed), Unit3::get);
            if g.normal(u).dot(mean) < least {
                continue;
            }
            taken[u] = true;
            sum += g.normal(u) * g.area(u);
            piece.push(u);
        }
    }
    piece
}

/// `piece` made one region on one fitted wall, where it is a mosaic of two tiles or more and one surface holds it.
/// Halved, parts of a piece that is no mosaic passed for mosaics, and on a smooth handle 126 of its 264 cylinders went
/// into walls and the body was refused: such a piece is left alone.
fn into_wall(g: &Grower<'_>, part: &mut Partition, piece: &[usize], sag: f64) -> Wall {
    let tiles: HashSet<usize> = piece.iter().filter_map(|&t| part.owner(t)).collect();
    if piece.len() < WALL_FROM || tiles.len() < 2 {
        return Wall::NoMosaic;
    }
    let bends_many_ways = ways_of_bending(tiles.iter().filter_map(|&r| part.surface(r))) >= BENDS_FROM;
    if !(bends_many_ways || a_mosaic(g, part, piece, &tiles)) {
        return Wall::NoMosaic;
    }
    let Some(surface) = wall_surface(g, piece, sag) else { return Wall::NotHeld };
    part.add(piece, Some(Surface::Spline(Box::new(surface))));
    Wall::Held
}

/// A MOSAIC OF STRIPS, however alike they bend: [`MOSAIC_FROM`] tiles or more, half the piece or more on curved tiles
/// each turning through a narrow arc. A free form whose bend changes slowly is cut into strips of cylinders of radii within a
/// quarter of each other, which the ways of bending take for a rounding - measured on a smooth handle, 81 004
/// triangles of walls were left as strips so. A rounding's tiles each turn through a wide arc: a rounded bar's rim is
/// eight such tiles and no mosaic.
fn a_mosaic(g: &Grower<'_>, part: &Partition, piece: &[usize], tiles: &HashSet<usize>) -> bool {
    if tiles.len() < MOSAIC_FROM {
        return false;
    }
    let least = STRIP_HALF_SPREAD.cos();
    let strip = |r: usize| {
        let curved = matches!(
            part.surface(r),
            Some(Surface::Cylinder { .. } | Surface::Cone { .. } | Surface::Sphere { .. } | Surface::Torus { .. })
        );
        curved
            && g.mean_normal(part.tris(r))
                .is_some_and(|mean| part.tris(r).iter().all(|&t| g.normal(t).dot(mean.get()) >= least))
    };
    let strips: HashSet<usize> = tiles.iter().copied().filter(|&r| strip(r)).collect();
    2 * piece.iter().filter(|&&t| part.owner(t).is_some_and(|r| strips.contains(&r))).count() >= piece.len()
}

/// THE ONE B-SPLINE SURFACE holding `piece`: through the corners of its triangles within the tolerance and the mesh's
/// sag `sag`, and through points across them within twice the sag - a big flat triangle has corners only at its ends,
/// and a surface through the corners alone bulged between them (measured on a cube with a dent in its top, 37 mm^3 of
/// a flat face gone; held at the middles too, 69 mm^3 by bowing between them).
pub(crate) fn wall_surface(g: &Grower<'_>, piece: &[usize], sag: f64) -> Option<SurfaceSpline> {
    let mut at: BTreeMap<usize, Vec3> = BTreeMap::new();
    for &t in piece {
        for &corner in &g.p.triangles[t] {
            *at.entry(corner).or_insert(Vec3::ZERO) += g.normal(t) * g.area(t);
        }
    }
    let mut points: Vec<Point3> = at.keys().map(|&corner| g.p.points[corner]).collect();
    let mut normals: Vec<Unit3> = at.values().map(|sum| sum.unit().unwrap_or(Unit3::Z)).collect();
    let firm = points.len();
    let extent = span(&points);
    let mut step = (extent / SAMPLES_ACROSS_PIECE).max(f64::MIN_POSITIVE);
    let sides_of = |t: usize, step: f64| {
        let first = g.corners(t)[0];
        let second = g.corners(t)[1];
        let third = g.corners(t)[2];
        let longest = first.distance(second).max(second.distance(third)).max(third.distance(first));
        ceil_count(longest / step).clamp(1, MOST_SAMPLES_ON_A_SIDE)
    };
    let samples = |sides: usize| if sides == 1 { 1 } else { (sides + 1) * (sides + 2) / 2 - 3 };
    loop {
        let total: usize = piece.iter().map(|&t| samples(sides_of(t, step))).sum();
        if total + firm <= MOST_SAMPLES || piece.iter().all(|&t| sides_of(t, step) == 1) {
            break;
        }
        step *= (real(total + firm) / real(MOST_SAMPLES)).sqrt().max(SQRT_2);
    }
    for &t in piece {
        let sides = sides_of(t, step);
        let first = g.corners(t)[0];
        let along = g.corners(t)[1] - first;
        let across_side = g.corners(t)[2] - first;
        let normal = g.p.normals[t];
        if sides == 1 {
            points.push(g.centroid(t));
            normals.push(normal);
            continue;
        }
        for row in 0..=sides {
            for column in 0..=(sides - row) {
                if row + column == 0 || row == sides || column == sides {
                    continue; // the corners are in already
                }
                let share = |steps: usize| real(steps) / real(sides);
                points.push(first + along * share(row) + across_side * share(column));
                normals.push(normal);
            }
        }
    }
    let distance = g.tol.distance;
    let within = Within { firm: distance + sag, loose: distance + 2.0 * sag };
    fit_held(&Samples { points: &points, normals: &normals, firm }, within)
}

/// `piece` cut in two across its longest extent, laid flat on the plane square to its mean normal: the triangles whose
/// middles fall below the median go one way, the rest the other.
fn halves(g: &Grower<'_>, piece: &[usize]) -> [Vec<usize>; 2] {
    let frame = across(g.mean_normal(piece).unwrap_or(Unit3::Z));
    let along_x: Vec<f64> = piece.iter().map(|&t| g.centroid(t).to_vec().dot(frame.x.get())).collect();
    let along_y: Vec<f64> = piece.iter().map(|&t| g.centroid(t).to_vec().dot(frame.y.get())).collect();
    let extent = |values: &[f64]| {
        values.iter().copied().fold(f64::MIN, f64::max) - values.iter().copied().fold(f64::MAX, f64::min)
    };
    let keys = if extent(&along_x) >= extent(&along_y) { along_x } else { along_y };
    let mut sorted = keys.clone();
    let middle = sorted.len() / 2;
    let median = *sorted.select_nth_unstable_by(middle, f64::total_cmp).1;
    let mut low = Vec::new();
    let mut high = Vec::new();
    for (&t, key) in piece.iter().zip(&keys) {
        if *key < median {
            low.push(t);
        } else {
            high.push(t);
        }
    }
    [low, high]
}

/// A FACE MAY NOT WIND ROUND ITS AXIS. The crest of a thread is its cylinder less a groove wound round it, and a face
/// bounded so is beyond the kernel: measured on an M10 x 1.5 along 6 mm of a rod of 12, the face built on the crest's
/// cylinder took 101 of its 212 mm^2. So a region on a surface turned about an axis, one of whose loops follows the
/// axis round a turn more than it ends up turned, is cut by the plane through the axis into its two halves, and each
/// piece of a half is a region of its own on the same surface: no loop within half a turn can wind.
pub(crate) fn unwind(g: &Grower<'_>, part: &mut Partition, stop: &dyn Stop) -> Result<(), Stopped> {
    let ids: Vec<usize> = part.ids().collect();
    for r in ids {
        heard(stop)?;
        let Some(axis) = part.surface(r).and_then(Surface::axis) else { continue };
        let frame = across(axis.direction);
        let angle = |p: Point3| frame.angle(p - axis.origin);
        if !winds(g, part, r, &angle) {
            continue;
        }
        let tris = part.tris(r).to_vec();
        let side = |t: usize| angle(g.centroid(t)) >= 0.0;
        let pieces = g.components(&tris, &|t, u| side(t) == side(u));
        let surface = part.surface(r).cloned();
        for piece in pieces.iter().skip(1) {
            part.add(piece, surface.clone());
        }
    }
    Ok(())
}

/// Whether a loop of region `r`'s border follows its axis round by a turn more than it ends up turned.
fn winds(g: &Grower<'_>, part: &Partition, r: usize, angle: &dyn Fn(Point3) -> f64) -> bool {
    // the region's border, each side from the corner it leaves to the one it reaches
    let mut ahead: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &t in part.tris(r) {
        let corners = g.p.triangles[t];
        for (k, across_side) in g.p.neighbours[t].iter().enumerate() {
            if across_side.is_none_or(|u| part.owner(u) != Some(r)) {
                ahead.entry(corners[k]).or_default().push(corners[(k + 1) % 3]);
            }
        }
    }
    let starts: Vec<usize> = ahead.keys().copied().collect();
    for start in starts {
        while ahead.get(&start).is_some_and(|next| !next.is_empty()) {
            let mut here = start;
            let mut turned = 0.0_f64;
            let mut low = 0.0_f64;
            let mut high = 0.0_f64;
            let mut before = angle(g.p.points[start]);
            while let Some(next) = ahead.get_mut(&here).and_then(Vec::pop) {
                let now = angle(g.p.points[next]);
                turned += Angle::radians(now - before).signed().to_radians();
                low = low.min(turned);
                high = high.max(turned);
                before = now;
                here = next;
                if here == start {
                    break;
                }
            }
            if high - low > turned.abs() + TAU {
                return true;
            }
        }
    }
    false
}

/// EVERY REGION IN ONE PIECE: a region whose triangles fall apart - the pieces of one cylinder joined across a slot,
/// the parts of a wall on either side of a hole - becomes one region per piece, each on the same surface. A face has
/// one outer loop, and one built on the loops of several pieces was refused.
///
/// A CRUMB FALLEN OFF - under [`CRUMB`] triangles, not its region's largest piece or closed round by one piece - joins
/// the piece beside it that shares most of its sides, where that one's surface holds its corners: standing alone, 84
/// such bits of cylinders of a handle made no face and went back as 468 triangles of mesh.
pub(crate) fn apart(g: &Grower<'_>, part: &Partition, stop: &dyn Stop) -> Result<Partition, Stopped> {
    let mut out = Partition::new(g.count());
    let mut largest: HashSet<usize> = HashSet::new();
    for r in part.ids() {
        heard(stop)?;
        let pieces = g.components(part.tris(r), &|_, _| true);
        let made: Vec<usize> = pieces.iter().map(|piece| out.add(piece, part.surface(r).cloned())).collect();
        if let Some(&big) = made.iter().max_by_key(|&&k| out.size(k)) {
            largest.insert(big);
        }
    }
    let ids: Vec<usize> = out.ids().collect();
    for k in ids {
        heard(stop)?;
        if out.size(k) == 0 || out.size(k) >= CRUMB {
            continue;
        }
        let mut sides: BTreeMap<usize, usize> = BTreeMap::new();
        for &t in out.tris(k) {
            for other in g.around(t).filter_map(|u| out.owner(u)).filter(|&o| o != k) {
                *sides.entry(other).or_default() += 1;
            }
        }
        // a whole region of a few triangles stays itself, unless one piece closes round it: a hole of a sliver in a
        // wall is a loop of no area, and the wall's face was refused
        if largest.contains(&k) && sides.len() != 1 {
            continue;
        }
        let mut by: Vec<usize> = sides.keys().copied().collect();
        by.sort_by(|first, second| sides[second].cmp(&sides[first]).then(first.cmp(second)));
        let holds = |h: usize| match out.surface(h) {
            Some(Surface::Spline(wall)) => out.tris(k).iter().all(|&t| on_wall(g, t, wall)),
            Some(s) => out.tris(k).iter().all(|&t| g.corners_on(t, s)),
            None => false,
        };
        if let Some(home) = by.into_iter().find(|&h| holds(h)) {
            let crumb = out.tris(k).to_vec();
            out.gather(home, &crumb);
        }
    }
    Ok(out.compacted())
}

/// Whether every corner of `t` lies on a fitted wall, within the square it was fitted over and near the surface.
fn on_wall(g: &Grower<'_>, t: usize, wall: &SurfaceSpline) -> bool {
    let inside = -WALL_MARGIN..=1.0 + WALL_MARGIN;
    (0..3).all(|k| {
        let corner = g.corners(t)[k];
        let at: Param = wall.param_of(corner);
        let near = wall.at(at).distance(corner) <= ON_WALL_WITHIN * g.tol.distance;
        inside.contains(&at.u) && inside.contains(&at.v) && near
    })
}
