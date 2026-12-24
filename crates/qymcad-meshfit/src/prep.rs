//! Preparing a mesh for recognition. Meshes come from scanners, print programs and exporters torn: a corner repeated
//! for every triangle that touches it, slivers with no area, windings mixed, holes. Nothing downstream works on that -
//! a region grows across shared sides, and a side that is not known to be shared stops it. So: weld the corners, drop
//! what has no area, mend the seams slivers close, turn every triangle to one winding with its normal out of the
//! solid, and find the triangle across each side and the loops the border runs in.

use std::collections::{HashMap, HashSet, VecDeque};

use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Angle, Length, Point3, Unit3, Vec3};
use qymcad_mesh::{Mesh, Triangle3, Weld, weld_distance};

use crate::{BorderLoop, Closure, PreparedReport, Stop, Stopped, heard, heard_at};
use qymcad_math::fit::mean;

/// The share of the smooth folds of a mesh whose sag is taken for its chord deflection: the widest-curved twentieth
/// is left out as noise, the next is where a tessellation reaches its deflection.
const DEFLECTION_PERCENTILE_OF_20: usize = 19;

/// A middle stands a third of its triangle's height off the side, so across a fold the two chords run 1.5 times
/// further than the middles: measured on cylinders, the middles gave 0.67 of the true sag at every deflection.
const CHORD_PER_MIDDLES: f64 = 1.5;

/// A chord across a curve of radius `c / theta` sags by `c * theta / 8`.
const SAG_PER_CHORD_TURN: f64 = 8.0;

/// Two neighbours whose normals agree to this cosine lie on one plane and say nothing of a curve.
const SAME_PLANE_COSINE: f64 = 1.0 - 1e-12;

/// Whether a triangle's normal means anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// It has an area the weld cannot fold away.
    Sound,
    /// Flat - its height over its longest side under the weld distance - and kept because it closes a seam. Its
    /// normal means nothing.
    Sliver,
}

/// A mesh ready for recognition. The three neighbours of a triangle are given side by side: side `k` runs from corner
/// `k` to corner `k + 1`, and its place in the array is that meaning.
pub(crate) struct Prepared {
    /// The welded corners.
    pub(crate) points: Vec<Point3>,
    /// The triangles left, each wound so that its normal points out of the solid.
    pub(crate) triangles: Vec<[usize; 3]>,
    /// For every triangle, the triangle across each side; `None` across a border or a side three triangles share.
    pub(crate) neighbours: Vec<[Option<usize>; 3]>,
    /// The unit normal of every triangle; world Z for a sliver with none.
    pub(crate) normals: Vec<Unit3>,
    pub(crate) shapes: Vec<Shape>,
    /// For every triangle kept, its index in the mesh as given.
    pub(crate) origin: Vec<usize>,
    /// The flat triangles mended into a neighbour: they are not among [`Prepared::triangles`].
    pub(crate) mended: Vec<Mended>,
    pub(crate) report: PreparedReport,
}

/// A flat triangle that closed a seam, and the triangle across its long side cut in two in its place: both by their
/// index in the mesh as given.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mended {
    pub(crate) flat: usize,
    pub(crate) into: usize,
}

/// Two triangles that meet across a side: the one looked from and the one across.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Across {
    pub(crate) here: usize,
    pub(crate) there: usize,
}

impl Prepared {
    /// The three corners of triangle `t`, in its winding.
    pub(crate) fn corners(&self, t: usize) -> [Point3; 3] {
        self.triangles[t].map(|i| self.points[i])
    }

    /// The mean of the corners of triangle `t` ([`Triangle3::centroid`]).
    pub(crate) fn centroid(&self, t: usize) -> Point3 {
        Triangle3 { corners: self.corners(t) }.centroid()
    }

    /// The area of triangle `t` ([`Triangle3::area`]).
    pub(crate) fn area(&self, t: usize) -> f64 {
        Triangle3 { corners: self.corners(t) }.area()
    }

    /// The triangles across the sides of `t` that have a single neighbour.
    pub(crate) fn around(&self, t: usize) -> impl Iterator<Item = usize> + '_ {
        self.neighbours[t].iter().flatten().copied()
    }
}

/// A side without its direction: the lower corner first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct SideKey {
    low: usize,
    high: usize,
}

