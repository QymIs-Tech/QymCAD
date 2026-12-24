//! A mesh made lighter within a deviation: corners welded where they coincide, then sides collapsed one by one,
//! cheapest first, while the corner left in their place stays within the deviation of the planes of every triangle
//! it stood on (quadric error metrics).
//!
//! A mesh exported from a modeller is as fine where it is flat as where it bends, and a body made of it carries
//! every triangle into every later operation: a 178 032-triangle mesh of a smooth handle became a body of 144 000
//! faces and a node that took minutes to rebuild after every change.
//!
//! A LARGE MESH IS MADE LIGHTER IN PARTS, side by side on the threads given, then once more as a whole: a part keeps
//! the corners on its border, each corner carries its planes and what it has drifted into the pass over the whole, and
//! there the borders collapse as the rest did. The parts are cut by the mesh alone, so any number of threads gives one
//! mesh. A relief of 1 101 709 triangles took 20.8 s on one heap.

use qymcad_math::{Length, Point3};
use qymcad_threads::{ThreadBudget, map_on};

use crate::mesh::{Mesh, Triangle, Triangle3, VertexIndex};
use crate::weld::{Weld, weld_distance};

mod collapse;
mod quadric;

use collapse::{Collapsing, Standing};

/// The most triangles of a part: the sides of a part waiting for their collapse then stand in some megabytes, near the
/// processor, and a mesh of a million makes parts for every thread.
const PART: usize = 40_000;

/// How many corners, triangles or sides a loop looks at between two askings whether the work is still waited for: some
/// milliseconds of the dearest of the loops, the collapse.
const LOOKED_AT_A_TIME: usize = 1024;

/// How a mesh is made lighter: by whom, and until when.
#[derive(Clone, Copy)]
pub struct Simplifying<'a> {
    /// The threads the parts of a large mesh are made on; the caller's own without them. The mesh made is the same.
    pub threads: Option<&'a ThreadBudget>,
    /// Whether nobody waits for the mesh any more, asked in every step of the work, every thousand corners, triangles
    /// or collapses or so; a part of the mesh it answered yes in asks no more.
    pub stopped: &'a (dyn Fn() -> bool + Sync),
}

impl Simplifying<'static> {
    /// On the caller's thread, to the end.
    pub const ALONE: Simplifying<'static> = Simplifying { threads: None, stopped: &|| false };
}

impl Simplifying<'_> {
    /// Asked now: `None` once nobody waits for the mesh.
    fn waited_for(self) -> Option<()> {
        (!(self.stopped)()).then_some(())
    }

    /// Asked at the item `at` of a loop, every [`LOOKED_AT_A_TIME`] of them, the first included: `None` once nobody
    /// waits for the mesh.
    fn goes_on(self, at: usize) -> Option<()> {
        if at.is_multiple_of(LOOKED_AT_A_TIME) { self.waited_for() } else { Some(()) }
    }
}

impl core::fmt::Debug for Simplifying<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Simplifying").field("threads", &self.threads.map(ThreadBudget::threads)).finish_non_exhaustive()
    }
}

impl Mesh {
    /// The mesh made lighter (see the module): welded within a millionth of its size, then simplified while every
    /// corner stays within `within` of the planes of the triangles it replaced; `None` when `how` said to stop.
    ///
    /// A side with one triangle or more than two keeps both its corners where they are: a crack an exporter left is
    /// sewn by the kernel as it stands, and its two banks collapsed apart opened it past sewing (72 sides left open
    /// on a smooth handle and a body full of holes). `within` of zero or less gives the mesh back welded and whole.
    /// The surface's own normals are dropped: the corners they belonged to have moved.
    #[must_use]
    pub fn simplified(&self, within: Length, how: Simplifying<'_>) -> Option<Mesh> {
        let welded = Welded::of(self, how)?;
        if within.mm.is_nan() || within.mm <= 0.0 || welded.tris.is_empty() {
            return welded.compact(how);
        }
        let mut standing = Standing::of(welded, how)?;
        if standing.tris.len() > PART {
            standing = lighter_by_parts(standing, within, how)?;
        }
        let whole = Collapsing::new(standing, within.mm, how)?.run(how)?;
        Welded { pos: whole.pos, tris: whole.tris }.compact(how)
    }
}

