//! A region grown from a seed over the neighbours that lie on its surface, with the surface refitted as it grows;
//! and what every phase reads of the prepared mesh through the tolerance: a corner, a normal, whether a triangle lies
//! on a surface, whether an edge is sharp, and the one flood over the triangles.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::OnceLock;

use qymcad_math::{AxisLine, Plane, Point3, Unit3, Vec3, fit};
use qymcad_threads::{ThreadBudget, map_on};

use crate::fits::{CYLINDER_REFINE_FROM, fit_cone, fit_cylinder, fit_plane, fit_sphere, fit_torus};
use crate::partition::Partition;
use crate::prep::{Across, Prepared, Shape, chord_deflection, longest_side};
use crate::refine::SHORT_REFINE_TO;
use crate::surface::{Kind, Surface};
use crate::{Stop, Stopped, Tolerance, heard, heard_at};

/// The region is refitted to the whole of itself first when it reaches this many triangles, then each time it doubles.
const FIRST_REFIT: usize = 8;

/// GROWN IN ROUNDS: after each the surface is refitted to the whole region, and every neighbour turned down gets
/// another look - it was measured against the surface of the few triangles the region then had. A short arc of a few
/// noisy corners puts a cylinder's axis off: on a cylinder of 10 with its corners moved by 0.02, a guess stood 0.18 mm
/// off its axis, stopped at 11 triangles of the wall's 90, and a sphere through both rims took the wall. Four rounds
/// let it reach the whole wall.
const GROW_ROUNDS: usize = 4;

/// The share of a region that a refit may leave behind (one in ten): the triangles that no longer lie on the better
/// surface go back to be taken by their own.
const MAY_LEAVE: usize = 10;

/// How many rings of neighbours a patch takes when two rings give too few corners for a cylinder to be refined: four
/// along a strip are nine triangles, eleven corners.
const WIDE_RINGS: usize = 4;

/// HOW MANY RINGS OF NEIGHBOURS THE WIDEST PATCH OF A CONE OR A TORUS TAKES. The axis is the line the corner normals
/// meet, and the corners of a narrow patch give lines nearly parallel: measured on a cone cut short, R10 to R4 over 20
/// as one band of 64 triangles, the patch three rings out gave an axis 4 deg off, which the refine gave up on, and a
/// sphere through both rims took the wall; six rings out gave 15 lines, the axis 2 deg off, refined onto the cone.
const ROUND_RINGS: usize = 6;

/// A triangle smaller than this, squared doubled area, has no circle through its corners: its centroid stands in.
const NO_CIRCLE: f64 = 1e-30;

/// Where [`Grower::patch`] grows from and how many rings of neighbours it takes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PatchReach {
    pub(crate) seed: usize,
    pub(crate) rings: usize,
}

/// A mesh of fewer triangles is worked on one thread: its tries last some microseconds each, less than a thread takes
/// to start.
const SPREAD_FROM: usize = 2_000;

/// How many tries [`Grower::first`] makes side by side before it looks whether one of them gave an answer.
const SIDE_BY_SIDE: usize = 8;

/// The prepared mesh read through a tolerance.
pub(crate) struct Grower<'a> {
    pub(crate) p: &'a Prepared,
    pub(crate) tol: &'a Tolerance,
    /// How far a triangle of the mesh stands off the surface it was cut from ([`chord_deflection`]).
    pub(crate) sag: f64,
    cos_sharp: f64,
    cos_angle: f64,
    /// The threads the tries are spread over; none for a mesh of under [`SPREAD_FROM`] triangles.
    threads: Option<&'a ThreadBudget>,
    /// The stop of the door, told once for good ([`crate::hearing::Told`]).
    pub(crate) stop: &'a dyn Stop,
}

/// The first of the items a try gave an answer for, by its place, and the answer.
pub(crate) struct First<Out> {
    pub(crate) at: usize,
    pub(crate) out: Out,
}

/// A region grown from a seed, and its surface.
pub(crate) struct Grown {
    pub(crate) tris: Vec<usize>,
    pub(crate) surface: Surface,
}

/// The region while it grows: its triangles in order, and the same as a set.
struct Growing {
    inside: Vec<usize>,
    member: HashSet<usize>,
}