impl SideKey {
    fn of(side: BorderSide) -> SideKey {
        let BorderSide { from, to } = side;
        SideKey { low: from.min(to), high: from.max(to) }
    }
}

/// A side of a triangle: which triangle, which of its sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SideUse {
    triangle: usize,
    side: usize,
}

/// The triangles on every side, kept up to date as triangles change (so mending a sliver does not rebuild them).
#[derive(Default)]
struct Sides {
    at: HashMap<SideKey, Vec<SideUse>>,
}

impl Sides {
    fn of(triangles: &[[usize; 3]], stop: &dyn Stop) -> Result<Sides, Stopped> {
        let mut sides = Sides::default();
        for (t, corners) in triangles.iter().enumerate() {
            heard_at(stop, t)?;
            sides.add(t, *corners);
        }
        Ok(sides)
    }

    fn add(&mut self, triangle: usize, corners: [usize; 3]) {
        for side in 0..3 {
            let key = SideKey::of(BorderSide { from: corners[side], to: corners[(side + 1) % 3] });
            self.at.entry(key).or_default().push(SideUse { triangle, side });
        }
    }

    fn remove(&mut self, triangle: usize, corners: [usize; 3]) {
        for side in 0..3 {
            if let Some(list) =
                self.at.get_mut(&SideKey::of(BorderSide { from: corners[side], to: corners[(side + 1) % 3] }))
            {
                list.retain(|u| u.triangle != triangle);
            }
        }
    }

    fn uses(&self, side: BorderSide) -> &[SideUse] {
        self.at.get(&SideKey::of(side)).map_or(&[], Vec::as_slice)
    }
}

/// The triangles on their way through the preparation, with where each came from.
struct Soup {
    triangles: Vec<[usize; 3]>,
    origin: Vec<usize>,
    shapes: Vec<Shape>,
    mended: Vec<Mended>,
    dropped: usize,
}

impl Soup {
    /// Only the triangles `keep` says yes to. `retain` visits every element once, in order, so the three lists
    /// stay matched.
    fn retain(&mut self, keep: &[bool]) {
        let mut verdict = keep.iter();
        self.triangles.retain(|_| verdict.next().copied().unwrap_or(false));
        let mut verdict = keep.iter();
        self.origin.retain(|_| verdict.next().copied().unwrap_or(false));
        let mut verdict = keep.iter();
        self.shapes.retain(|_| verdict.next().copied().unwrap_or(false));
    }
}

/// Prepares `mesh`: corners closer than the weld distance become one, repeated triangles and loose flat ones go,
/// seams closed by slivers are mended, windings are made consistent and outward, neighbours and borders are found.
pub(crate) fn prepare(mesh: &Mesh, stop: &dyn Stop) -> Result<Prepared, Stopped> {
    did(WorkKind::TrianglePrepared, mesh.triangles().len());
    // a millionth of the diagonal (1.7e-4 mm on a 100 mm cube): twenty times the step of an f32 coordinate at 100,
    // the precision STL and glTF store, and far below any feature a part has
    let weld = weld_distance(mesh.bounds());
    let welded = weld_corners(mesh.vertices(), weld, stop)?;
    heard(stop)?;
    let mut soup = distinct(mesh, &welded, weld, stop)?;
    drop_loose(&mut soup, stop)?;
    mend(&mut soup, &welded.points, stop)?;
    heard(stop)?;
    let points = compact(&mut soup, &welded.points);
    let turned = orient(&points, &soup.triangles, stop)?;
    let flipped = turned.iter().filter(|t| **t == Winding::Turned).count();
    for (corners, turn) in soup.triangles.iter_mut().zip(&turned) {
        *corners = wound(*corners, *turn);
    }
    let joined = adjacency(&soup.triangles, stop)?;
    let normals = soup
        .triangles
        .iter()
        .map(|corners| {
            let [first, second, third] = corners.map(|i| points[i]);
            (second - first).cross(third - first).unit().unwrap_or(Unit3::Z)
        })
        .collect();
    let holes = loops(&joined.border).into_iter().map(|ring| border_loop(&ring, &points)).collect();
    let report = PreparedReport {
        holes,
        dropped: qymcad_value::count32(soup.dropped),
        non_manifold: qymcad_value::count32(joined.non_manifold),
        flipped: qymcad_value::count32(flipped),
        deflection: Length::mm(0.0),
    };
    let mut prepared = Prepared {
        points,
        triangles: soup.triangles,
        neighbours: joined.neighbours,
        normals,
        shapes: soup.shapes,
        origin: soup.origin,
        mended: soup.mended,
        report,
    };
    // the deflection the mesh was made with, read once, so the preparation alone and a whole recognition report it
    // alike
    prepared.report.deflection = Length::mm(chord_deflection(&prepared, crate::SHARP_DEFAULT, stop)?);
    Ok(prepared)
}

