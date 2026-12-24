//! Regions that turn about an axis: joined about the axes the cylinders found give ([`coaxial`]), and screwed along
//! them ([`helical`]): a thread's flank, an auger's flight.

use core::f64::consts::{PI, TAU};
use std::collections::{HashSet, VecDeque};

use qymcad_math::{Angle, AxisLine, Plane, Point3, Unit3, fit};

use crate::Stopped;
use crate::geometry::{AxisPair, across, profile, radial, same_axis};
use crate::grower::Grower;
use crate::joins::{MERGE_FROM, neighbours};
use crate::partition::{Merge, Partition};
use crate::refine::{GiveUp, Miss, Run, refine};
use crate::surface::{Helix, RoundHelix, Screw, Surface};
use qymcad_value::real;

/// Two axes lie on one line when a point of one is within this many distance tolerances of the other.
const AXIS_APART: f64 = 10.0;

/// The angle the corners span must spread by more than this, squared radians per corner, to show a screw; along a
/// hair of it any rise fits.
const NO_TURN_SPREAD: f64 = 1e-6;

/// A profile normal's part along the axis under this is a cylinder's: its turns do not rise.
const NO_AXIAL: f64 = 1e-9;

/// A HELIX WHOSE TURNS LIE ON ONE ANOTHER IS A CYLINDER: its turns stand `2 pi x axial x rise` apart across it, and a
/// loft's wall came as one with axial 9e-9 and a rise of 354 - turns 2e-5 mm apart. The turns must stand this many
/// distance tolerances apart.
const TURNS_APART: f64 = 10.0;

/// A round helix is refined on at most 600 corners in 20 steps, to a tenth of the distance tolerance.
const ROUND_STEPS: u32 = 20;
const ROUND_CORNERS: usize = 600;
const ROUND_TIGHTER: f64 = 10.0;

/// A round helix is fitted to six corners at the least: four numbers and room to judge them.
const ROUND_FROM: usize = 6;

/// A helix is fitted to four corners at the least.
const HELIX_FROM: usize = 4;

/// A normal's part along the axis, summed and squared, under this shows no rise.
const NO_ALONG: f64 = 1e-12;

/// A region too small to show a helix of its own lets a family's flood through.
const TOO_SMALL_FOR_A_HELIX: usize = 2;

/// The axes of the cylinders found, one per line, the widest cylinder's first.
fn cylinder_axes(g: &Grower<'_>, part: &Partition) -> Vec<AxisLine> {
    let mut cylinders: Vec<usize> = part
        .ids()
        .filter(|&r| part.size(r) >= MERGE_FROM && matches!(part.surface(r), Some(Surface::Cylinder { .. })))
        .collect();
    cylinders.sort_by_key(|&r| core::cmp::Reverse(part.size(r)));
    let apart = AXIS_APART * g.tol.distance;
    let mut known_axes: Vec<AxisLine> = Vec::new();
    for r in cylinders {
        let Some(axis) = part.surface(r).and_then(Surface::axis) else { continue };
        if !known_axes.iter().any(|known| same_axis(AxisPair { first: *known, other: axis }, apart)) {
            known_axes.push(axis);
        }
    }
    known_axes
}

/// Whether region `r` is a cylinder large enough on `axis`.
fn on_axis(g: &Grower<'_>, part: &Partition, r: usize, axis: AxisLine) -> bool {
    part.size(r) >= MERGE_FROM
        && matches!(part.surface(r), Some(Surface::Cylinder { .. }))
        && part
            .surface(r)
            .and_then(Surface::axis)
            .is_some_and(|own| same_axis(AxisPair { first: axis, other: own }, AXIS_APART * g.tol.distance))
}

/// The regions flooded from the cylinders on `axis` through the regions beside them - across any edge, a sharp one
/// too - that `belongs` takes.
fn axis_family(
    g: &Grower<'_>,
    part: &Partition,
    axis: AxisLine,
    belongs: &dyn Fn(&[usize]) -> bool,
) -> Result<HashSet<usize>, Stopped> {
    let mut family: HashSet<usize> = part.ids().filter(|&r| on_axis(g, part, r, axis)).collect();
    let mut looked: HashSet<usize> = family.clone();
    let mut queue: VecDeque<usize> = family.iter().copied().collect();
    while let Some(r) = queue.pop_front() {
        let mut next: Vec<usize> = Vec::new();
        for &t in part.tris(r) {
            for other in g.around(t).filter_map(|u| part.owner(u)) {
                if looked.insert(other) {
                    next.push(other);
                }
            }
        }
        for other in next {
            g.heard()?;
            if belongs(part.tris(other)) {
                family.insert(other);
                queue.push_back(other);
            }
        }
    }
    Ok(family)
}

