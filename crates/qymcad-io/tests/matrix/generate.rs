//! The generators of the io matrix: seeded trees of pieces and groups over the whole range a mesh file carries
//! (depth, placements, colours, names in other alphabets and with the characters a markup escapes), and the one
//! comparison of a tree written with the tree read back, by what the format keeps ([`Keeps`]).

use proptest::prelude::*;
use proptest::test_runner::{Config, TestCaseError, TestRunner};
use qymcad_io::{
    ColourHold, FileUnitSeen, FormatId, Holds, Keeps, MeshNode, MeshPiece, MeshTree, NodeContent, TreeIndex,
};
use qymcad_math::{Placement, Point3, Rgb, Rotation3, Vec3};
use qymcad_mesh::{Mesh, Triangle, Triangle3};

/// How many generated cases a check draws: a few on every change, many before a release. The tier is the run's
/// (`QYMCAD_TIER`), read the way the harness reads it.
pub(crate) fn cases(fast: u32) -> u32 {
    match std::env::var("QYMCAD_TIER").ok().as_deref() {
        Some("full" | "time") => fast.saturating_mul(4),
        Some("release") => fast.saturating_mul(32),
        Some(_) | None => fast,
    }
}

/// Runs `check` over `strategy` for `cases` cases; a failure is shrunk and the check panics naming it.
pub(crate) fn run_generated<S: Strategy>(
    what: &str,
    strategy: &S,
    cases: u32,
    check: impl Fn(S::Value) -> Result<(), TestCaseError>,
) where
    S::Value: std::fmt::Debug,
{
    let config = Config { cases, failure_persistence: None, ..Config::default() };
    let mut runner = TestRunner::new(config);
    if let Err(failure) = runner.run(strategy, check) {
        panic!("{what}: {failure}");
    }
}

/// Words names are made of: other alphabets, spaces inside, and every character XML escapes.
const NAME_WORDS: [&str; 10] =
    ["Bolt", "Гайка", "Wheel & axle", "a<b>c", "say \"hi\"", "it's", "Ось 7", "部品", "naïve café", "Plate"];

/// A solid a piece is drawn as.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Solid {
    /// Four triangles.
    Tetra,
    /// Twelve triangles.
    Block,
}

/// A piece drawn: its solid, where its corner is, how big it is, its colours.
#[derive(Clone, Debug)]
pub(crate) struct PieceDraw {
    solid: Solid,
    corner: Vec3,
    size: f64,
    colour: Rgb,
    /// Colours of the triangles, picked by number among the piece's own and two others; empty for none.
    own: Vec<u8>,
    second: Rgb,
    third: Rgb,
}

/// What a drawn node is.
#[derive(Clone, Debug)]
pub(crate) enum What {
    /// A group.
    Group,
    /// A piece.
    Piece(PieceDraw),
    /// The piece of an earlier node again, picked by number among the pieces before it.
    Repeat { pick: usize },
}

/// One node drawn.
#[derive(Clone, Debug)]
pub(crate) struct NodeDraw {
    /// The group it stands in, picked by number among the top and the groups before it.
    holder: usize,
    what: What,
    /// The turn of its place, as a rotation vector (axis times angle in radians).
    turn: Vec3,
    shift: Vec3,
    word: usize,
}

/// Whether the pieces of a tree carry colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Colouring {
    /// No colour anywhere.
    Plain,
    /// A colour on every piece, and some triangles of their own colour.
    Coloured,
}

/// A tree drawn.
#[derive(Clone, Debug)]
pub(crate) struct TreeDraw {
    /// A piece at the top, so no tree is empty.
    pub(crate) first: PieceDraw,
    pub(crate) nodes: Vec<NodeDraw>,
    pub(crate) colouring: Colouring,
}

fn rgb() -> impl Strategy<Value = Rgb> {
    (any::<u8>(), any::<u8>(), any::<u8>()).prop_map(|(r, g, b)| Rgb { r, g, b })
}

fn vec3(reach: f64) -> impl Strategy<Value = Vec3> {
    (-reach..reach, -reach..reach, -reach..reach).prop_map(|(x, y, z)| Vec3 { x, y, z })
}