/// A border as the person sees it: its points, and whether it closes.
fn border_loop(ring: &Ring, points: &[Point3]) -> BorderLoop {
    BorderLoop { points: ring.corners.iter().map(|&i| points[i]).collect(), closure: ring.closure }
}

/// The welded corners and where each corner of the mesh went.
struct Welded {
    points: Vec<Point3>,
    remap: Vec<usize>,
}

/// Joins corners closer than `distance` by the program's one weld of points in space ([`Weld`]).
fn weld_corners(corners: &[Point3], distance: f64, stop: &dyn Stop) -> Result<Welded, Stopped> {
    let mut weld = Weld::new(distance);
    let mut remap = Vec::with_capacity(corners.len());
    for (place, corner) in corners.iter().enumerate() {
        heard_at(stop, place)?;
        remap.push(weld.node(*corner));
    }
    Ok(Welded { points: weld.into_points(), remap })
}

/// The triangles with three distinct welded corners, each once; a triangle whose height over its longest side is
/// under the weld distance is marked flat.
fn distinct(mesh: &Mesh, welded: &Welded, weld: f64, stop: &dyn Stop) -> Result<Soup, Stopped> {
    let mut seen = HashSet::new();
    let mut soup =
        Soup { triangles: Vec::new(), origin: Vec::new(), shapes: Vec::new(), mended: Vec::new(), dropped: 0 };
    for (index, triangle) in mesh.triangles().iter().enumerate() {
        heard_at(stop, index)?;
        let corners = triangle.corners.map(|c| {
            usize::try_from(c.get()).ok().and_then(|slot| welded.remap.get(slot).copied()).unwrap_or(usize::MAX)
        });
        let mut key = corners;
        key.sort_unstable();
        let collapsed = key[0] == key[1] || key[1] == key[2] || key[2] == usize::MAX;
        if collapsed || !seen.insert(key) {
            soup.dropped += 1;
            continue;
        }
        let shape = if flat(&welded.points, corners, weld) { Shape::Sliver } else { Shape::Sound };
        soup.triangles.push(corners);
        soup.origin.push(index);
        soup.shapes.push(shape);
    }
    Ok(soup)
}

/// A triangle whose height over its longest side is below the weld distance has no normal worth trusting.
fn flat(points: &[Point3], corners: [usize; 3], weld: f64) -> bool {
    let corners = corners.map(|i| points[i]);
    let [first, second, third] = corners;
    let twice_area = (second - first).cross(third - first).length();
    twice_area < weld * longest_side(corners)
}

/// The length of the longest side of a triangle.
pub(crate) fn longest_side(corners: [Point3; 3]) -> f64 {
    let [first, second, third] = corners;
    first.distance(second).max(second.distance(third)).max(third.distance(first))
}

/// A flat triangle goes only where it hangs loose: a side of it no other triangle shares, or shares with more than
/// one. Where each of its three sides has exactly one partner it closes a seam - a 3MF of printed gears closes every
/// T-junction so, and dropping those opened 37 holes in sound gears - so it stays.
fn drop_loose(soup: &mut Soup, stop: &dyn Stop) -> Result<(), Stopped> {
    let sides = Sides::of(&soup.triangles, stop)?;
    let keep: Vec<bool> = soup
        .triangles
        .iter()
        .zip(&soup.shapes)
        .map(|(t, shape)| {
            *shape == Shape::Sound
                || (0..3).all(|k| sides.uses(BorderSide { from: t[k], to: t[(k + 1) % 3] }).len() == 2)
        })
        .collect();
    soup.dropped += keep.iter().filter(|k| !**k).count();
    soup.retain(&keep);
    Ok(())
}