/// The members of a family, the widest first.
fn widest_first(part: &Partition, family: &HashSet<usize>, least: usize) -> Vec<usize> {
    let mut order: Vec<usize> = family.iter().copied().filter(|&r| part.size(r) > least).collect();
    order.sort_by(|first, second| part.size(*second).cmp(&part.size(*first)).then(first.cmp(second)));
    order
}

/// THE AXIS A SURFACE OF REVOLUTION SHARES WITH ITS NEIGHBOURS.
///
/// A band a few triangles wide - the flank of a thread drawn as rings - does not show its own axis: its normals
/// barely part along it, and a sphere through its two edges fits its corners as closely as the true cone does (two
/// coaxial circles always lie on one sphere). Measured on a ring thread, ten rings and 43 faces: every crest and root
/// came as one cylinder, and every flank came apart into 117 - 169 regions. So the axes of the cylinders found are
/// taken as axes the regions around them may turn about: neighbours whose corners, seen as (height along the axis,
/// distance from it), lie on one straight line join as a cone - or a cylinder, or a plane - about that axis. A sphere
/// or a torus about the axis lies on no straight line and stays as it is.
///
/// THE FAMILY OF THE AXIS is flooded from its cylinders: measured on a screw of 386 924 triangles, trying every region
/// against its neighbours for each of the axes took the split from 10.7 s to 808 s; the family of a thread's axis is
/// the thread.
pub(crate) fn coaxial(g: &Grower<'_>, part: &mut Partition) -> Result<(), Stopped> {
    for axis in cylinder_axes(g, part) {
        g.heard()?;
        let family = axis_family(g, part, axis, &|tris| straight_about(g, tris, axis).is_some())?;
        // A MEMBER BENT BY ITS OWN FIT TAKES THE STRAIGHT SURFACE IT LIES ON: a chamfer of 0.5 at 45 deg on a washer's
        // rim came in as a sphere of 13.79, and across its sharp edges nothing joined it to be refitted
        for &r in &family {
            g.heard()?;
            if matches!(part.surface(r), Some(Surface::Sphere { .. } | Surface::Torus { .. }))
                && let Some(straight) = straight_about(g, part.tris(r), axis)
            {
                part.set_surface(r, Some(straight));
            }
        }
        // neighbours across an edge that is not sharp join, the widest first: at once where the one lies on the
        // other's surface already, and otherwise where their union lies on one straight line
        loop {
            let mut joined = false;
            for a in widest_first(part, &family, 0) {
                while part.size(a) > 0 {
                    g.heard()?;
                    let near = neighbours(g, part, a, &|b| family.contains(&b));
                    let took = near
                        .into_iter()
                        .any(|b| !g.stop.asked() && join_straight(g, part, Merge { into: a, from: b }, axis));
                    if !took {
                        break;
                    }
                    joined = true;
                }
            }
            if !joined {
                break;
            }
        }
    }
    Ok(())
}

/// Region `b` joined to `a` where it lies on `a`'s straight surface, or their union on one straight line about
/// `axis`. Whether they joined.
fn join_straight(g: &Grower<'_>, part: &mut Partition, merge: Merge, axis: AxisLine) -> bool {
    let Merge { into: a, from: b } = merge;
    let as_is = part.surface(a).filter(|s| s.is_straight_about() && g.all_fit(part.tris(b), s)).cloned();
    let surface = as_is.or_else(|| {
        let union: Vec<usize> = part.tris(a).iter().chain(part.tris(b)).copied().collect();
        straight_about(g, &union, axis)
    });
    let Some(surface) = surface else { return false };
    part.join(Merge { into: a, from: b });
    part.set_surface(a, Some(surface));
    true
}

/// Whether the corners of `tris` go more than half way round `axis`: no gap between their angles round it is as wide
/// as half a turn.
fn goes_round(g: &Grower<'_>, tris: &[usize], axis: AxisLine) -> bool {
    let frame = across(axis.direction);
    let mut angles: Vec<f64> = g.corners_of(tris).iter().map(|c| frame.angle(*c - axis.origin)).collect();
    angles.sort_by(f64::total_cmp);
    let Some(&first) = angles.first() else { return false };
    let Some(&last) = angles.last() else { return false };
    let widest = angles.windows(2).map(|w| w[1] - w[0]).fold(first + TAU - last, f64::max);
    widest < PI
}