fn piece_draw() -> impl Strategy<Value = PieceDraw> {
    let solid = prop_oneof![Just(Solid::Tetra), Just(Solid::Block)];
    let own = prop_oneof![Just(Vec::new()), proptest::collection::vec(0u8..3, 12)];
    (solid, vec3(200.0), 0.5f64..80.0, rgb(), own, rgb(), rgb()).prop_map(|(solid, corner, size, colour, own, a, b)| {
        PieceDraw { solid, corner, size, colour, own, second: a, third: b }
    })
}

fn node_draw() -> impl Strategy<Value = NodeDraw> {
    let what = prop_oneof![
        2 => Just(What::Group),
        5 => piece_draw().prop_map(What::Piece),
        1 => any::<usize>().prop_map(|pick| What::Repeat { pick }),
    ];
    let turn = prop_oneof![Just(Vec3::ZERO), vec3(std::f64::consts::PI)];
    (any::<usize>(), what, turn, vec3(300.0), 0..NAME_WORDS.len())
        .prop_map(|(holder, what, turn, shift, word)| NodeDraw { holder, what, turn, shift, word })
}

/// Trees of one to `most` nodes.
pub(crate) fn tree_draw(most: usize) -> impl Strategy<Value = TreeDraw> {
    let colouring = prop_oneof![Just(Colouring::Plain), Just(Colouring::Coloured)];
    (piece_draw(), proptest::collection::vec(node_draw(), 0..most), colouring)
        .prop_map(|(first, nodes, colouring)| TreeDraw { first, nodes, colouring })
}

/// The corners and triangles of a solid.
fn solid_mesh(draw: &PieceDraw) -> Mesh {
    let s = draw.size;
    let at = |x: f64, y: f64, z: f64| Point3::from_vec(Vec3 { x: x * s, y: y * s, z: z * s } + draw.corner);
    let parts = match draw.solid {
        Solid::Tetra => SolidParts {
            verts: vec![at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(0.0, 1.0, 0.0), at(0.0, 0.0, 1.0)],
            tris: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        },
        Solid::Block => SolidParts {
            verts: vec![
                at(0.0, 0.0, 0.0),
                at(1.0, 0.0, 0.0),
                at(1.0, 1.0, 0.0),
                at(0.0, 1.0, 0.0),
                at(0.0, 0.0, 1.0),
                at(1.0, 0.0, 1.0),
                at(1.0, 1.0, 1.0),
                at(0.0, 1.0, 1.0),
            ],
            tris: vec![
                [0, 2, 1],
                [0, 3, 2],
                [4, 5, 6],
                [4, 6, 7],
                [0, 1, 5],
                [0, 5, 4],
                [1, 2, 6],
                [1, 6, 5],
                [2, 3, 7],
                [2, 7, 6],
                [3, 0, 4],
                [3, 4, 7],
            ],
        },
    };
    Mesh::new(parts.verts, parts.tris.into_iter().map(Triangle::from).collect()).expect("a solid")
}

/// The corners of a solid and its triangles by the places of their corners.
struct SolidParts {
    verts: Vec<Point3>,
    tris: Vec<[u32; 3]>,
}

/// The piece of a draw, coloured as the tree is.
fn piece_of(draw: &PieceDraw, colouring: Colouring) -> MeshPiece {
    let mesh = solid_mesh(draw);
    if colouring == Colouring::Plain {
        return MeshPiece { mesh, colour: None, triangle_colours: Vec::new() };
    }
    let palette = [draw.colour, draw.second, draw.third];
    let count = mesh.triangles().len();
    let triangle_colours = if draw.own.is_empty() {
        Vec::new()
    } else {
        draw.own.iter().take(count).map(|k| Some(palette[usize::from(*k)])).collect()
    };
    MeshPiece { mesh, colour: Some(draw.colour), triangle_colours }
}

