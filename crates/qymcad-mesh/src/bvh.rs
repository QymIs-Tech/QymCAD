//! The bounding volume hierarchy of the program: over the items of a scene, over the triangles and the edge segments of
//! a block of it, and over the triangles of a part a cutter is dropped onto. The one job owned here is "find what a
//! ray, a reach or a cutter can meet without walking everything".
//!
//! Built top down, each node split at the median of its entries' centres along the longest side of their box, so the
//! depth is the logarithm of the count and no input shape makes it degenerate. A leaf holds at most [`LEAF`] entries.
//! A ray walks the nearer child first and skips every box that starts past the nearest hit found, so a click on a
//! scene of 138 bodies and half a million triangles tests tens of boxes and a handful of triangles, not every one.
//! The walk for the highest ([`Bvh::walk_highest`]) skips every box that may not come over the highest found.

use qymcad_math::{Box3, Placement, Point3, Span3, Vec3, tol};
use qymcad_threads::ThreadBudget;

/// The most entries a leaf holds. Four keeps a leaf within a cache line of indices and the tree shallow; at one, the
/// tree doubles in nodes for no fewer triangle tests.
const LEAF: usize = 4;

/// A bounding volume hierarchy over a list of boxes. The entries are named by their place in that list.
#[derive(Clone, Debug, Default)]
pub struct Bvh {
    nodes: Vec<BvhNode>,
    order: Vec<u32>,
}

/// One node: its box and what it holds.
#[derive(Clone, Copy, Debug)]
struct BvhNode {
    bounds: Span3,
    content: Content,
}

/// What a node holds.
#[derive(Clone, Copy, Debug)]
enum Content {
    /// Entries `order[first .. first + count]`.
    Leaf { first: u32, count: u32 },
    /// Two children.
    Split { left: u32, right: u32 },
}

/// A line walked by a ray query: its origin, its direction, and where along it the query starts.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    /// Where `t = 0` stands.
    pub origin: Point3,
    /// The direction, of length one.
    pub dir: Vec3,
    /// The least `t` taken: minus infinity for a whole line (an orthographic view, whose ray starts in the plane of
    /// the centre and reaches parts in front of it), the near plane for a ray from an eye.
    pub from: f64,
}

impl Line {
    /// The line carried by `by`: a rigid placement keeps the length of its direction, so a point at `t` along it is
    /// the point at `t` along the line carried.
    #[must_use]
    pub fn moved(self, by: Placement) -> Line {
        Line { origin: by.point(self.origin), dir: by.rotation.apply(self.dir), from: self.from }
    }
}

/// How much was looked at to answer a question: nodes of the hierarchies walked and triangles or segments tested.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Visited {
    /// Nodes of the hierarchies, of the scene and of the blocks.
    pub nodes: u32,
    /// Triangles or segments tested.
    pub tests: u32,
}

/// What a walk for the highest starts from and stops at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HighestAsk {
    /// Nothing at or under this is looked for.
    pub over: f64,
    /// The first value over this ends the walk: infinity for the highest of all.
    pub enough: f64,
}

/// A node waiting to be walked, and the most anything in it may come to.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    node: u32,
    most: f64,
}

/// How many boxes wait at once in a hierarchy of a million entries, with room to spare: a box more for every level
/// walked down.
const WAITING_HELD: usize = 32;

/// The nodes waiting to be walked, the last to come first out. The first of them are held in place: a relief asks tens
/// of millions of walks, and a list taken from the memory for each cost as much as a box of every walk.
struct WaitingBoxes {
    held: [Waiting; WAITING_HELD],
    count: usize,
    /// Those past the held ones.
    past: Vec<Waiting>,
}

impl WaitingBoxes {
    /// None waiting.
    fn none() -> WaitingBoxes {
        WaitingBoxes { held: [Waiting { node: 0, most: 0.0 }; WAITING_HELD], count: 0, past: Vec::new() }
    }

    fn push(&mut self, waiting: Waiting) {
        if let Some(slot) = self.held.get_mut(self.count) {
            *slot = waiting;
            self.count += 1;
        } else {
            self.past.push(waiting);
        }
    }

