//! A mesh cut by a plane into two, each closed at the cut: what the part of a mesh a person works on is taken by.
//!
//! The corners are welded, so the triangles of a file meet at one node; a corner within the weld of the plane stands on
//! it. A triangle across the plane is cut at the nodes its sides cross it at, one node a side whichever triangle asks. A
//! triangle lying in the plane goes to the side its material is on, by the way it faces. What is left open on the plane
//! is then exactly the outline of the cut, and one filling of it, faced either way, closes both meshes corner to corner:
//! the two hold the volume of the mesh cut, and their flat faces at the cut are the same triangles.
//!
//! Outlines and holes are told by nesting and filled by [`triangulate_every_corner`]. Loops that cross - shells of a
//! file run through one another - are filled each on its own, so a closed mesh always gives two closed meshes.

use std::collections::BTreeMap;

use qymcad_math::{Angle, Frame3, Plane, Point2, Point3, ring_area};
use qymcad_phrase::{Phrase, Said, Tone, key};
use rustc_hash::FxHashMap;

use crate::mesh::{Mesh, MeshRefusal, Triangle, Triangle3, TriangleIndex, VertexIndex};
use crate::section::{encloses, nest};
use crate::stitch::{Link, NodePair};
use crate::triangulate::{Ring, Triangle2, triangulate_every_corner};
use crate::weld::{Weld, weld_distance};

/// How many corners or triangles a loop looks at between two askings whether the cut is still waited for: under a
/// millisecond of work.
const LOOKED_AT_A_TIME: usize = 1024;

/// A mesh cut by a plane.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshHalves {
    /// What lies on the side the normal of the plane points away from, the cut closed.
    pub below: Mesh,
    /// What lies on the side the normal points to, the cut closed.
    pub above: Mesh,
    /// How many walks along the cut ended without closing: the mesh is open where the plane cuts it, and stays open
    /// there. Zero for a closed mesh.
    pub unclosed: usize,
    /// How many of the last triangles of `below` close the cut.
    closing_below: usize,
    /// How many of the last triangles of `above` close the cut.
    closing_above: usize,
}

/// Both sides of a cut as one mesh: what a preview of the split shows.
#[derive(Clone, Debug, PartialEq)]
pub struct HalvesTogether {
    /// The mesh below the plane, then the mesh above it.
    pub mesh: Mesh,
    /// The triangles of `mesh` that close the one below at the cut.
    pub closing_below: Vec<TriangleIndex>,
    /// The triangles of `mesh` that close the one above at the cut.
    pub closing_above: Vec<TriangleIndex>,
}

impl MeshHalves {
    /// THE TWO MESHES AS ONE, the triangles of the cut told apart from the walls.
    ///
    /// # Errors
    ///
    /// [`MeshRefusal::TooManyVertices`] when the two hold more corners than a mesh does.
    pub fn together(&self) -> Result<HalvesTogether, MeshRefusal> {
        let mesh = Mesh::joined(&[self.below.clone(), self.above.clone()])?;
        let indices: Vec<TriangleIndex> = mesh.triangle_indices().collect();
        let (below, above) = indices.split_at(self.below.triangles().len());
        let closing_below = below[below.len() - self.closing_below..].to_vec();
        let closing_above = above[above.len() - self.closing_above..].to_vec();
        Ok(HalvesTogether { mesh, closing_below, closing_above })
    }
}

/// Why a mesh was not cut by a plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshSplitRefusal {
    /// All of the mesh lies on one side of the plane.
    PlaneMisses,
    /// The work was stopped: nobody waits for it any more.
    Stopped,
    /// A mesh cut off was not taken.
    NotTaken(MeshRefusal),
}

impl Said for MeshSplitRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            MeshSplitRefusal::PlaneMisses => Phrase::new(key!("mesh-split-plane-misses")),
            MeshSplitRefusal::Stopped => Phrase::new(key!("mesh-split-stopped")),
            MeshSplitRefusal::NotTaken(why) => why.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            MeshSplitRefusal::PlaneMisses => Tone::Refusal,
            MeshSplitRefusal::Stopped => Tone::Info,
            MeshSplitRefusal::NotTaken(why) => why.tone(),
        }
    }
}