/// A FLAT TRIANGLE CLOSING A SEAM IS MENDED, NOT KEPT: the triangle across its longest side is split at its middle
/// corner and the flat one goes. Kept, it made no face in the kernel, which dropped it - a hole the length of that
/// side: on two gears of a printed set four such, and the body a shell. One that cannot be mended so - its partner
/// flat too, its middle corner off the side - stays a sliver.
///
/// The sides are kept up to date as triangles change, not rebuilt per sliver: rebuilding cost the slivers times the
/// triangles.
fn mend(soup: &mut Soup, points: &[Point3], stop: &dyn Stop) -> Result<(), Stopped> {
    let mut sides = Sides::of(&soup.triangles, stop)?;
    let mut gone = vec![false; soup.triangles.len()];
    let slivers: Vec<usize> = (0..soup.triangles.len()).filter(|&t| soup.shapes[t] == Shape::Sliver).collect();
    for (place, sliver) in slivers.into_iter().enumerate() {
        heard_at(stop, place)?;
        let flat = soup.triangles[sliver];
        let length = |k: usize| points[flat[k]].distance(points[flat[(k + 1) % 3]]);
        let long = (0..3).max_by(|first, second| length(*first).total_cmp(&length(*second))).unwrap_or(0);
        let start = flat[long];
        let end = flat[(long + 1) % 3];
        let middle = flat[(long + 2) % 3];
        let side = points[end] - points[start];
        let along = (points[middle] - points[start]).dot(side) / side.dot(side).max(f64::MIN_POSITIVE);
        let within_side = 0.0 < along && along < 1.0;
        if !within_side {
            continue;
        }
        let uses = sides.uses(BorderSide { from: start, to: end });
        if uses.len() != 2 {
            continue;
        }
        let found = uses.iter().map(|u| u.triangle).find(|&other| other != sliver && !gone[other]);
        let Some(partner) = found else { continue };
        if soup.shapes[partner] == Shape::Sliver {
            continue;
        }
        let across = soup.triangles[partner];
        let Some(apex) = (0..3).find(|&k| across[k] != start && across[k] != end) else { continue };
        let tip = across[apex];
        let next = across[(apex + 1) % 3];
        let last = across[(apex + 2) % 3];
        sides.remove(partner, across);
        sides.remove(sliver, flat);
        soup.triangles[partner] = [tip, next, middle];
        sides.add(partner, [tip, next, middle]);
        soup.triangles.push([tip, middle, last]);
        soup.origin.push(soup.origin[partner]);
        soup.shapes.push(Shape::Sound);
        sides.add(soup.triangles.len() - 1, [tip, middle, last]);
        gone.push(false);
        soup.mended.push(Mended { flat: soup.origin[sliver], into: soup.origin[partner] });
        gone[sliver] = true;
    }
    let keep: Vec<bool> = gone.iter().map(|g| !*g).collect();
    soup.retain(&keep);
    Ok(())
}

/// Only the corners a triangle still uses stay, numbered in the order the triangles first reach them.
fn compact(soup: &mut Soup, points: &[Point3]) -> Vec<Point3> {
    let mut new_id: Vec<Option<usize>> = vec![None; points.len()];
    let mut kept = Vec::new();
    for t in &mut soup.triangles {
        for i in t.iter_mut() {
            let id = *new_id[*i].get_or_insert_with(|| {
                kept.push(points[*i]);
                kept.len() - 1
            });
            *i = id;
        }
    }
    kept
}

/// Whether a triangle's winding is turned to face out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Winding {
    Kept,
    Turned,
}

impl Winding {
    fn other(self) -> Winding {
        match self {
            Winding::Kept => Winding::Turned,
            Winding::Turned => Winding::Kept,
        }
    }
}

