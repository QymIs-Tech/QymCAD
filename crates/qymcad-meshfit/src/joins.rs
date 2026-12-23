//! Regions joined after they were grown: neighbours whose union lies on one surface become one ([`merge`]), and a
//! region lying wholly on a larger neighbour's surface joins it ([`absorb`]); the pieces of one smooth wall become one
//! ([`merge_walls`]).

use std::collections::HashSet;

use qymcad_math::Angle;

use crate::grower::{Grower, Sample};
use crate::partition::{Merge, Partition};
use crate::prep::Across;
use crate::surface::{Bend, Kind, Surface};
use crate::walls::{lies, narrow, wall_surface};
use crate::{Stop, Stopped, heard};

/// How few triangles a region may have and still be joined. Measured on a 225 154-triangle organic mesh: most of its
/// 28 000 regions are of three to five, none of them lies on a torus or a cone with a neighbour, and trying them all
/// took the joins to 95 s; a band of a torus from a print program is some forty.
pub(crate) const MERGE_FROM: usize = 8;

/// Two surfaces bend alike when their radii are within this factor: the radii of two bands of one torus - a
/// cylinder's and a sphere's - differ by a hundredth, of an organic mesh's neighbours by anything.
const ALIKE_WITHIN: f64 = 1.25;

/// How far the normals of a region on a primitive may spread, from their mean, for a wall beside it to take it in: a
/// strip of a wall turns through 10 to 20 deg of its cylinder, and a rounding that turns farther is a face of its own.
const STRIP_OF_WALL: Angle = Angle::radians(core::f64::consts::PI / 18.0);

/// Two regions' surfaces, either missing, compared by [`alike`].
#[derive(Clone, Copy)]
struct SurfacePair<'a> {
    first: Option<&'a Surface>,
    second: Option<&'a Surface>,
}

/// Whether two surfaces bend alike. A cone bends along its length, so it is always tried; so is a surface that does
/// not bend by a radius.
fn alike(pair: SurfacePair<'_>) -> bool {
    let SurfacePair { first, second } = pair;
    let radius = |s: Option<&Surface>| match s.and_then(Surface::bend) {
        Some(Bend::Radius(r)) => Some(r),
        Some(Bend::Slope(_)) | None => None,
    };
    match (radius(first), radius(second)) {
        (Some(x), Some(y)) => x.max(y) <= ALIKE_WITHIN * x.min(y),
        (Some(_) | None, _) => true,
    }
}

/// Whether region `r` is a curved region large enough to be joined.
fn curved(part: &Partition, r: usize) -> bool {
    let bends = |s: &Surface| {
        matches!(s, Surface::Cylinder { .. } | Surface::Sphere { .. } | Surface::Cone { .. } | Surface::Torus { .. })
    };
    part.size(r) >= MERGE_FROM && part.surface(r).is_some_and(bends)
}

/// REGIONS THAT LIE ON ONE SURFACE TOGETHER BECOME ONE.
///
/// A seed sees a few rings around it, and on a torus that is a narrow band: measured on a torus of radii 20 and 5, the
/// seeds grew bands of cylinders (radius 5.003) and spheres (5.078) and not one torus - the tube's centre points of
/// one band lie on too short an arc to fit a circle to. Two neighbouring bands span twice the arc. So curved
/// neighbours are joined while their union fits one surface - the kind of either, a cone or a torus - with every
/// triangle on it; the widest regions are joined first.
///
/// A JOIN IS TRIED ONLY WHERE IT CAN BE TRUE. On a 225 154-triangle organic mesh of 28 000 regions the joins took
/// 186 s when every pair was tried in every pass; after the first pass only a pair of which one side has changed can
/// join.
pub(crate) fn merge(g: &Grower<'_>, part: &mut Partition, stop: &dyn Stop) -> Result<(), Stopped> {
    let mut changed: Option<HashSet<usize>> = None;
    loop {
        let mut now: HashSet<usize> = HashSet::new();
        let mut order: Vec<usize> = part.ids().filter(|&r| curved(part, r)).collect();
        order.sort_by_key(|&r| core::cmp::Reverse(part.size(r)));
        for a in order {
            heard(stop)?;
            let mut tried: HashSet<usize> = HashSet::new();
            // the region keeps taking neighbours while one fits, so a torus grows band by band in one pass
            while curved(part, a) {
                let fresh = |b: usize| changed.as_ref().is_none_or(|c| c.contains(&a) || c.contains(&b));
                let near = neighbours(g, part, a, &|b| {
                    fresh(b)
                        && !tried.contains(&b)
                        && curved(part, b)
                        && alike(SurfacePair { first: part.surface(a), second: part.surface(b) })
                });
                let Some(joined) = g.first(&near, |&b| one_surface(g, part, Merge { into: a, from: b })) else { break };
                let from = near[joined.at];
                tried.extend(&near[..joined.at]);
                part.join(Merge { into: a, from });
                part.set_surface(a, Some(joined.out));
                now.insert(a);
            }
        }
        if now.is_empty() {
            return Ok(());
        }
        changed = Some(now);
    }
}