/// The cone, cylinder or plane about `axis` the corners of `tris` lie on: their (height, distance) points on one
/// straight line - the principal direction of their scatter - each within the distance of it, and every triangle
/// lying on the surface. `None` otherwise.
pub(crate) fn straight_about(g: &Grower<'_>, tris: &[usize], axis: AxisLine) -> Option<Surface> {
    let cut = profile(&g.corners_of(tris), axis);
    if cut.len() < 3 {
        return None;
    }
    let count = real(cut.len());
    let mean_height = cut.iter().map(|corner| corner.height).sum::<f64>() / count;
    let mean_reach = cut.iter().map(|corner| corner.reach).sum::<f64>() / count;
    let mut by_height = 0.0;
    let mut mixed = 0.0;
    let mut by_reach = 0.0;
    for corner in &cut {
        let up = corner.height - mean_height;
        let out = corner.reach - mean_reach;
        by_height += up * up;
        mixed += up * out;
        by_reach += out * out;
    }
    let theta = 0.5 * (2.0 * mixed).atan2(by_height - by_reach);
    let (along_reach, along_height) = theta.sin_cos();
    let off_line =
        |height: f64, reach: f64| ((height - mean_height) * along_reach - (reach - mean_reach) * along_height).abs();
    if cut.iter().any(|corner| off_line(corner.height, corner.reach) > g.tol.distance) {
        return None;
    }
    // A SLOPE THE REGION CANNOT SHOW IS NO SLOPE: the line of a cylinder's wall came out at 1e-6 rather than zero, and
    // the wall stood as four cones opening from 1e7 mm below it; across the region's height its radius changed by a
    // thousandth of the distance tolerance
    let tallest = cut.iter().fold(0.0_f64, |most, corner| most.max((corner.height - mean_height).abs()));
    let up = axis.direction.get();
    let surface = if along_reach.abs() * tallest <= g.tol.distance * along_height.abs() {
        Surface::Cylinder { axis, radius: mean_reach }
    } else if along_height.abs() <= NO_AXIAL * along_reach.abs() {
        let normal = axis.direction;
        Surface::Plane(Plane { origin: axis.origin + up * mean_height, normal })
    } else {
        // the apex where the line meets the axis, the cone opening from it towards the corners
        let tip = mean_height - mean_reach * along_height / along_reach;
        let into = if mean_height > tip { axis.direction } else { axis.direction.reversed() };
        Surface::Cone {
            apex: axis.origin + up * tip,
            axis: into,
            half_angle: (along_reach / along_height).abs().atan(),
        }
    };
    g.all_fit(tris, &surface).then_some(surface)
}

/// THE FLANK OF A THREAD IS ONE HELIX, NOT A MOSAIC. A profile screwed about an axis is no surface of revolution, and
/// its flank came apart into tiles each within the tolerance of a small cylinder, plane or sphere: measured on an
/// M10 x 1.5 along 6 mm, 1 737 regions and 2 340 faces. So the axes of the cylinders found are taken again, and the
/// regions around them that lie on a helix about one are joined across edges that are not sharp while their union
/// lies on one helix.
///
/// A THREAD'S AXIS IS SEEN ROUND: its crest or root goes all round it. An organic mesh's small cylinders give axes by
/// the thousand - 8 003 on a 225 154-triangle one, and trying each took its split from 9.3 s to 21.3 s.
pub(crate) fn helical(g: &Grower<'_>, part: &mut Partition) -> Result<(), Stopped> {
    // an organic mesh gives axes by the thousand and regions by the tens of thousands: asked at every axis
    let mut round: Vec<AxisLine> = Vec::new();
    for axis in cylinder_axes(g, part) {
        g.heard()?;
        if part.ids().any(|r| on_axis(g, part, r, axis) && goes_round(g, part.tris(r), axis)) {
            round.push(axis);
        }
    }
    for axis in round {
        let belongs = |tris: &[usize]| {
            tris.len() <= TOO_SMALL_FOR_A_HELIX
                || straight_about(g, tris, axis).is_some()
                || helix_about(g, tris, axis, None).is_some()
        };
        let family = axis_family(g, part, axis, &belongs)?;
        // the joins are made on a copy; a helix that turns far enough is taken back
        let mut work = part.clone();
        join_helical(g, &mut work, &family, axis)?;
        // A SCREW IS SEEN BY TURNING: a helix is taken where it goes a whole turn round its axis at the least. A smooth
        // loft's tiles lie on helices too, about the axes of small cylinders among them: 32 such helices, each spanning
        // 0.03 - 0.13 rad. A thread's flank spans all its turns - 25 rad along 6 mm of an M10 x 1.5.
        for r in work.ids() {
            g.heard()?;
            let Some(surface) = work.surface(r).filter(|s| matches!(s, Surface::Helix(_) | Surface::RoundHelix(_)))
            else {
                continue;
            };
            let turns: Vec<f64> =
                g.corners_of(work.tris(r)).iter().filter_map(|c| surface.screw_place(*c)).map(|at| at.turn).collect();
            let low = turns.iter().copied().fold(f64::MAX, f64::min);
            let high = turns.iter().copied().fold(f64::MIN, f64::max);
            if high - low < TAU {
                continue;
            }
            part.gather(r, work.tris(r));
            part.set_surface(r, Some(surface.clone()));
        }
    }
    Ok(())
}