impl Mesh {
    /// THE MESH CUT BY `plane` INTO TWO, each closed at the cut (see the module). The surface's own normals are dropped;
    /// corners closer than a millionth of the size of the mesh are one. `stopped` is asked every thousand corners or
    /// triangles.
    ///
    /// # Errors
    ///
    /// [`MeshSplitRefusal::PlaneMisses`] when a side is left with nothing, [`MeshSplitRefusal::Stopped`] once `stopped`
    /// says so.
    pub fn halves(&self, plane: Plane, stopped: &(dyn Fn() -> bool + Sync)) -> Result<MeshHalves, MeshSplitRefusal> {
        let mut cutting = Cutting::of(self, plane, stopped)?;
        for (at, triangle) in self.triangles().iter().enumerate() {
            waited_for(at, stopped)?;
            cutting.take(triangle.corners);
        }
        let Cutting { nodes, below, above, .. } = cutting;
        if below.is_empty() || above.is_empty() {
            return Err(MeshSplitRefusal::PlaneMisses);
        }
        let outline = Outline::of(&nodes, &below);
        let facing = Outline::of(&nodes, &above).turned();
        let frame = Frame3::from_normal(plane, Angle::ZERO);
        let near = weld_distance(self.bounds());
        let cap = Cap::over(&outline, |node| frame.project(nodes[node].at), near);
        // the two sides of a closed mesh leave one outline, faced either way; a border of the mesh lying in the plane
        // is the outline of one side alone
        let cap_above =
            if facing == outline { None } else { Some(Cap::over(&facing, |node| frame.project(nodes[node].at), near)) };
        let unclosed = cap.unclosed.max(cap_above.as_ref().map_or(0, |cap| cap.unclosed));
        let over = cap_above.as_ref().map_or(&cap.triangles, |cap| &cap.triangles);
        let turned = over.iter().map(|&[first, second, third]| [first, third, second]);
        let above: Vec<[usize; 3]> = above.into_iter().chain(turned).collect();
        let below: Vec<[usize; 3]> = below.into_iter().chain(cap.triangles.iter().copied()).collect();
        let made = |triangles| mesh_of(&nodes, triangles).map_err(MeshSplitRefusal::NotTaken);
        Ok(MeshHalves {
            below: made(&below)?,
            above: made(&above)?,
            unclosed,
            closing_below: cap.triangles.len(),
            closing_above: over.len(),
        })
    }
}

/// Asked at the item `at` of a loop, every [`LOOKED_AT_A_TIME`] of them.
fn waited_for(at: usize, stopped: &(dyn Fn() -> bool + Sync)) -> Result<(), MeshSplitRefusal> {
    if at.is_multiple_of(LOOKED_AT_A_TIME) && stopped() { Err(MeshSplitRefusal::Stopped) } else { Ok(()) }
}

/// Where a node stands against the plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stands {
    Below,
    On,
    Above,
}

/// A corner of the meshes cut off.
#[derive(Clone, Copy, Debug)]
struct Node {
    at: Point3,
    stands: Stands,
}

/// The mesh being cut: its nodes, those the cut adds among them, and the triangles of either side by their nodes.
struct Cutting {
    plane: Plane,
    nodes: Vec<Node>,
    /// The node of every vertex of the mesh.
    node_of: Vec<usize>,
    /// The nodes on the plane, welded among themselves: two sides of a sliver cross the plane at one place.
    on_plane: Weld,
    /// The node of every place of [`Cutting::on_plane`].
    plane_nodes: Vec<usize>,
    /// The node a side crosses the plane at.
    crossings: FxHashMap<NodePair, usize>,
    below: Vec<[usize; 3]>,
    above: Vec<[usize; 3]>,
}