/// The one surface regions `a` and `b` lie on together: `a`'s own where `b` lies on it already (once a torus stands
/// from its first bands the rest of them do, and refitting the union for each cost 6 ms a band), else a refit of the
/// union of `a`'s kind, `b`'s kind, a cone or a torus. `None` where no one surface holds them.
fn one_surface(g: &Grower<'_>, part: &Partition, merge: Merge) -> Option<Surface> {
    let Merge { into: a, from: b } = merge;
    if let Some(own) = part.surface(a).filter(|s| part.tris(b).iter().all(|&t| g.fits(t, s))) {
        return Some(own.clone());
    }
    let union: Vec<usize> = part.tris(a).iter().chain(part.tris(b)).copied().collect();
    let mut kinds: Vec<Kind> = Vec::new();
    let own = [part.surface(a).and_then(Surface::refit_kind), part.surface(b).and_then(Surface::refit_kind)];
    for kind in own.into_iter().flatten().chain([Kind::Cone, Kind::Torus]) {
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    let sample = Sample::of(g, &union);
    kinds.into_iter().find_map(|k| g.fit_sample(&sample, k).filter(|s| union.iter().all(|&t| g.fits(t, s))))
}

/// THE PIECES OF ONE SMOOTH WALL BECOME ONE where one fitted surface holds them: a wall halved until its parts held, or
/// a strip of a cylinder beside a wall the mosaic was too small to take in. The widest walls take their neighbours
/// first, and go on while one joins. Only a wall and another wall or a strip of one ([`narrow`], within
/// [`STRIP_OF_WALL`]) are tried: a rounding turning farther stays the cylinder it is.
pub(crate) fn merge_walls(g: &Grower<'_>, part: &mut Partition, stop: &dyn Stop) -> Result<(), Stopped> {
    let mut order: Vec<usize> = part.ids().filter(|&r| part.walled(r)).collect();
    order.sort_by_key(|&r| core::cmp::Reverse(part.size(r)));
    for a in order {
        // the neighbours turned down stay so while the wall grows: what one surface does not hold it holds no better
        // with more beside it
        let mut tried: HashSet<usize> = HashSet::new();
        while part.walled(a) {
            heard(stop)?;
            let near = neighbours(g, part, a, &|b| {
                !tried.contains(&b) && (part.walled(b) || narrow(g, part.region(b), STRIP_OF_WALL))
            });
            let joined = g.first(&near, |&b| {
                let union: Vec<usize> = part.tris(a).iter().chain(part.tris(b)).copied().collect();
                wall_surface(g, &union)
            });
            let Some(joined) = joined else { break };
            tried.extend(&near[..joined.at]);
            part.join(Merge { into: a, from: near[joined.at] });
            part.set_surface(a, Some(Surface::Spline(Box::new(joined.out))));
        }
    }
    Ok(())
}

/// The regions across a side that is not sharp from region `r`, each once in the order met, that `takes` says yes to.
pub(crate) fn neighbours(g: &Grower<'_>, part: &Partition, r: usize, takes: &dyn Fn(usize) -> bool) -> Vec<usize> {
    let mut seen: HashSet<usize> = HashSet::new();
    let mut out = Vec::new();
    for &t in part.tris(r) {
        for u in g.around(t) {
            if g.sharp(Across { here: t, there: u }) {
                continue;
            }
            let Some(other) = part.owner(u) else { continue };
            if other != r && seen.insert(other) && takes(other) {
                out.push(other);
            }
        }
    }
    out
}

/// A REGION LYING WHOLLY ON A LARGER NEIGHBOUR'S SURFACE joins it, the smallest first. Measured on a torus: after the
/// joins two single triangles stood alone as planes, and on a print program's torus a strip of flat pairs along the
/// inner equator - each lying on the torus it was cut from. A plane face beside a rounding does not lie on its
/// cylinder and stays.
///
/// IT IS REPEATED UNTIL NOTHING MORE JOINS. Measured on a cone: a ring of single triangles along the base touched only
/// the cap and regions of three, which joined the cone after the singles had been looked at.
pub(crate) fn absorb(g: &Grower<'_>, part: &mut Partition, stop: &dyn Stop) -> Result<(), Stopped> {
    while absorb_once(g, part, stop)? {}
    Ok(())
}

/// One pass of [`absorb`], the smallest regions first; whether anything joined.
fn absorb_once(g: &Grower<'_>, part: &mut Partition, stop: &dyn Stop) -> Result<bool, Stopped> {
    let mut joined = false;
    let mut order: Vec<usize> = part.ids().collect();
    order.sort_by_key(|&r| part.size(r));
    for r in order {
        heard(stop)?;
        let size = part.size(r);
        if size == 0 {
            continue;
        }
        let mut near: Vec<usize> = part
            .tris(r)
            .iter()
            .flat_map(|&t| g.around(t))
            .filter_map(|u| part.owner(u))
            .filter(|&h| h != r && part.size(h) > size)
            .collect();
        near.sort_unstable();
        near.dedup();
        let holds = |h: usize| part.surface(h).is_some_and(|s| part.tris(r).iter().all(|&t| lies(g, t, s)));
        let home = near.into_iter().find(|&h| holds(h));
        if let Some(h) = home {
            part.join(Merge { into: h, from: r });
            joined = true;
        }
    }
    Ok(joined)
}