    /// The two halves of a box, the one that may come higher to be walked first; one that may not come over `best` is
    /// not walked.
    fn push_halves(&mut self, halves: [Waiting; 2], best: f64) {
        let [one, other] = halves;
        let halves = if one.most >= other.most { [other, one] } else { [one, other] };
        for half in halves {
            if half.most > best {
                self.push(half);
            }
        }
    }

    fn pop(&mut self) -> Option<Waiting> {
        if let Some(last) = self.past.pop() {
            return Some(last);
        }
        self.count = self.count.checked_sub(1)?;
        self.held.get(self.count).copied()
    }
}

/// One axis of a box against a line.
struct Slab {
    origin: f64,
    dir: f64,
    low: f64,
    high: f64,
}

/// A range of a list, being split.
struct Range {
    node: usize,
    first: usize,
    end: usize,
}

/// An entry being placed: where the centre of its box stands, and its place in the list of the boxes. The centres stand
/// in the order they are split in, so a split reads along memory and not across the list of the boxes.
#[derive(Clone, Copy)]
struct Placed {
    centre: Point3,
    item: u32,
}

/// Entries a hierarchy is grown over, and where the first of them stands among all.
struct Growing<'e> {
    entries: &'e mut [Placed],
    first: usize,
}

/// The two halves of [`Growing::halved`].
struct Halves<'e> {
    low: Growing<'e>,
    high: Growing<'e>,
}

/// A part of the entries and the node it is grown under.
struct Part<'e> {
    node: usize,
    growing: Growing<'e>,
}

/// The halves of a part and the node it is grown under.
struct Halved<'e> {
    node: usize,
    halves: Halves<'e>,
}

/// The nodes grown over a part, the first its root, and the node it is grown under.
struct GrownPart {
    node: usize,
    nodes: Vec<BvhNode>,
}

/// What the parts of a hierarchy are grown on, and how many they are at least.
#[derive(Clone, Copy)]
struct PartsOn<'a> {
    threads: &'a ThreadBudget,
    parts: usize,
}

/// How many parts a thread is given by [`Bvh::build_on`]: parts of one length take unlike times, and a thread done
/// with its own takes another.
const PARTS_A_THREAD: usize = 2;
/// The fewest entries a part of [`Bvh::build_on`] is worth a thread for: a thousand entries grow in half a millisecond.
const PART_LEAST: usize = 1024;
/// The box of a node before what it holds is known.
const NOWHERE: Span3 = Span3 { min: Point3::ORIGIN, max: Point3::ORIGIN };

/// The entries of `boxes`, in their order.
fn placed(boxes: &[Span3]) -> Vec<Placed> {
    let items = 0..qymcad_value::count32(boxes.len());
    items.zip(boxes).map(|(item, span)| Placed { centre: centre(span), item }).collect()
}

/// The content of a node split into the nodes at `left` and after it.
fn split_at(left: usize) -> Content {
    Content::Split { left: qymcad_value::count32(left), right: qymcad_value::count32(left.saturating_add(1)) }
}

/// Parts `entries` at the median of their centres along the longest side of the box of the centres; how many stand in
/// the lower half.
fn part_at_median(entries: &mut [Placed]) -> usize {
    let half = entries.len() / 2;
    let Some(centres) = span_of(entries.iter().map(|entry| entry.centre)) else { return half };
    let size = centres.max - centres.min;
    if size.x >= size.y && size.x >= size.z {
        entries.select_nth_unstable_by(half, |a, b| a.centre.x.total_cmp(&b.centre.x));
    } else if size.y >= size.z {
        entries.select_nth_unstable_by(half, |a, b| a.centre.y.total_cmp(&b.centre.y));
    } else {
        entries.select_nth_unstable_by(half, |a, b| a.centre.z.total_cmp(&b.centre.z));
    }
    half
}