/// `whole` with each of its parts made lighter apart from the others, a corner of several of them left where it stands;
/// `None` when the work was stopped.
fn lighter_by_parts(mut whole: Standing, within: Length, how: Simplifying<'_>) -> Option<Standing> {
    let parts = parts_of(&whole, how)?;
    let shared = shared_corners(&parts, whole.pos.len(), how)?;
    let made: Vec<Option<Cut>> = map_on(how.threads, &parts, 1, |part| {
        // a part waiting for its thread is not begun once nobody waits for the mesh
        how.waited_for()?;
        let cut = Cut::of(&whole, part, &shared, how)?;
        let standing = Collapsing::new(cut.standing, within.mm, how)?.run(how)?;
        Some(Cut { corners: cut.corners, standing })
    });
    let made: Vec<Cut> = made.into_iter().collect::<Option<_>>()?;
    whole.tris.clear();
    whole.quadric.fill(quadric::Quadric::default());
    for Cut { corners, standing } in made {
        how.waited_for()?;
        for (at, corner) in corners.iter().map(|c| c.slot()).enumerate() {
            whole.pos[corner] = standing.pos[at];
            whole.drift[corner] = whole.drift[corner].max(standing.drift[at]);
            whole.quadric[corner] = whole.quadric[corner].plus(standing.quadric[at]);
        }
        let back = |t: Triangle| Triangle { corners: t.corners.map(|c| corners[c.slot()]) };
        whole.tris.extend(standing.tris.into_iter().map(back));
    }
    Some(whole)
}

/// The corners of a mesh of so many `corners` that stand in more than one of `parts`, in their order. Most are ends of
/// a side two parts share; where two sheets touch at a point and fall into two parts, the point is of both and no side
/// is. `None` when the work was stopped.
fn shared_corners(parts: &[Vec<Triangle>], corners: usize, how: Simplifying<'_>) -> Option<Vec<VertexIndex>> {
    let mut seen_in: Vec<Option<usize>> = vec![None; corners];
    let mut shared = Vec::new();
    for (number, part) in parts.iter().enumerate() {
        how.waited_for()?;
        for corner in part.iter().flat_map(|t| t.corners) {
            match seen_in[corner.slot()].replace(number) {
                Some(before) if before != number => shared.push(corner),
                Some(_) | None => {}
            }
        }
    }
    shared.sort_unstable();
    shared.dedup();
    Some(shared)
}

/// A triangle and its middle, by which the parts are cut.
#[derive(Clone, Copy)]
struct Placed {
    triangle: Triangle,
    middle: Point3,
}

/// The triangles of `whole` in parts of [`PART`] at the most, near one another: halved across the longest side of the
/// box of their middles until they are few enough; `None` when the work was stopped.
fn parts_of(whole: &Standing, how: Simplifying<'_>) -> Option<Vec<Vec<Triangle>>> {
    let middle = |t: &Triangle| Triangle3 { corners: t.corners.map(|c| whole.pos[c.slot()]) }.centroid();
    let mut placed: Vec<Placed> = whole.tris.iter().map(|t| Placed { triangle: *t, middle: middle(t) }).collect();
    let mut parts = Vec::new();
    let mut waiting: Vec<&mut [Placed]> = vec![&mut placed];
    while let Some(part) = waiting.pop() {
        how.waited_for()?;
        if part.len() <= PART {
            parts.push(part.iter().map(|p| p.triangle).collect());
            continue;
        }
        let along = longest_of(part);
        let half = part.len() / 2;
        // triangles whose middles stand level are told apart by their corners, so the halves are the same every time
        part.select_nth_unstable_by(half, |a, b| {
            along(a.middle).total_cmp(&along(b.middle)).then_with(|| a.triangle.corners.cmp(&b.triangle.corners))
        });
        let (low, high) = part.split_at_mut(half);
        waiting.extend([low, high]);
    }
    Some(parts)
}