/// What every fit of a set of triangles reads, gathered once: the distinct corners, the triangles' normals, and - only
/// when a cone or a torus asks - each corner with its normal averaged round it, as a line. A join tries up to four
/// kinds on the same union, and each gathering its own cost a set, a map and their vectors every time.
pub(crate) struct Sample<'t> {
    tris: &'t [usize],
    pub(crate) points: Vec<Point3>,
    pub(crate) normals: Vec<Unit3>,
    lines: OnceLock<Vec<AxisLine>>,
}

impl<'t> Sample<'t> {
    pub(crate) fn of(g: &Grower<'_>, tris: &'t [usize]) -> Sample<'t> {
        let normals = tris.iter().filter(|&&t| !g.sliver(t)).map(|&t| g.p.normals[t]).collect();
        Sample { tris, points: g.corners_of(tris), normals, lines: OnceLock::new() }
    }

    /// Every corner with its normal: the line a surface of revolution's axis must meet.
    pub(crate) fn lines(&self, g: &Grower<'_>) -> &[AxisLine] {
        self.lines.get_or_init(|| g.corner_lines(self.tris))
    }
}

impl<'a> Grower<'a> {
    pub(crate) fn new(
        p: &'a Prepared,
        tol: &'a Tolerance,
        threads: Option<&'a ThreadBudget>,
        stop: &'a dyn Stop,
    ) -> Result<Grower<'a>, Stopped> {
        let threads = threads.filter(|_| p.triangles.len() >= SPREAD_FROM);
        let sag = chord_deflection(p, tol.sharp, stop)?;
        Ok(Grower { p, tol, sag, cos_sharp: tol.sharp.cos(), cos_angle: tol.angle.cos(), threads, stop })
    }

    /// `Err(Stopped)` once nobody waits for the regions: asked by every phase at every region.
    pub(crate) fn heard(&self) -> Result<(), Stopped> {
        heard(self.stop)
    }

    /// Whether a try is to end at the item `place` of its loop: asked every few thousand items ([`heard_at`]). A try
    /// ended so gives nothing, or what it has, and the phase that asked for it hears the stop next ([`Grower::heard`]).
    pub(crate) fn ends_at(&self, place: usize) -> bool {
        heard_at(self.stop, place).is_err()
    }

    /// Whether `holds` says yes to every one of `tris`; no when the try is to end.
    pub(crate) fn all_of(&self, tris: &[usize], holds: impl Fn(usize) -> bool) -> bool {
        tris.iter().enumerate().all(|(place, &t)| !self.ends_at(place) && holds(t))
    }

    /// Whether every one of `tris` lies on `s` ([`Grower::fits`]); no when the try is to end.
    pub(crate) fn all_fit(&self, tris: &[usize], s: &Surface) -> bool {
        self.all_of(tris, |t| self.fits(t, s))
    }

    /// `tried` of every one of `items`, side by side on the threads there are, in the order of the items: for tries
    /// that only read the regions, so what is found is the same on any number of threads. None is begun once a stop
    /// was told, and a try a stop ended early is no answer: the whole of them is then `Err(Stopped)`.
    pub(crate) fn each<In: Sync, Out: Send>(
        &self,
        items: &[In],
        tried: impl Fn(&In) -> Out + Sync,
    ) -> Result<Vec<Out>, Stopped> {
        let came: Vec<Option<Out>> = map_on(self.threads, items, 1, |item| (!self.stop.asked()).then(|| tried(item)));
        self.heard()?;
        came.into_iter().collect::<Option<_>>().ok_or(Stopped)
    }

    /// The first of `items`, in their order, that `tried` answers for: [`SIDE_BY_SIDE`] tried at once where there are
    /// threads, one by one on one, and none tried after a run of them that holds an answer.
    pub(crate) fn first<In: Sync, Out: Send>(
        &self,
        items: &[In],
        tried: impl Fn(&In) -> Option<Out> + Sync,
    ) -> Result<Option<First<Out>>, Stopped> {
        let run = if self.threads.is_some() { SIDE_BY_SIDE } else { 1 };
        for (place, run_of) in items.chunks(run).enumerate() {
            let mut came = self.each(run_of, &tried)?.into_iter().enumerate();
            if let Some(first) = came.find_map(|(k, out)| Some(First { at: place * run + k, out: out? })) {
                return Ok(Some(first));
            }
        }
        Ok(None)
    }

    /// The number of triangles.
    pub(crate) fn count(&self) -> usize {
        self.p.triangles.len()
    }

    pub(crate) fn corners(&self, t: usize) -> [Point3; 3] {
        self.p.corners(t)
    }

    pub(crate) fn centroid(&self, t: usize) -> Point3 {
        self.p.centroid(t)
    }

    pub(crate) fn normal(&self, t: usize) -> Vec3 {
        self.p.normals[t].get()
    }

    pub(crate) fn area(&self, t: usize) -> f64 {
        self.p.area(t)
    }

    pub(crate) fn sliver(&self, t: usize) -> bool {
        self.p.shapes[t] == Shape::Sliver
    }

    /// The triangles across the sides of `t`.
    pub(crate) fn around(&self, t: usize) -> impl Iterator<Item = usize> + '_ {
        self.p.around(t)
    }

    /// Whether the edge between `t` and `u` is sharper than the threshold. A sliver's normal means nothing, so an
    /// edge of a sliver is never taken for sharp.
    pub(crate) fn sharp(&self, across: Across) -> bool {
        let Across { here: t, there: u } = across;
        !self.sliver(t) && !self.sliver(u) && self.normal(t).dot(self.normal(u)) < self.cos_sharp
    }

    /// Whether every corner of `t` lies within the distance of `s`.
    pub(crate) fn corners_on(&self, t: usize, s: &Surface) -> bool {
        self.corners(t).iter().all(|c| s.distance(*c) <= self.tol.distance)
    }

    /// Whether triangle `t` is wide enough for its normal to mean something: corners moved within the distance
    /// tolerance turn it by up to `atan(2 x tolerance / h)`, `h` its least height, and that stays within the angle
    /// tolerance.
    pub(crate) fn normal_trusted(&self, t: usize) -> bool {
        let first = self.corners(t)[0];
        let second = self.corners(t)[1];
        let third = self.corners(t)[2];
        let least_height =
            (second - first).cross(third - first).length() / longest_side(self.corners(t)).max(f64::MIN_POSITIVE);
        least_height * (self.tol.angle.sin() / self.tol.angle.cos()) >= 2.0 * self.tol.distance
    }

    /// Whether triangle `t` lies on `s`: its corners within the distance, its normal within the angle of the
    /// surface's normal (either way round: a hole's wall faces its axis).
    ///
    /// THE NORMAL IS COMPARED AT THE CENTRE OF THE CIRCLE THROUGH THE CORNERS, not at the centroid. A triangle with its
    /// corners on a sphere has a normal through the sphere's centre only at that point; at the centroid of a skewed
    /// one they part by degrees, and the corner spheres of a rounded bar came apart into single triangles. ...AND AT
    /// THE CENTROID, for a long blunt triangle: the centre of its circle stands far aside, and a cylinder's normal
    /// there is another's - measured on the wall under a plane cutting a cylinder of 10 at 30 deg, strips from the foot
    /// up to the cut were 10.6 deg off at that centre and 0.6 at the centroid.
    pub(crate) fn fits(&self, t: usize, s: &Surface) -> bool {
        let agrees = |q: Point3| s.normal_at(q).is_some_and(|n| n.get().dot(self.normal(t)).abs() >= self.cos_angle);
        self.corners_on(t, s) && (self.sliver(t) || agrees(self.circumcentre(t)) || agrees(self.centroid(t)))
    }

    /// Whether the normal of triangle `t` stands within the angle of `normal`, or tells nothing
    /// ([`Grower::normal_trusted`]).
    pub(crate) fn faces(&self, t: usize, normal: Unit3) -> bool {
        !self.normal_trusted(t) || self.normal(t).dot(normal.get()) >= self.cos_angle
    }

    fn circumcentre(&self, t: usize) -> Point3 {
        let start = self.corners(t)[0];
        let to_second = self.corners(t)[1] - start;
        let to_third = self.corners(t)[2] - start;
        let n = to_second.cross(to_third);
        let squared = n.dot(n);
        if squared < NO_CIRCLE {
            return self.centroid(t);
        }
        start
            + (n.cross(to_second) * to_third.dot(to_third) + to_third.cross(n) * to_second.dot(to_second))
                * (1.0 / (2.0 * squared))
    }

    /// The seed and its neighbours `rings` out that belong to no region yet, are no slivers and are not across a sharp
    /// edge.
    pub(crate) fn patch(&self, reach: PatchReach, part: &Partition) -> Vec<usize> {
        let PatchReach { seed, rings } = reach;
        let mut out = vec![seed];
        let mut taken = HashSet::from([seed]);
        let mut ring = vec![seed];
        for _ in 0..rings {
            let mut next = Vec::new();
            for &t in &ring {
                for u in self.around(t) {
                    if part.owner(u).is_some()
                        || self.sliver(u)
                        || self.sharp(Across { here: t, there: u })
                        || !taken.insert(u)
                    {
                        continue;
                    }
                    out.push(u);
                    next.push(u);
                }
            }
            ring = next;
        }
        out
    }

    /// The surfaces of `kind` a seed may lie on, each to be grown and the widest kept.
    ///
    /// ONE GUESS FROM A PATCH AROUND THE SEED IS NOT ENOUGH. At the end of a rounding's strip the patch two rings out
    /// reaches into the corner sphere, the axis taken from those mixed normals is askew, and the cylinder died at its
    /// first step: measured on a rounded bar, the roundings came out as 4-triangle planes. The axis of a cylinder is
    /// square to both normals of any two of its triangles, so every neighbour of the seed gives an axis of its own -
    /// the one across the strip gives the true one - and each is tried.
    pub(crate) fn guesses(&self, seed: usize, kind: Kind, part: &Partition) -> Vec<Surface> {
        let mut out = Vec::new();
        match kind {
            Kind::Plane => {
                if let Some(normal) = self.normal(seed).unit() {
                    out.push(Surface::Plane(Plane { origin: self.centroid(seed), normal }));
                }
            }
            Kind::Cylinder => {
                let across = |u: usize| {
                    let axis = self.normal(seed).cross(self.normal(u)).unit()?;
                    let circle = fit::circle_about(&self.corners_of(&[seed, u]), axis)?;
                    Some(Surface::Cylinder { axis: circle.axis_line(), radius: circle.radius().mm })
                };
                let before = out.len();
                for u in self.around(seed) {
                    if part.owner(u).is_some() || self.sliver(u) || self.sharp(Across { here: seed, there: u }) {
                        continue;
                    }
                    out.extend(across(u));
                }
                let from_neighbours = out.len() - before;
                let wide = self.patch(PatchReach { seed, rings: 2 }, part);
                // AND, WHERE NO NEIGHBOUR GAVE AN AXIS, FROM THE TRIANGLE OF THAT PATCH TURNED FARTHEST FROM THE SEED.
                // A seed on the first row of a rounding has its side across the row on the face the rounding is
                // tangent to, taken already, and its two free neighbours lie in its own row, flat with it: no axis came
                // of them. Measured on a bar of 40 x 20 x 10 rounded by 2, cut at 0.1 into rows of 22.5 deg, the
                // rounding along X came out as its four rows, each a plane, and the patch's own fit put the axis 6 deg
                // off, the radius 1.77. Asked of every seed, it grew strips of cylinders over a smooth wall: on a
                // handle of 178 032 triangles, 680 cylinders with it asked of every seed, 356 without it.
                if from_neighbours == 0 {
                    let farthest = wide.iter().copied().filter(|&u| u != seed).min_by(|&a, &b| {
                        self.normal(a).dot(self.normal(seed)).total_cmp(&self.normal(b).dot(self.normal(seed)))
                    });
                    out.extend(farthest.and_then(across));
                }
                // AND FROM A PATCH WIDE ENOUGH TO BE REFINED ON ITS CORNERS. Two rings out along a strip of a wall are
                // three triangles, five corners: too few for the refine, so the axis is the normals' alone, and the
                // normals of long triangles a little askew hold it poorly - measured on a strip of 24 triangles 20 mm
                // high over 60 deg of a cylinder of 10, its tops 0.02 mm apart in turn, the three normals spread
                // 3.4 deg, the axis stood 0.4 mm off, and the wall came out as 12 cylinders of radius 20.
                if self.corners_of(&wide).len() < CYLINDER_REFINE_FROM {
                    out.extend(self.fit(&self.patch(PatchReach { seed, rings: WIDE_RINGS }, part), kind));
                }
                out.extend(self.fit(&wide, kind));
                // AND FROM THE SMOOTH PART OF THAT PATCH ALONE, the triangles turned from the seed by less than the
                // angle tolerance. Measured on a cylinder of 10 under a sphere set 0.1 mm off its axis: the patch two
                // rings out took in three triangles of the sphere, turned 13 to 17 deg - less than a sharp edge - and
                // the axis from their normals lay across the wall instead of along it.
                let smooth: Vec<usize> =
                    wide.into_iter().filter(|&t| self.normal(t).dot(self.normal(seed)) >= self.cos_angle).collect();
                out.extend(self.fit(&smooth, kind));
            }
            Kind::Sphere => {
                out.extend(self.fit(&self.patch(PatchReach { seed, rings: 1 }, part), kind));
                out.extend(self.fit(&self.patch(PatchReach { seed, rings: 2 }, part), kind));
            }
            // a cone and a torus need their normals to spread along the axis too, so the patch reaches further
            Kind::Cone | Kind::Torus => {
                out.extend(self.fit(&self.patch(PatchReach { seed, rings: 2 }, part), kind));
                out.extend(self.fit(&self.patch(PatchReach { seed, rings: 3 }, part), kind));
                out.extend(self.fit(&self.patch(PatchReach { seed, rings: ROUND_RINGS }, part), kind));
            }
        }
        out
    }

    /// Every corner of `tris` with its normal, the area-weighted mean of the normals of the triangles of `tris` round
    /// it, as a line through the corner; of the triangles read so far when the try is to end.
    fn corner_lines(&self, tris: &[usize]) -> Vec<AxisLine> {
        let mut sum: HashMap<usize, Vec3> = HashMap::new();
        for (place, &t) in tris.iter().enumerate().filter(|&(_, &t)| !self.sliver(t)) {
            if self.ends_at(place) {
                break;
            }
            let weighted = self.normal(t) * self.area(t);
            for &i in &self.p.triangles[t] {
                *sum.entry(i).or_insert(Vec3::ZERO) += weighted;
            }
        }
        let mut keys: Vec<usize> = sum.keys().copied().collect();
        keys.sort_unstable();
        keys.into_iter()
            .filter_map(|i| sum[&i].unit().map(|direction| AxisLine { origin: self.p.points[i], direction }))
            .collect()
    }

    /// The distinct corners of `tris`, in the order the triangles reach them; of the triangles read so far when the try
    /// is to end: some at the least, so a fit has what to stand on.
    pub(crate) fn corners_of(&self, tris: &[usize]) -> Vec<Point3> {
        let mut seen = HashSet::new();
        let mut points = Vec::new();
        for (place, &t) in tris.iter().enumerate() {
            if self.ends_at(place) {
                break;
            }
            for &i in &self.p.triangles[t] {
                if seen.insert(i) {
                    points.push(self.p.points[i]);
                }
            }
        }
        points
    }

    /// The surface of `kind` fitted to the corners of `tris`.
    pub(crate) fn fit(&self, tris: &[usize], kind: Kind) -> Option<Surface> {
        self.fit_sample(&Sample::of(self, tris), kind)
    }

    /// The surface of `kind` fitted to a sample. A cylinder takes its axis from the normals, which a tessellation gets
    /// right at every triangle; a cone and a torus from the lines of the corner normals.
    pub(crate) fn fit_sample(&self, sample: &Sample<'_>, kind: Kind) -> Option<Surface> {
        let accept = SHORT_REFINE_TO * self.tol.distance;
        match kind {
            Kind::Plane => fit_plane(&sample.points),
            Kind::Cylinder => fit_cylinder(&sample.points, &sample.normals, accept),
            Kind::Cone => fit_cone(&sample.points, sample.lines(self), accept),
            Kind::Sphere => fit_sphere(&sample.points),
            Kind::Torus => fit_torus(&sample.points, sample.lines(self), accept),
        }
    }

    /// Grow from `seed` over every neighbour that lies on the surface, refitting it to the whole region each time the
    /// region doubles. `None` when the seed itself does not lie on it, or the try is to end.
    pub(crate) fn grow(&self, seed: usize, start: Surface, kind: Kind, part: &Partition) -> Option<Grown> {
        if self.stop.asked() || !self.fits(seed, &start) {
            return None;
        }
        let mut surface = start;
        let mut region = Growing { inside: vec![seed], member: HashSet::from([seed]) };
        let mut tried = HashSet::from([seed]);
        let mut queue = VecDeque::from([seed]);
        let mut refit_at = FIRST_REFIT;
        let mut looked = 0;
        for _ in 0..GROW_ROUNDS {
            let before = region.inside.len();
            while let Some(t) = queue.pop_front() {
                if self.ends_at(looked) {
                    return None;
                }
                looked += 1;
                if !region.member.contains(&t) {
                    continue; // left the region at a refit
                }
                for u in self.around(t) {
                    if part.owner(u).is_some()
                        || tried.contains(&u)
                        || self.sharp(Across { here: t, there: u })
                        || !self.fits(u, &surface)
                    {
                        continue;
                    }
                    tried.insert(u);
                    region.member.insert(u);
                    region.inside.push(u);
                    queue.push_back(u);
                    if region.inside.len() >= refit_at {
                        if let Some(better) = self.refit(&mut region, seed, kind) {
                            surface = better;
                        }
                        refit_at *= 2;
                    }
                }
            }
            if let Some(better) = self.refit(&mut region, seed, kind) {
                surface = better;
            }
            if region.inside.len() <= before {
                break;
            }
            queue = region.inside.iter().copied().collect();
        }
        Some(Grown { tris: region.inside, surface })
    }

    /// The surface refitted to the whole region. A triangle taken early, on a rougher guess, may not lie on the better
    /// surface: measured on a rounded bar, a rounding took one triangle of each corner sphere, its radius came out
    /// 2.0025 instead of 2, and a refit that every member had to fit was never taken. So the members off the refit
    /// leave - if they are few and the seed is not among them - and the rest is fitted once more.
    fn refit(&self, region: &mut Growing, seed: usize, kind: Kind) -> Option<Surface> {
        let fitted = self.fit(&region.inside, kind)?;
        let mut leave: HashSet<usize> = HashSet::new();
        for (place, &t) in region.inside.iter().enumerate() {
            if self.ends_at(place) {
                return None;
            }
            if !self.fits(t, &fitted) {
                leave.insert(t);
            }
        }
        if leave.is_empty() {
            return Some(fitted);
        }
        if leave.len() * MAY_LEAVE > region.inside.len() || leave.contains(&seed) {
            return None;
        }
        let stay: Vec<usize> = region.inside.iter().copied().filter(|t| !leave.contains(t)).collect();
        let again = self.fit(&stay, kind).filter(|s| self.all_fit(&stay, s))?;
        for t in &leave {
            region.member.remove(t);
        }
        region.inside = stay;
        Some(again)
    }

    /// THE ONE FLOOD: the pieces of `tris` that hang together across sides `joined` says yes to, each in the order
    /// it was reached; those reached so far when the try is to end.
    pub(crate) fn components(&self, tris: &[usize], joined: &dyn Fn(usize, usize) -> bool) -> Vec<Vec<usize>> {
        let inside: HashSet<usize> = tris.iter().copied().collect();
        let mut seen: HashSet<usize> = HashSet::new();
        let mut out = Vec::new();
        let mut looked = 0;
        for &start in tris {
            if !seen.insert(start) {
                continue;
            }
            let mut piece = vec![start];
            let mut queue = VecDeque::from([start]);
            while let Some(t) = queue.pop_front() {
                if self.ends_at(looked) {
                    out.push(piece);
                    return out;
                }
                looked += 1;
                for u in self.around(t) {
                    if inside.contains(&u) && joined(t, u) && seen.insert(u) {
                        piece.push(u);
                        queue.push_back(u);
                    }
                }
            }
            out.push(piece);
        }
        out
    }

    /// The area-weighted mean normal of `tris`; `None` where they cancel.
    pub(crate) fn mean_normal(&self, tris: &[usize]) -> Option<Unit3> {
        tris.iter().fold(Vec3::ZERO, |sum, &t| sum + self.normal(t) * self.area(t)).unit()
    }
}