impl<'e> Growing<'e> {
    /// The entries parted at their median ([`part_at_median`]).
    fn halved(self) -> Halves<'e> {
        let half = part_at_median(self.entries);
        let (low, high) = self.entries.split_at_mut(half);
        Halves {
            low: Growing { entries: low, first: self.first },
            high: Growing { entries: high, first: self.first.saturating_add(half) },
        }
    }
}

impl BvhNode {
    /// The node with the nodes it names standing `by` further.
    fn further(self, by: u32) -> BvhNode {
        let content = match self.content {
            Content::Leaf { first, count } => Content::Leaf { first, count },
            Content::Split { left, right } => {
                Content::Split { left: left.saturating_add(by), right: right.saturating_add(by) }
            }
        };
        BvhNode { content, ..self }
    }
}

/// THE NODES OVER `growing`, the first the root, each split at the median of its entries and every child after its
/// parent, so one pass from the end gives every node the box of its children.
fn grown(growing: Growing<'_>, boxes: &[Span3]) -> Vec<BvhNode> {
    let Growing { entries, first } = growing;
    let mut nodes: Vec<BvhNode> = Vec::new();
    if entries.is_empty() {
        return nodes;
    }
    let empty = BvhNode { bounds: NOWHERE, content: Content::Leaf { first: 0, count: 0 } };
    nodes.push(empty);
    let mut todo = vec![Range { node: 0, first: 0, end: entries.len() }];
    while let Some(range) = todo.pop() {
        let own = &mut entries[range.first..range.end];
        if own.len() <= LEAF {
            let bounds = own.iter().map(|entry| boxes[place(entry.item)]).reduce(Span3::union).unwrap_or(NOWHERE);
            let content = Content::Leaf {
                first: qymcad_value::count32(first.saturating_add(range.first)),
                count: qymcad_value::count32(own.len()),
            };
            nodes[range.node] = BvhNode { bounds, content };
            continue;
        }
        let middle = range.first + part_at_median(own);
        let left = nodes.len();
        nodes.extend([empty, empty]);
        nodes[range.node].content = split_at(left);
        todo.push(Range { node: left, first: range.first, end: middle });
        todo.push(Range { node: left + 1, first: middle, end: range.end });
    }
    for at in (0..nodes.len()).rev() {
        if let Content::Split { left, right } = nodes[at].content {
            nodes[at].bounds = nodes[place(left)].bounds.union(nodes[place(right)].bounds);
        }
    }
    nodes
}

/// The box of some points ([`Box3::of_points`], a point not finite left out); `None` for none.
pub fn span_of(points: impl IntoIterator<Item = Point3>) -> Option<Span3> {
    match Box3::of_points(points) {
        Box3::Spanned(span) => Some(span),
        Box3::Empty => None,
    }
}

/// The centre of a box.
fn centre(span: &Span3) -> Point3 {
    span.min.lerp(span.max, 0.5)
}