/// The joins of [`helical`] on the copy `work`.
fn join_helical(g: &Grower<'_>, work: &mut Partition, family: &HashSet<usize>, axis: AxisLine) -> Result<(), Stopped> {
    loop {
        let mut joined = false;
        for a in widest_first(work, family, TOO_SMALL_FOR_A_HELIX) {
            // A NEIGHBOUR TURNED DOWN GETS ITS SECOND CHANCE IN THE NEXT PASS, not after every join: tried again each
            // time - and a circle refined for each - an auger's split took 28 s, once a pass 1.8 s
            let mut tried: HashSet<usize> = HashSet::new();
            while work.size(a) > 0 {
                g.heard()?;
                let own = match work.surface(a) {
                    Some(s @ (Surface::Helix(_) | Surface::RoundHelix(_))) => Some(s.clone()),
                    Some(_) | None => helix_about(g, work.tris(a), axis, None),
                };
                let Some(own) = own else { break };
                let near = neighbours(g, work, a, &|b| family.contains(&b) && !tried.contains(&b));
                let took = near.into_iter().any(|b| {
                    if g.stop.asked() {
                        return false;
                    }
                    tried.insert(b);
                    let surface = if g.all_fit(work.tris(b), &own) {
                        Some(own.clone())
                    } else {
                        let union: Vec<usize> = work.tris(a).iter().chain(work.tris(b)).copied().collect();
                        helix_about(g, &union, axis, Some(&own))
                    };
                    let Some(surface) = surface else { return false };
                    work.join(Merge { into: a, from: b });
                    work.set_surface(a, Some(surface));
                    true
                });
                if !took {
                    break;
                }
                joined = true;
            }
        }
        if !joined {
            return Ok(());
        }
    }
}

/// A corner seen about an axis: its distance from it, its height along it, its angle round it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct AboutAxis {
    reach: f64,
    height: f64,
    turn: f64,
}