/// The coordinate the middles of `part` spread farthest along.
fn longest_of(part: &[Placed]) -> fn(Point3) -> f64 {
    let axes: [fn(Point3) -> f64; 3] = [|p| p.x, |p| p.y, |p| p.z];
    let spread = |along: fn(Point3) -> f64| {
        let least = part.iter().map(|p| along(p.middle)).fold(f64::INFINITY, f64::min);
        let most = part.iter().map(|p| along(p.middle)).fold(f64::NEG_INFINITY, f64::max);
        most - least
    };
    let [first, second, third] = axes;
    let wider = if spread(second) > spread(first) { second } else { first };
    if spread(third) > spread(wider) { third } else { wider }
}

/// A part of a mesh standing alone: its corners numbered from zero, and where each stands in the whole.
struct Cut {
    corners: Vec<VertexIndex>,
    standing: Standing,
}

impl Cut {
    /// The part of `whole` of the triangles `tris`, the corners `shared` with other parts keeping their place. The
    /// planes a corner carries are those of the triangles of the part; the parts round a corner on a border hold the
    /// rest, and the whole sums them again. `None` when the work was stopped.
    fn of(whole: &Standing, tris: &[Triangle], shared: &[VertexIndex], how: Simplifying<'_>) -> Option<Cut> {
        let mut corners: Vec<VertexIndex> = tris.iter().flat_map(|t| t.corners).collect();
        corners.sort_unstable();
        corners.dedup();
        let own = |c: VertexIndex| {
            // every corner of a part is in its list, which is no longer than the whole's
            corners.binary_search(&c).ok().and_then(VertexIndex::of_slot).unwrap_or(c)
        };
        let tris = tris.iter().map(|t| Triangle { corners: t.corners.map(own) }).collect();
        let pos = corners.iter().map(|c| whole.pos[c.slot()]).collect();
        let kept = corners.iter().enumerate().filter(|(_, c)| shared.binary_search(c).is_ok()).map(|(at, _)| at);
        let standing = Standing { kept: kept.collect(), ..Standing::of(Welded { pos, tris }, how)? };
        Some(Cut { corners, standing })
    }
}

/// The mesh welded: corner positions, and the triangles over them that kept three distinct corners.
struct Welded {
    pos: Vec<Point3>,
    tris: Vec<Triangle>,
}

impl Welded {
    /// The corners of `mesh` welded; `None` when the work was stopped.
    fn of(mesh: &Mesh, how: Simplifying<'_>) -> Option<Welded> {
        let mut weld = Weld::new(weld_distance(mesh.bounds()));
        // A weld has no more nodes than the mesh had vertices, which fit `u32` by `Mesh::new`.
        let node: Vec<VertexIndex> = mesh
            .vertices()
            .iter()
            .enumerate()
            .map(|(at, p)| {
                how.goes_on(at)?;
                Some(VertexIndex::of_slot(weld.node(*p)).unwrap_or(VertexIndex::new(0)))
            })
            .collect::<Option<_>>()?;
        how.waited_for()?;
        let tris = mesh
            .triangles()
            .iter()
            .map(|t| Triangle { corners: t.corners.map(|c| node[c.slot()]) })
            .filter(|t| {
                let [first, second, third] = t.corners;
                first != second && second != third && third != first
            })
            .collect();
        Some(Welded { pos: weld.into_points(), tris })
    }

    /// The mesh of the triangles, keeping only the corners they use, numbered in the order they are met;
    /// `None` when the work was stopped.
    fn compact(&self, how: Simplifying<'_>) -> Option<Mesh> {
        let mut renumbered: Vec<Option<VertexIndex>> = vec![None; self.pos.len()];
        let mut verts = Vec::new();
        let mut tris = Vec::with_capacity(self.tris.len());
        for (at, t) in self.tris.iter().enumerate() {
            how.goes_on(at)?;
            let corners = t.corners.map(|c| {
                *renumbered[c.slot()].get_or_insert_with(|| {
                    verts.push(self.pos[c.slot()]);
                    // At most as many corners as the mesh had, which fit `u32` by `Mesh::new`.
                    VertexIndex::of_slot(verts.len() - 1).unwrap_or(c)
                })
            });
            tris.push(Triangle { corners });
        }
        Some(Mesh::assembled(verts, tris, Vec::new()))
    }
}