/// Which triangles to turn. The winding spreads from a seed across every side two triangles share: a neighbour wound
/// the same way runs the shared side in the opposite direction. Then each connected piece is turned as a whole if its
/// signed volume is negative, that is, if its normals point in.
fn orient(points: &[Point3], triangles: &[[usize; 3]], stop: &dyn Stop) -> Result<Vec<Winding>, Stopped> {
    let sides = Sides::of(triangles, stop)?;
    let mut looked = 0;
    let mut turn: Vec<Option<Winding>> = vec![None; triangles.len()];
    for seed in 0..triangles.len() {
        if turn[seed].is_some() {
            continue;
        }
        heard(stop)?;
        turn[seed] = Some(Winding::Kept);
        let mut piece = vec![seed];
        let mut queue = VecDeque::from([seed]);
        while let Some(at) = queue.pop_front() {
            heard_at(stop, looked)?;
            looked += 1;
            let corners = wound(triangles[at], turn[at].unwrap_or(Winding::Kept));
            for k in 0..3 {
                let from = corners[k];
                let to = corners[(k + 1) % 3];
                let uses = sides.uses(BorderSide { from, to });
                if uses.len() != 2 {
                    continue;
                }
                for other in uses.iter().map(|u| u.triangle) {
                    if other == at || turn[other].is_some() {
                        continue;
                    }
                    let same_way = runs(triangles[other], BorderSide { from, to });
                    turn[other] = Some(if same_way { Winding::Turned } else { Winding::Kept });
                    piece.push(other);
                    queue.push_back(other);
                }
            }
        }
        let windings: Vec<Winding> = piece.iter().map(|&t| turn[t].unwrap_or(Winding::Kept)).collect();
        if signed_volume(points, triangles, &piece, &windings) < 0.0 {
            for &t in &piece {
                turn[t] = turn[t].map(Winding::other);
            }
        }
    }
    Ok(turn.into_iter().map(|w| w.unwrap_or(Winding::Kept)).collect())
}

/// The volume a piece encloses, signed by its winding (`windings` by the piece's triangles), measured from the mean of
/// its corners. For a piece with a hole the number is not a volume, but its sign still says which way the normals
/// face.
fn signed_volume(points: &[Point3], triangles: &[[usize; 3]], piece: &[usize], windings: &[Winding]) -> f64 {
    let corners = piece.iter().flat_map(|&t| triangles[t].iter().map(|&i| points[i]));
    let Some(centre) = mean(corners) else { return 0.0 };
    piece
        .iter()
        .zip(windings)
        .map(|(&t, winding)| {
            let [first, second, third] = wound(triangles[t], *winding).map(|i| points[i] - centre);
            first.dot(second.cross(third))
        })
        .sum::<f64>()
        / 6.0
}

/// Whether the triangle `corners` runs the side from `from` to `to` in that direction.
fn runs(corners: [usize; 3], side: BorderSide) -> bool {
    let BorderSide { from, to } = side;
    (0..3).any(|k| corners[k] == from && corners[(k + 1) % 3] == to)
}

/// The triangle with its winding as `winding` says.
fn wound(corners: [usize; 3], winding: Winding) -> [usize; 3] {
    match winding {
        Winding::Kept => corners,
        Winding::Turned => [corners[0], corners[2], corners[1]],
    }
}

/// A border side, in the direction its triangle runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BorderSide {
    from: usize,
    to: usize,
}

/// Neighbours across every side, the border sides, and the count of sides shared by three or more triangles.
struct Joined {
    neighbours: Vec<[Option<usize>; 3]>,
    border: Vec<BorderSide>,
    non_manifold: usize,
}

/// Neighbours across every side, the border sides in the direction their triangle runs them, and the count of sides
/// shared by three or more triangles. The border is listed in triangle order so that the loops come out the same on
/// every run.
fn adjacency(triangles: &[[usize; 3]], stop: &dyn Stop) -> Result<Joined, Stopped> {
    let sides = Sides::of(triangles, stop)?;
    let mut neighbours = vec![[None; 3]; triangles.len()];
    let mut non_manifold = 0;
    // a side of a triangle stands in one list, so the lists fill the neighbours alike in any order
    for (place, list) in sides.at.values().enumerate() {
        heard_at(stop, place)?;
        match list.as_slice() {
            [first, second] => {
                neighbours[first.triangle][first.side] = Some(second.triangle);
                neighbours[second.triangle][second.side] = Some(first.triangle);
            }
            [] | [_] => {}
            _ => non_manifold += 1,
        }
    }
    let mut border = Vec::new();
    for (place, t) in triangles.iter().enumerate() {
        heard_at(stop, place)?;
        for k in 0..3 {
            let side = BorderSide { from: t[k], to: t[(k + 1) % 3] };
            if sides.uses(side).len() == 1 {
                border.push(side);
            }
        }
    }
    Ok(Joined { neighbours, border, non_manifold })
}

