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
    pub fn build(boxes: &[Span3]) -> Bvh {
        let mut order: Vec<u32> = (0..boxes.len()).map(qymcad_value::count32).collect();
        let mut nodes: Vec<BvhNode> = Vec::new();
        let Some(all) = boxes.iter().copied().reduce(Span3::union) else { return Bvh::default() };
        nodes.push(BvhNode { bounds: all, content: Content::Leaf { first: 0, count: 0 } });
        let mut todo = vec![Range { node: 0, first: 0, end: boxes.len() }];
        while let Some(range) = todo.pop() {
            let entries = &mut order[range.first..range.end];
            let bounds = entries.iter().map(|e| boxes[place(*e)]).reduce(Span3::union).unwrap_or(all);
            if entries.len() <= LEAF {
                nodes[range.node] = BvhNode {
                    bounds,
                    content: Content::Leaf {
                        first: qymcad_value::count32(range.first),
                        count: qymcad_value::count32(entries.len()),
                    },
                };
                continue;
            }
            let centres = span_of(entries.iter().map(|e| centre(&boxes[place(*e)]))).unwrap_or(bounds);
            let size = centres.max - centres.min;
            let along = |p: Point3| {
                if size.x >= size.y && size.x >= size.z {
                    p.x
                } else if size.y >= size.z {
                    p.y
                } else {
                    p.z
                }
            };
            let half = entries.len() / 2;
            entries.select_nth_unstable_by(half, |a, b| {
                along(centre(&boxes[place(*a)])).total_cmp(&along(centre(&boxes[place(*b)])))
            });
            let left = nodes.len();
            let right = left + 1;
            let placeholder = BvhNode { bounds, content: Content::Leaf { first: 0, count: 0 } };
            nodes.push(placeholder);
            nodes.push(placeholder);
            nodes[range.node] = BvhNode {
                bounds,
                content: Content::Split { left: qymcad_value::count32(left), right: qymcad_value::count32(right) },
            };
            let middle = range.first + half;
            todo.push(Range { node: left, first: range.first, end: middle });
            todo.push(Range { node: right, first: middle, end: range.end });
        }
        Bvh { nodes, order }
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
        let mut stack: Vec<Waiting> = Vec::with_capacity(32);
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
                    let (one, other) = (waiting(left), waiting(right));
                    let (near, far) = if one.most >= other.most { (one, other) } else { (other, one) };
                    stack.extend([far, near].into_iter().filter(|child| child.most > best));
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