impl Cutting {
    /// The corners of `mesh` welded and stood against `plane`, no triangle taken yet.
    fn of(mesh: &Mesh, plane: Plane, stopped: &(dyn Fn() -> bool + Sync)) -> Result<Cutting, MeshSplitRefusal> {
        let near = weld_distance(mesh.bounds());
        let mut weld = Weld::new(near);
        let mut welded = Vec::with_capacity(mesh.vertices().len());
        for (at, vertex) in mesh.vertices().iter().enumerate() {
            waited_for(at, stopped)?;
            welded.push(weld.node(*vertex));
        }
        let mut cutting = Cutting {
            plane,
            nodes: Vec::with_capacity(weld.points().len()),
            node_of: Vec::new(),
            on_plane: Weld::new(near),
            plane_nodes: Vec::new(),
            crossings: FxHashMap::default(),
            below: Vec::new(),
            above: Vec::new(),
        };
        let stood: Vec<usize> = weld
            .into_points()
            .into_iter()
            .map(|at| {
                let depth = plane.depth(at);
                if depth.abs() <= near {
                    return cutting.node_on_plane(at);
                }
                let stands = if depth > 0.0 { Stands::Above } else { Stands::Below };
                cutting.nodes.push(Node { at, stands });
                cutting.nodes.len() - 1
            })
            .collect();
        cutting.node_of = welded.into_iter().map(|node| stood[node]).collect();
        Ok(cutting)
    }

    /// The node on the plane at the foot of `p`.
    fn node_on_plane(&mut self, p: Point3) -> usize {
        let at = self.plane.project(p);
        let place = self.on_plane.node(at);
        if let Some(node) = self.plane_nodes.get(place) {
            return *node;
        }
        self.nodes.push(Node { at, stands: Stands::On });
        self.plane_nodes.push(self.nodes.len() - 1);
        self.nodes.len() - 1
    }

    /// The node the side `side`, its ends on either side of the plane, crosses it at.
    fn crossing(&mut self, side: Link) -> usize {
        let pair = side.pair();
        if let Some(node) = self.crossings.get(&pair) {
            return *node;
        }
        let [low, high] = [pair.low, pair.high].map(|node| self.nodes[node].at);
        let depth = self.plane.depth(low);
        let share = depth / (depth - self.plane.depth(high));
        let node = self.node_on_plane(low.lerp(high, share));
        self.crossings.insert(pair, node);
        node
    }

    /// The triangle of the vertices `corners`, on the side it lies on or cut between the two.
    fn take(&mut self, corners: [VertexIndex; 3]) {
        let corners = corners.map(|vertex| self.node_of[vertex.slot()]);
        let stands = corners.map(|node| self.nodes[node].stands);
        let holds = |side: Stands| stands.contains(&side);
        if holds(Stands::Above) && holds(Stands::Below) {
            self.cut(corners);
        } else if holds(Stands::Below) || (!holds(Stands::Above) && self.faces_up(corners)) {
            keep(&mut self.below, &corners);
        } else {
            keep(&mut self.above, &corners);
        }
    }

    /// Whether a triangle lying in the plane faces along its normal: its material is below then.
    fn faces_up(&self, corners: [usize; 3]) -> bool {
        let area = Triangle3 { corners: corners.map(|node| self.nodes[node].at) }.area_vector();
        area.dot(self.plane.normal.get()) > 0.0
    }

    /// The triangle of `corners`, on both sides of the plane, cut at it.
    fn cut(&mut self, corners: [usize; 3]) {
        let mut below = Vec::with_capacity(4);
        let mut above = Vec::with_capacity(4);
        for (k, &here) in corners.iter().enumerate() {
            let next = corners[(k + 1) % 3];
            match self.nodes[here].stands {
                Stands::Below => below.push(here),
                Stands::Above => above.push(here),
                Stands::On => {
                    below.push(here);
                    above.push(here);
                }
            }
            let ends = [here, next].map(|node| self.nodes[node].stands);
            if ends == [Stands::Below, Stands::Above] || ends == [Stands::Above, Stands::Below] {
                let node = self.crossing(Link { from: here, to: next });
                below.push(node);
                above.push(node);
            }
        }
        keep(&mut self.below, &below);
        keep(&mut self.above, &above);
    }
}

/// The convex ring `ring` as triangles about its first node; one with two corners at one node is none.
fn keep(triangles: &mut Vec<[usize; 3]>, ring: &[usize]) {
    let Some((&first, rest)) = ring.split_first() else { return };
    for pair in rest.windows(2) {
        let [second, third] = [pair[0], pair[1]];
        if first != second && second != third && third != first {
            triangles.push([first, second, third]);
        }
    }
}

/// WHAT A SIDE OF THE CUT IS LEFT OPEN BY on the plane: every side of a triangle there that no other triangle runs the
/// other way, and how many times more it is run from its lower node than back.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Outline {
    runs: BTreeMap<NodePair, i64>,
}