/// The tree of a draw: every name told apart by its number, every group left holding no piece taken out (a file
/// keeps no empty group).
pub(crate) fn tree_of(draw: &TreeDraw) -> MeshTree {
    let mut nodes = vec![MeshNode {
        name: Some("First".to_owned()),
        parent: None,
        place: Placement::IDENTITY,
        content: NodeContent::Piece(piece_of(&draw.first, draw.colouring)),
    }];
    let mut groups: Vec<usize> = Vec::new();
    let mut pieces: Vec<usize> = vec![0];
    for (k, d) in draw.nodes.iter().enumerate() {
        let holder = d.holder % (groups.len() + 1);
        let parent = holder.checked_sub(1).and_then(|g| groups.get(g)).map(|place| TreeIndex { place: *place });
        let place = Placement { rotation: Rotation3::of_vector(d.turn), shift: d.shift };
        let content = match &d.what {
            What::Group => NodeContent::Group,
            What::Piece(p) => NodeContent::Piece(piece_of(p, draw.colouring)),
            What::Repeat { pick } => match pieces.get(pick % pieces.len().max(1)) {
                Some(of) => NodeContent::Repeat { of: TreeIndex { place: *of } },
                None => continue,
            },
        };
        let here = nodes.len();
        match content {
            NodeContent::Group => groups.push(here),
            NodeContent::Piece(_) => pieces.push(here),
            NodeContent::Repeat { .. } => {}
        }
        nodes.push(MeshNode { name: Some(format!("{} {k}", NAME_WORDS[d.word])), parent, place, content });
    }
    MeshTree::new(without_empty_groups(nodes), FileUnitSeen::NotStated).expect("a generated tree")
}

/// The nodes with every group that holds no piece below it taken out, the places renumbered.
fn without_empty_groups(nodes: Vec<MeshNode>) -> Vec<MeshNode> {
    let mut holds = vec![false; nodes.len()];
    for (place, node) in nodes.iter().enumerate().rev() {
        let full = holds[place] || !matches!(node.content, NodeContent::Group);
        if full && let Some(parent) = node.parent {
            holds[parent.place] = true;
        }
        holds[place] = full;
    }
    let mut new_place: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut out: Vec<MeshNode> = Vec::new();
    for (place, mut node) in nodes.into_iter().enumerate() {
        if !holds[place] {
            continue;
        }
        node.parent = node.parent.and_then(|p| new_place[p.place]).map(|place| TreeIndex { place });
        if let NodeContent::Repeat { of } = node.content {
            let of = new_place[of.place].expect("a repeated piece stays");
            node.content = NodeContent::Repeat { of: TreeIndex { place: of } };
        }
        new_place[place] = Some(out.len());
        out.push(node);
    }
    out
}

/// A triangle in the world with the colour it shows.
#[derive(Clone, Copy, Debug)]
struct SeenTriangle {
    corners: Triangle3,
    colour: Option<Rgb>,
}

/// A piece as a format keeps it.
#[derive(Debug)]
struct Seen {
    name: Option<String>,
    triangles: Vec<SeenTriangle>,
}

/// The pieces of a tree as `keeps` holds them.
fn seen(tree: &MeshTree, keeps: Keeps) -> Vec<Seen> {
    let mut out: Vec<Seen> = Vec::new();
    for world in tree.flattened().expect("the tree in the world") {
        let piece = &world.piece;
        let triangles = piece
            .mesh
            .placed_triangles()
            .enumerate()
            .map(|(k, corners)| {
                let colour = match keeps.colours {
                    ColourHold::PerTriangle => piece.triangle_colours.get(k).copied().flatten().or(piece.colour),
                    ColourHold::PerPiece => piece.colour,
                    ColourHold::Dropped => None,
                };
                SeenTriangle { corners, colour }
            })
            .collect();
        let name = if keeps.names == Holds::Kept { world.name.clone() } else { None };
        out.push(Seen { name, triangles });
    }
    if keeps.pieces == Holds::Dropped {
        let triangles = out.into_iter().flat_map(|s| s.triangles).collect();
        return vec![Seen { name: None, triangles }];
    }
    out
}

/// The farthest coordinate of a tree in the world: what the single precision of a format is measured against.
pub(crate) fn reach(tree: &MeshTree) -> f64 {
    tree.flattened()
        .expect("the tree in the world")
        .iter()
        .flat_map(|w| w.piece.mesh.vertices().to_vec())
        .map(|p| p.x.abs().max(p.y.abs()).max(p.z.abs()))
        .fold(0.0, f64::max)
}