/// A border loop as corner indices.
struct Ring {
    corners: Vec<usize>,
    closure: Closure,
}

/// Chains the border sides into loops. A chain that runs into a dead end - a border broken by an edge that three
/// triangles share - is returned as it stands, marked broken.
fn loops(border: &[BorderSide]) -> Vec<Ring> {
    let mut from: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, side) in border.iter().enumerate() {
        from.entry(side.from).or_default().push(i);
    }
    let mut used = vec![false; border.len()];
    let mut out = Vec::new();
    for start in 0..border.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let first = border[start].from;
        let mut at = border[start].to;
        let mut corners = vec![first];
        let mut closure = Closure::Closed;
        while at != first {
            corners.push(at);
            let Some(i) = from.get(&at).and_then(|l| l.iter().copied().find(|&i| !used[i])) else {
                closure = Closure::Broken;
                break;
            };
            used[i] = true;
            at = border[i].to;
        }
        out.push(Ring { corners, closure });
    }
    out
}

/// HOW FAR A TRIANGLE OF THE MESH STANDS FROM THE SURFACE IT WAS CUT FROM - the chord deflection the mesh was made
/// with, read off the mesh itself. Two smooth neighbours whose normals turn by `theta` over the distance `c` between
/// their middles across the fold lie on a curve of radius about `c / theta`, and a chord across such a curve sags by
/// about `c * theta / 8`. A tessellation holds that sag under its deflection and reaches it where the curve is widest,
/// so the estimate is the sag the widest-curved twentieth of the mesh reaches. Edges sharper than `sharp` are corners
/// of the part, not a sampled curve, and do not count. Zero for a mesh with no smooth curve at all. Measured against
/// the true sag of a ball and a cylinder meshed at 0.1 to 0.003: 0.4 to 1.0 of it.
pub(crate) fn chord_deflection(p: &Prepared, sharp: Angle, stop: &dyn Stop) -> Result<f64, Stopped> {
    let cos_sharp = sharp.cos();
    let mut sags: Vec<f64> = Vec::new();
    for (t, around) in p.neighbours.iter().enumerate() {
        heard_at(stop, t)?;
        for u in around.iter().flatten().copied().filter(|&u| u > t) {
            let cos = p.normals[t].get().dot(p.normals[u].get()).clamp(-1.0, 1.0);
            if cos < cos_sharp || cos > SAME_PLANE_COSINE {
                continue;
            }
            let Some(fold) = shared_side(p, Across { here: t, there: u }) else { continue };
            // the distance ACROSS the fold: long thin triangles along a cylinder lie apart mostly along it, and that
            // distance bends nothing
            let off = |q: Point3| {
                let w = q - fold.start;
                let along = fold.run.dot(fold.run).max(f64::MIN_POSITIVE);
                (w - fold.run * (w.dot(fold.run) / along)).length()
            };
            let chord = off(p.centroid(t)) + off(p.centroid(u));
            sags.push(CHORD_PER_MIDDLES * chord * cos.acos() / SAG_PER_CHORD_TURN);
        }
    }
    if sags.is_empty() {
        return Ok(0.0);
    }
    let k = (sags.len() * DEFLECTION_PERCENTILE_OF_20 / 20).min(sags.len() - 1);
    Ok(*sags.select_nth_unstable_by(k, f64::total_cmp).1)
}

/// The line of a side two triangles share.
struct Fold {
    start: Point3,
    run: Vec3,
}

/// The side triangles `t` and `u` share.
fn shared_side(p: &Prepared, across: Across) -> Option<Fold> {
    let Across { here: t, there: u } = across;
    let mine = p.triangles[t];
    let theirs = p.triangles[u];
    (0..3).map(|k| BorderSide { from: mine[k], to: mine[(k + 1) % 3] }).find_map(|side| {
        (theirs.contains(&side.from) && theirs.contains(&side.to))
            .then(|| Fold { start: p.points[side.from], run: p.points[side.to] - p.points[side.from] })
    })
}

#[cfg(test)]
mod tests;