impl Outline {
    fn of(nodes: &[Node], triangles: &[[usize; 3]]) -> Outline {
        let mut runs: BTreeMap<NodePair, i64> = BTreeMap::new();
        let on = |node: usize| nodes[node].stands == Stands::On;
        for corners in triangles {
            for k in 0..3 {
                let side = Link { from: corners[k], to: corners[(k + 1) % 3] };
                if on(side.from) && on(side.to) {
                    let pair = side.pair();
                    *runs.entry(pair).or_insert(0) += if side.from == pair.low { 1 } else { -1 };
                }
            }
        }
        runs.retain(|_, run| *run != 0);
        Outline { runs }
    }

    /// The outline run the other way.
    fn turned(mut self) -> Outline {
        for run in self.runs.values_mut() {
            *run = -*run;
        }
        self
    }

    /// The sides the filling of the outline has along it: each run the other way than the triangles beside it, so the
    /// filling lies on the left of them all.
    fn sides(&self) -> Vec<Link> {
        let mut sides = Vec::with_capacity(self.runs.len());
        for (pair, run) in &self.runs {
            let back = Link { from: pair.high, to: pair.low };
            let side = if *run > 0 { back } else { Link { from: back.to, to: back.from } };
            sides.extend((0..run.unsigned_abs()).map(|_| side));
        }
        sides
    }
}

/// The filling of an outline, counter-clockwise about the normal of the plane.
struct Cap {
    triangles: Vec<[usize; 3]>,
    /// The walks along the outline that did not close.
    unclosed: usize,
}

impl Cap {
    /// The filling of `outline`, its nodes laid flat by `flat`; a loop no wider than `near` is filled from one corner.
    fn over(outline: &Outline, flat: impl Fn(usize) -> Point2, near: f64) -> Cap {
        let Walked { loops, unclosed } = walked(&outline.sides(), &flat);
        let mut triangles = Vec::new();
        let mut wide: Vec<Vec<usize>> = Vec::new();
        let mut rings: Vec<Vec<Point2>> = Vec::new();
        for nodes in loops {
            let ring: Vec<Point2> = nodes.iter().map(|&node| flat(node)).collect();
            if encloses(&ring, near) {
                wide.push(nodes);
                rings.push(ring);
            } else {
                keep(&mut triangles, &nodes);
            }
        }
        for region in nest(&rings) {
            // the material lies on the left of an outline and of its holes alike; a shell run through another one breaks
            // that, and each of its loops is filled by itself
            let faces =
                ring_area(&rings[region.outer]) > 0.0 && region.holes.iter().all(|&hole| ring_area(&rings[hole]) < 0.0);
            let holes: Vec<Vec<Point2>> = region.holes.iter().map(|&hole| rings[hole].clone()).collect();
            let whole = faces.then(|| triangulate_every_corner(&rings[region.outer], &holes).ok()).flatten();
            if let Some(made) = whole {
                let node = |ring: Ring, index: usize| match ring {
                    Ring::Outer => wide[region.outer][index],
                    Ring::Hole { index: hole } => wide[region.holes[hole]][index],
                };
                triangles
                    .extend(made.iter().map(|t| t.corners.map(|corner| node(corner.from.ring, corner.from.index))));
                continue;
            }
            for alone in region.holes.iter().chain([&region.outer]) {
                fill_alone(&mut triangles, &Loop { nodes: &wide[*alone], ring: &rings[*alone] });
            }
        }
        Cap { triangles, unclosed }
    }
}

/// A loop of an outline: its nodes, and where they lie.
struct Loop<'a> {
    nodes: &'a [usize],
    ring: &'a [Point2],
}

/// The loop filled by itself, faced as it runs; one crossing itself is filled from its first corner, over itself in
/// places and closed all the same.
fn fill_alone(triangles: &mut Vec<[usize; 3]>, alone: &Loop<'_>) {
    let Ok(made) = triangulate_every_corner(alone.ring, &[]) else {
        keep(triangles, alone.nodes);
        return;
    };
    let faces_up = ring_area(alone.ring) > 0.0;
    triangles.extend(made.iter().map(|t: &Triangle2| {
        let [first, second, third] = t.corners.map(|corner| alone.nodes[corner.from.index]);
        if faces_up { [first, second, third] } else { [first, third, second] }
    }));
}

/// The loops of an outline.
struct Walked {
    loops: Vec<Vec<usize>>,
    unclosed: usize,
}