impl SeenTriangle {
    /// Whether two triangles are one within `tolerance`, corner by corner in winding order, in one colour.
    fn same_as(&self, other: &SeenTriangle, tolerance: f64) -> bool {
        self.colour == other.colour
            && self.corners.corners.iter().zip(&other.corners.corners).all(|(p, q)| p.distance(*q) <= tolerance)
    }
}

/// The triangles of a piece written and of the piece read back.
struct PiecePair<'a> {
    wanted: &'a [SeenTriangle],
    got: &'a [SeenTriangle],
}

impl PiecePair<'_> {
    /// Whether the triangles are the same set within `tolerance`.
    fn same(&self, tolerance: f64) -> bool {
        if self.wanted.len() != self.got.len() {
            return false;
        }
        let mut free: Vec<&SeenTriangle> = self.got.iter().collect();
        for t in self.wanted {
            let Some(k) = free.iter().position(|f| t.same_as(f, tolerance)) else { return false };
            free.swap_remove(k);
        }
        true
    }
}

/// The tree written as a file of `format` names it. A 3MF places the object of what a repeat repeats again, as the
/// released program wrote it, and names objects only: a repeat named apart comes back under the name of its original.
fn as_named_by(tree: &MeshTree, format: FormatId) -> MeshTree {
    if format != FormatId::ThreeMf {
        return tree.clone();
    }
    let nodes = tree.nodes();
    let named = nodes
        .iter()
        .map(|n| match n.content {
            NodeContent::Repeat { of } => {
                MeshNode { name: nodes.get(of.place).and_then(|o| o.name.clone()), ..n.clone() }
            }
            NodeContent::Group | NodeContent::Piece(_) => n.clone(),
        })
        .collect();
    MeshTree::new(named, tree.unit()).expect("the same tree")
}

/// The names of the groups of a tree, sorted.
pub(crate) fn groups(tree: &MeshTree) -> Vec<Option<String>> {
    let mut names: Vec<Option<String>> =
        tree.nodes().iter().filter(|n| n.content == NodeContent::Group).map(|n| n.name.clone()).collect();
    names.sort();
    names
}

/// The names of the groups of a tree written that a file of `format` gives back, sorted. A 3MF holds a group at the
/// top as a build item of an object of parts and reads such an item back as its parts at the top, as the released
/// reader did: the groups below the top come back, the top ones do not.
pub(crate) fn groups_held(tree: &MeshTree, format: FormatId) -> Vec<Option<String>> {
    let held = |n: &MeshNode| format != FormatId::ThreeMf || n.parent.is_some();
    let mut names: Vec<Option<String>> =
        tree.nodes().iter().filter(|n| n.content == NodeContent::Group && held(n)).map(|n| n.name.clone()).collect();
    names.sort();
    names
}

/// What was written and what was read back.
#[derive(Clone, Copy)]
pub(crate) struct Trip<'a> {
    pub(crate) written: &'a MeshTree,
    pub(crate) read: &'a MeshTree,
    pub(crate) keeps: Keeps,
    pub(crate) format: FormatId,
    pub(crate) tolerance: f64,
}

/// Every difference between a tree written and the tree read back, as the format keeps it; nothing for a match.
pub(crate) fn differences(trip: Trip<'_>) -> Vec<String> {
    let wanted = seen(&as_named_by(trip.written, trip.format), trip.keeps);
    let got = seen(trip.read, trip.keeps);
    if wanted.len() != got.len() {
        return vec![format!("{} pieces written, {} read", wanted.len(), got.len())];
    }
    let mut out = Vec::new();
    let mut free: Vec<&Seen> = got.iter().collect();
    for w in &wanted {
        let found = free.iter().position(|g| {
            g.name == w.name && PiecePair { wanted: &w.triangles, got: &g.triangles }.same(trip.tolerance)
        });
        if let Some(k) = found {
            free.swap_remove(k);
        } else {
            let named: Vec<&Seen> = got.iter().filter(|g| g.name == w.name).collect();
            out.push(format!("piece {:?} not read back; read under its name: {named:?}; written: {w:?}", w.name));
        }
    }
    let (written, read) = (groups_held(trip.written, trip.format), groups(trip.read));
    if trip.keeps.tree == Holds::Kept && written != read {
        out.push(format!("groups {written:?} came back as {read:?}"));
    }
    out
}