/// The helix about `axis` that every triangle of `tris` lies on, or `None`.
///
/// Its line in (r, z, t) - distance, height and angle round the axis - is fitted to the corners by total least
/// squares: `radial r + axial z - axial rise t = offset` with (`radial`, `axial`) of unit length. Each corner's angle
/// takes the whole turns that bring it onto `guide`, the helix of a part of the union - a flank runs many turns. With
/// no guide the corners are taken within half a turn of the first: the pieces tried so are a few triangles. A helix
/// whose rise the corners cannot show across their angles is a cone or a plane.
fn helix_about(g: &Grower<'_>, tris: &[usize], axis: AxisLine, guide: Option<&Surface>) -> Option<Surface> {
    let points = g.corners_of(tris);
    if points.len() < HELIX_FROM {
        return None;
    }
    let frame = across(axis.direction);
    let mut seen: Vec<AboutAxis> = points
        .iter()
        .map(|point| {
            let from_axis = *point - axis.origin;
            let out = radial(from_axis, axis.direction);
            AboutAxis { reach: out.length(), height: from_axis.dot(axis.direction.get()), turn: frame.angle(out) }
        })
        .collect();
    if let Some(guide @ (Surface::Helix(_) | Surface::RoundHelix(_))) = guide {
        for (corner, point) in seen.iter_mut().zip(&points) {
            corner.turn = guide.screw_place(*point)?.turn;
        }
    } else {
        let first = seen[0].turn;
        for corner in &mut seen {
            corner.turn = first + Angle::radians(corner.turn - first).signed().to_radians();
        }
    }
    let count = real(seen.len());
    let mean = AboutAxis {
        reach: seen.iter().map(|corner| corner.reach).sum::<f64>() / count,
        height: seen.iter().map(|corner| corner.height).sum::<f64>() / count,
        turn: seen.iter().map(|corner| corner.turn).sum::<f64>() / count,
    };
    let moments = Moments::of(&seen, mean);
    if moments.tt < count * NO_TURN_SPREAD {
        return None;
    }
    // the rise taken out, what is left of the scatter of (r, z): its least direction is the profile's normal
    let left_reach = moments.rr - moments.rt * moments.rt / moments.tt;
    let left_mixed = moments.rz - moments.rt * moments.zt / moments.tt;
    let left_height = moments.zz - moments.zt * moments.zt / moments.tt;
    let theta = 0.5 * (2.0 * left_mixed).atan2(left_reach - left_height);
    let (sin, cos) = theta.sin_cos();
    let flip = if cos < 0.0 { -1.0 } else { 1.0 };
    let radial_part = -sin * flip;
    let axial_part = cos * flip;
    let low = seen.iter().map(|corner| corner.turn).fold(f64::MAX, f64::min);
    let high = seen.iter().map(|corner| corner.turn).fold(f64::MIN, f64::max);
    if axial_part > NO_AXIAL {
        let turned = (radial_part * moments.rt + axial_part * moments.zt) / moments.tt;
        let rise = turned / axial_part;
        let shows = (rise * (high - low)).abs() > g.tol.distance;
        let apart = TAU * (axial_part * rise).abs() > TURNS_APART * g.tol.distance;
        if shows && apart {
            let screw = Screw { on: axis.origin, axis: axis.direction, reference: frame.x, rise };
            let offset = radial_part * mean.reach + axial_part * mean.height - turned * mean.turn;
            let helix = Surface::Helix(Helix { screw, radial: radial_part, axial: axial_part, offset });
            if g.all_fit(tris, &helix) {
                return Some(helix);
            }
        }
    }
    // a union grown on a straight helix stays straight: refining a circle for every neighbour turned down took an
    // auger's split from 1.8 s to 2.2 s
    if matches!(guide, Some(Surface::Helix(_))) {
        return None;
    }
    round_about(g, &Corners { tris, points: &points, seen: &seen }, axis, guide)
}

/// The second moments of corners about their mean, by reach, height and turn.
struct Moments {
    rr: f64,
    rz: f64,
    zz: f64,
    rt: f64,
    zt: f64,
    tt: f64,
}

impl Moments {
    fn of(seen: &[AboutAxis], mean: AboutAxis) -> Moments {
        let mut sum = Moments { rr: 0.0, rz: 0.0, zz: 0.0, rt: 0.0, zt: 0.0, tt: 0.0 };
        for corner in seen {
            let out = corner.reach - mean.reach;
            let up = corner.height - mean.height;
            let round = corner.turn - mean.turn;
            sum.rr += out * out;
            sum.rz += out * up;
            sum.zz += up * up;
            sum.rt += out * round;
            sum.zt += up * round;
            sum.tt += round * round;
        }
        sum
    }
}

/// The corners of a set of triangles, as points and as seen about an axis.
struct Corners<'a> {
    tris: &'a [usize],
    points: &'a [Point3],
    seen: &'a [AboutAxis],
}

/// How far a point lies off a round helix of numbers (rise, middle, height, round) about a fixed axis. The slow change
/// of the normal's length with the numbers is left out, which Gauss-Newton bears; by small steps each miss cost
/// nine, and a mesh of hearts and gears took 1.20 s to split against 0.84 s.
struct RoundMiss {
    axis: AxisLine,
    reference: Unit3,
}

const ROUND_RISE: usize = 0;
const ROUND_MIDDLE: usize = 1;
const ROUND_HEIGHT: usize = 2;
const ROUND_RADIUS: usize = 3;
const ROUND_NUMBERS: usize = 4;