/// The sides still to walk, by the node each leaves.
struct Leaving<'a> {
    sides: &'a [Link],
    of: FxHashMap<usize, Vec<usize>>,
}

impl Leaving<'_> {
    /// The side to go on by from the end of `came`, taken: the first met turning clockwise from the way back, so what
    /// lies on the left of the walk is one piece and loops touching at a node do not run through one another.
    fn next(&mut self, came: Link, flat: &impl Fn(usize) -> Point2) -> Option<Link> {
        let here = flat(came.to);
        let heading = |node: usize| (flat(node) - here).heading().to_radians();
        let back = heading(came.from);
        let turned = |side: usize| {
            let turn = (back - heading(self.sides[side].to)).rem_euclid(core::f64::consts::TAU);
            if turn > 0.0 { turn } else { core::f64::consts::TAU }
        };
        let list = self.of.get(&came.to)?;
        let place = (0..list.len()).min_by(|&a, &b| turned(list[a]).total_cmp(&turned(list[b])))?;
        self.of.get_mut(&came.to).map(|list| self.sides[list.swap_remove(place)])
    }

    /// The walk from `node` on, until it comes back there or can go no further; `None` when nothing leaves it.
    fn walk(&mut self, node: usize, flat: &impl Fn(usize) -> Point2) -> Option<Walk> {
        let leaving = self.of.get_mut(&node).filter(|list| !list.is_empty())?;
        let mut side = self.sides[leaving.swap_remove(0)];
        let mut nodes = vec![node];
        while side.to != node {
            nodes.push(side.to);
            let Some(next) = self.next(side, flat) else { return Some(Walk { nodes, end: WalkEnd::Open }) };
            side = next;
        }
        Some(Walk { nodes, end: WalkEnd::Closed })
    }
}

/// A walk along an outline.
struct Walk {
    nodes: Vec<usize>,
    end: WalkEnd,
}

/// How a walk ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum WalkEnd {
    Closed,
    Open,
}

/// THE SIDES WALKED INTO LOOPS: first from the nodes more sides leave than come to, where the mesh itself is open and
/// no walk closes, then from the nodes one side leaves, then from those where loops touch.
fn walked(sides: &[Link], flat: &impl Fn(usize) -> Point2) -> Walked {
    let mut leaving = Leaving { sides, of: FxHashMap::default() };
    let mut over: BTreeMap<usize, i64> = BTreeMap::new();
    for (at, side) in sides.iter().enumerate() {
        leaving.of.entry(side.from).or_default().push(at);
        *over.entry(side.from).or_insert(0) += 1;
        *over.entry(side.to).or_insert(0) -= 1;
    }
    let single = |node: &usize| leaving.of.get(node).is_some_and(|list| list.len() == 1);
    let open = over.iter().flat_map(|(&node, &count)| (0..count.max(0)).map(move |_| node));
    let starts: Vec<usize> = open
        .chain(over.keys().copied().filter(single))
        .chain(over.keys().copied().filter(|node| !single(node)))
        .collect();
    let mut found = Walked { loops: Vec::new(), unclosed: 0 };
    for node in starts {
        while let Some(walk) = leaving.walk(node, flat) {
            match walk.end {
                WalkEnd::Closed => found.loops.push(walk.nodes),
                WalkEnd::Open => found.unclosed += 1,
            }
        }
    }
    found
}

/// The mesh of `triangles`, holding the nodes they stand on and no other.
fn mesh_of(nodes: &[Node], triangles: &[[usize; 3]]) -> Result<Mesh, MeshRefusal> {
    let mut place: Vec<Option<u32>> = vec![None; nodes.len()];
    let mut verts: Vec<Point3> = Vec::new();
    let mut tris = Vec::with_capacity(triangles.len());
    let too_many = MeshRefusal::TooManyVertices { count: nodes.len() };
    for corners in triangles {
        let mut placed = [0; 3];
        for (slot, &node) in placed.iter_mut().zip(corners) {
            *slot = if let Some(at) = place[node] {
                at
            } else {
                let at = u32::try_from(verts.len()).map_err(|_| too_many)?;
                verts.push(nodes[node].at);
                place[node] = Some(at);
                at
            };
        }
        tris.push(Triangle::from(placed));
    }
    Mesh::new(verts, tris)
}