/// A `u32` place as an index.
fn place(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

impl Bvh {
    /// The hierarchy of `boxes`.
    #[must_use]
    pub fn build(boxes: &[Span3]) -> Bvh {
        let mut entries = placed(boxes);
        let nodes = grown(Growing { entries: &mut entries, first: 0 }, boxes);
        Bvh { nodes, order: entries.iter().map(|entry| entry.item).collect() }
    }

    /// [`Bvh::build`] ON `threads`: the first splits one level after another, the halves of a level side by side, and
    /// every part they leave grown on a thread of its own. It answers every walk as the one built on one thread does.
    /// The boxes of 1 101 709 triangles took 740 ms on one thread, in the frame a relief was landed in.
    #[must_use]
    pub fn build_on(boxes: &[Span3], threads: &ThreadBudget) -> Bvh {
        let parts = threads.threads().get().saturating_mul(PARTS_A_THREAD);
        if parts < 2 || boxes.len() < parts.saturating_mul(PART_LEAST) {
            return Bvh::build(boxes);
        }
        Bvh::grown_on(boxes, PartsOn { threads, parts }).unwrap_or_else(|| Bvh::build(boxes))
    }

    /// The hierarchy of `boxes` grown in the parts of `on`; `None` where the work of a part unwound.
    fn grown_on(boxes: &[Span3], on: PartsOn<'_>) -> Option<Bvh> {
        let PartsOn { threads, parts } = on;
        let mut entries = placed(boxes);
        let empty = BvhNode { bounds: NOWHERE, content: Content::Leaf { first: 0, count: 0 } };
        let mut nodes = vec![empty];
        // the parts of the level, each with the node it is grown under
        let mut level = vec![Part { node: 0, growing: Growing { entries: &mut entries, first: 0 } }];
        while level.len() < parts {
            let halves = threads.map(level, |part| Halved { node: part.node, halves: part.growing.halved() });
            level = Vec::with_capacity(halves.len().saturating_mul(2));
            for halved in halves {
                let Halved { node, halves: Halves { low, high } } = halved.ok()?;
                let left = nodes.len();
                nodes.extend([empty, empty]);
                nodes[node].content = split_at(left);
                level.push(Part { node: left, growing: low });
                level.push(Part { node: left + 1, growing: high });
            }
        }
        let grown_parts = threads.map(level, |part| GrownPart { node: part.node, nodes: grown(part.growing, boxes) });
        let top = nodes.len();
        for grown_part in grown_parts {
            let GrownPart { node, nodes: part } = grown_part.ok()?;
            // the root of the part takes the place kept for it; the rest stand after what is laid already
            let by = qymcad_value::count32(nodes.len().saturating_sub(1));
            let mut part = part.into_iter().map(|one| one.further(by));
            if let Some(root) = part.next() {
                nodes[node] = root;
            }
            nodes.extend(part);
        }
        for at in (0..top).rev() {
            if let Content::Split { left, right } = nodes[at].content {
                nodes[at].bounds = nodes[place(left)].bounds.union(nodes[place(right)].bounds);
            }
        }
        Some(Bvh { nodes, order: entries.iter().map(|entry| entry.item).collect() })
    }

    /// The box of everything in it; `None` when it holds nothing.
    #[must_use]
    pub fn bounds(&self) -> Option<Span3> {
        self.nodes.first().map(|n| n.bounds)
    }

    /// Walks the boxes `line` meets, nearer first, and asks `visit` of each entry met; `visit` answers the `t` of a
    /// hit it took, and no box starting past the nearest hit taken is walked. Returns the nearest `t` taken.
    pub fn walk_ray(
        &self,
        line: &Line,
        visited: &mut Visited,
        visit: &mut dyn FnMut(u32, f64, &mut Visited) -> Option<f64>,
    ) -> Option<f64> {
        let mut best: Option<f64> = None;
        let mut stack: Vec<u32> = Vec::new();
        if !self.nodes.is_empty() {
            stack.push(0);
        }
        while let Some(at) = stack.pop() {
            let node = self.nodes[place(at)];
            visited.nodes = visited.nodes.saturating_add(1);
            let limit = best.unwrap_or(f64::INFINITY);
            match entry(&node.bounds, line) {
                Some(t) if t <= limit => {}
                Some(_) | None => continue,
            }
            match node.content {
                Content::Leaf { first, count } => {
                    for &item in &self.order[place(first)..place(first.saturating_add(count))] {
                        let limit = best.unwrap_or(f64::INFINITY);
                        if let Some(t) = visit(item, limit, visited)
                            && t <= limit
                        {
                            best = Some(t);
                        }
                    }
                }
                Content::Split { left, right } => {
                    let near_of = |child: u32| entry(&self.nodes[place(child)].bounds, line);
                    match (near_of(left), near_of(right)) {
                        (Some(a), Some(b)) if a <= b => {
                            stack.push(right);
                            stack.push(left);
                        }
                        (Some(_), Some(_)) => {
                            stack.push(left);
                            stack.push(right);
                        }
                        (Some(_), None) => stack.push(left),
                        (None, Some(_)) => stack.push(right),
                        (None, None) => {}
                    }
                }
            }
        }
        best
    }

    /// Walks every box `near` accepts and hands `visit` every entry of the leaves reached.
    pub fn walk_near(&self, near: &dyn Fn(&Span3) -> bool, visited: &mut Visited, visit: &mut dyn FnMut(u32)) {
        let mut stack: Vec<u32> = Vec::new();
        if !self.nodes.is_empty() {
            stack.push(0);
        }
        while let Some(at) = stack.pop() {
            let node = self.nodes[place(at)];
            visited.nodes = visited.nodes.saturating_add(1);
            if !near(&node.bounds) {
                continue;
            }
            match node.content {
                Content::Leaf { first, count } => {
                    for &item in &self.order[place(first)..place(first.saturating_add(count))] {
                        visit(item);
                    }
                }
                Content::Split { left, right } => {
                    stack.push(right);
                    stack.push(left);
                }
            }
        }
    }

    /// THE HIGHEST OF THE ENTRIES by `value`, over `ask.over`: `most` answers the most any entry of a box may come to,
    /// `value` what an entry comes to given the highest so far (anything not over it is passed over). The box that may
    /// come higher is walked first and one that may not come over the highest found is not walked, so of a field of
    /// half a million triangles a few tens are tried. `None` where none is over `ask.over`.
    pub fn walk_highest(
        &self,
        ask: HighestAsk,
        most: impl Fn(&Span3) -> f64,
        mut value: impl FnMut(u32, f64) -> f64,
    ) -> Option<f64> {
        let mut best = ask.over;
        let mut stack = WaitingBoxes::none();
        if let Some(root) = self.nodes.first() {
            stack.push(Waiting { node: 0, most: most(&root.bounds) });
        }
        while let Some(at) = stack.pop() {
            if at.most <= best {
                continue;
            }
            match self.nodes[place(at.node)].content {
                Content::Leaf { first, count } => {
                    for &item in &self.order[place(first)..place(first.saturating_add(count))] {
                        best = best.max(value(item, best));
                        if best > ask.enough {
                            return Some(best);
                        }
                    }
                }
                Content::Split { left, right } => {
                    let waiting = |node: u32| Waiting { node, most: most(&self.nodes[place(node)].bounds) };
                    stack.push_halves([waiting(left), waiting(right)], best);
                }
            }
        }
        (best > ask.over).then_some(best)
    }

    /// The hierarchy with its entries numbered as its leaves hold them, and the list to lay them by: a leaf of a list
    /// laid so is read along it, not across it.
    #[must_use]
    pub fn straightened(self) -> Straightened {
        let along = (0..self.order.len()).map(qymcad_value::count32).collect();
        Straightened { tree: Bvh { nodes: self.nodes, order: along }, order: self.order }
    }
}

/// Where `line` enters the box, at or after its start; `None` when it misses it.
#[must_use]
pub fn entry(span: &Span3, line: &Line) -> Option<f64> {
    let slabs = [
        Slab { origin: line.origin.x, dir: line.dir.x, low: span.min.x, high: span.max.x },
        Slab { origin: line.origin.y, dir: line.dir.y, low: span.min.y, high: span.max.y },
        Slab { origin: line.origin.z, dir: line.dir.z, low: span.min.z, high: span.max.z },
    ];
    let mut near = line.from;
    let mut far = f64::INFINITY;
    for slab in slabs {
        if slab.dir.abs() < tol::DIRECTION {
            if slab.origin < slab.low || slab.origin > slab.high {
                return None;
            }
            continue;
        }
        let first = (slab.low - slab.origin) / slab.dir;
        let second = (slab.high - slab.origin) / slab.dir;
        near = near.max(first.min(second));
        far = far.min(first.max(second));
        if near > far {
            return None;
        }
    }
    Some(near)
}

/// A hierarchy whose entries are numbered in the order of its leaves ([`Bvh::straightened`]).
#[derive(Clone, Debug)]
pub struct Straightened {
    /// The hierarchy.
    pub tree: Bvh,
    /// Which entry of the list it was built of stands at each place of the new one.
    pub order: Vec<u32>,
}