impl RoundMiss {
    fn make(&self, q: &[f64]) -> RoundHelix {
        RoundHelix {
            screw: Screw {
                on: self.axis.origin,
                axis: self.axis.direction,
                reference: self.reference,
                rise: q[ROUND_RISE],
            },
            middle: q[ROUND_MIDDLE],
            height: q[ROUND_HEIGHT],
            round: q[ROUND_RADIUS],
        }
    }
}

impl Miss for RoundMiss {
    fn unknowns(&self) -> usize {
        ROUND_NUMBERS
    }

    fn at(&self, q: &[f64], v: Point3, slope: &mut [f64]) -> f64 {
        slope.fill(0.0);
        let Some(on) = self.make(q).at(v) else { return 0.0 };
        let d = v - self.axis.origin;
        let height = d.dot(self.axis.direction.get());
        let out_by = radial(d, self.axis.direction).length() - q[ROUND_MIDDLE];
        let up_by = height - q[ROUND_RISE] * on.turn - q[ROUND_HEIGHT];
        let apart = out_by.hypot(up_by).max(f64::MIN_POSITIVE);
        let scale = 1.0 / on.normal.length().max(f64::MIN_POSITIVE);
        slope[ROUND_RISE] = -up_by / apart * on.turn * scale;
        slope[ROUND_MIDDLE] = -out_by / apart * scale;
        slope[ROUND_HEIGHT] = -up_by / apart * scale;
        slope[ROUND_RADIUS] = -scale;
        on.off
    }
}

/// THE PROFILE MAY BE A CIRCLE. An auger's flight rounded by 0.8 a CAD kernel draws in five straight pieces, but the
/// mesh's corners lie on the circle through them: measured, its pieces missed every straight helix by 0.023 mm. The
/// rise is the guide's, or the one the triangles' normals show - a screwed surface's normal stands square to the
/// screw's motion, `a x (v - on) + rise a`; the corners less the rise are fitted a circle in `(r, z - rise t)`, and all
/// four numbers refined on the corners.
fn round_about(g: &Grower<'_>, corners: &Corners<'_>, axis: AxisLine, guide: Option<&Surface>) -> Option<Surface> {
    if corners.points.len() < ROUND_FROM {
        return None;
    }
    let low = corners.seen.iter().map(|corner| corner.turn).fold(f64::MAX, f64::min);
    let high = corners.seen.iter().map(|corner| corner.turn).fold(f64::MIN, f64::max);
    let up = axis.direction.get();
    let rise = match guide {
        Some(Surface::Helix(helix)) => helix.screw.rise,
        Some(Surface::RoundHelix(helix)) => helix.screw.rise,
        Some(_) | None => {
            let mut turned = 0.0;
            let mut along = 0.0;
            for &t in corners.tris.iter().filter(|&&t| !g.sliver(t)) {
                let normal = g.normal(t);
                let weight = g.area(t);
                turned += weight * normal.dot(up) * normal.dot(up.cross(g.centroid(t) - axis.origin));
                along += weight * normal.dot(up) * normal.dot(up);
            }
            if along < NO_ALONG {
                return None;
            }
            -turned / along
        }
    };
    let pitch = TAU * rise;
    if (rise * (high - low)).abs() <= g.tol.distance || pitch.abs() <= TURNS_APART * g.tol.distance {
        return None;
    }
    let first = corners.seen[0].height - rise * corners.seen[0].turn;
    let flat: Vec<Point3> = corners
        .seen
        .iter()
        .map(|corner| {
            let lifted = corner.height - rise * corner.turn;
            Point3 { x: corner.reach, y: lifted - pitch * ((lifted - first) / pitch).round(), z: 0.0 }
        })
        .collect();
    let circle = fit::circle_about(&flat, Unit3::Z)?;
    let miss = RoundMiss { axis, reference: across(axis.direction).x };
    let mut q = vec![rise, circle.centre().x, circle.centre().y, circle.radius().mm];
    let run =
        Run { steps: ROUND_STEPS, most: ROUND_CORNERS, give_up: GiveUp::Never, enough: g.tol.distance / ROUND_TIGHTER };
    refine(&mut q, corners.points, &miss, &run);
    // a circle within the pitch and inside its distance from the axis, the tolerance at the least
    let round = q[ROUND_RADIUS];
    let sound = round > g.tol.distance && 2.0 * round < (TAU * q[ROUND_RISE]).abs() && round < q[ROUND_MIDDLE];
    if !sound {
        return None;
    }
    let surface = Surface::RoundHelix(miss.make(&q));
    g.all_fit(corners.tris, &surface).then_some(surface)
}
