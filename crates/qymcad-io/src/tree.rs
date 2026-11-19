//! The typed form of a mesh file: a tree of groups and pieces, each piece a mesh with its colours, each node where
//! it stands in its parent. Every mesh reader gives one and every mesh writer takes one; a flat format is a tree of
//! pieces at the top.
//!
//! The nodes are a flat list, each naming its parent by its place, the parent always before the child: a tree of
//! any depth is walked by a loop over the list, never by recursion, and [`MeshTree::new`] checks the order once.

use qymcad_math::{Affine3, Placement, Rgb};
use qymcad_mesh::Mesh;

use crate::refusal::{FileRefusal, TreeFault};
use crate::unit::FileUnitSeen;

/// The place of a node in [`MeshTree::nodes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TreeIndex {
    /// The place, from 0.
    pub place: usize,
}

/// A mesh with its colours.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshPiece {
    /// The triangles, in the coordinates of the node.
    pub mesh: Mesh,
    /// The colour of the piece, where the file gives one.
    pub colour: Option<Rgb>,
    /// The colour of every triangle, where the triangles are coloured one by one with more than one colour; empty
    /// otherwise. `None` is a triangle in the piece's own colour: a part of no colour with one face coloured goes out
    /// with its other faces in none, as the released program wrote it, not in a colour made up for them. Never anything
    /// but empty or one per triangle ([`MeshTree::new`] checks).
    pub triangle_colours: Vec<Option<Rgb>>,
}

/// What a node is.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeContent {
    /// A group: the nodes whose parent it is stand in it.
    Group,
    /// A piece of triangles.
    Piece(MeshPiece),
    /// The piece of an earlier node again, at this node's place: a part placed twice. Writers that hold a mesh once
    /// (glTF, 3MF) write it once; the others write it again.
    Repeat {
        /// The node whose piece it repeats; it stands before this one and carries a piece.
        of: TreeIndex,
    },
}

/// One node of the tree.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshNode {
    /// The name the file gives it; `None` where it gives none.
    pub name: Option<String>,
    /// Its parent; `None` at the top.
    pub parent: Option<TreeIndex>,
    /// Where it stands in its parent.
    pub place: Placement,
    /// What it is.
    pub content: NodeContent,
}

/// A tree of a mesh file, checked: every parent and every repeated piece stands before the node naming it, and
/// every piece's triangle colours fit its triangles.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshTree {
    nodes: Vec<MeshNode>,
    unit: FileUnitSeen,
    /// The colours of triangles as the author of the tree listed them, for a writer of a palette to list first.
    listed: Vec<Rgb>,
}

/// A piece of a tree with its number among the pieces ([`MeshTree::numbered_pieces`]).
#[derive(Clone, Copy, Debug)]
pub struct NumberedPiece<'t> {
    /// Its number, from 0.
    pub number: usize,
    /// The node that carries it.
    pub at: TreeIndex,
    /// The piece.
    pub piece: &'t MeshPiece,
}

/// A piece with the groups it stands in ([`MeshTree::pieces_in_groups`]).
#[derive(Clone, Debug, PartialEq)]
pub struct GroupedPiece {
    /// The name of its node; `None` where the file gives none.
    pub name: Option<String>,
    /// The piece, in the coordinates of its node.
    pub piece: MeshPiece,
    /// Where it stands in the last group of `within`, or in the world.
    pub place: Placement,
    /// The groups it stands in, from the top down.
    pub within: Vec<GroupStand>,
}

/// A group a piece stands in: its node, its name and where it stands in the group above it.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupStand {
    /// The node of the group: the same node for every piece in it.
    pub group: TreeIndex,
    /// Its name; `None` where the file gives none.
    pub name: Option<String>,
    /// Where it stands in the group above it, or in the world.
    pub place: Placement,
}

/// A piece placed in the world: what a format holding one level writes.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldPiece {
    /// The name of its node.
    pub name: Option<String>,
    /// The piece, its mesh moved to where it stands.
    pub piece: MeshPiece,
}

impl MeshTree {
    /// The tree of these nodes.
    ///
    /// # Errors
    ///
    /// [`FileRefusal::Tree`] naming the first node whose parent or repeated node does not stand before it, a repeat
    /// of a node with no piece, or triangle colours neither empty nor one per triangle.
    pub fn new(nodes: Vec<MeshNode>, unit: FileUnitSeen) -> Result<MeshTree, FileRefusal> {
        for (place, node) in nodes.iter().enumerate() {
            let fault = |why| FileRefusal::Tree { node: place, why };
            if node.parent.is_some_and(|p| p.place >= place) {
                return Err(fault(TreeFault::ParentNotBefore));
            }
            match &node.content {
                NodeContent::Group => {}
                NodeContent::Piece(piece) => {
                    let triangles = piece.mesh.triangles().len();
                    let colours = piece.triangle_colours.len();
                    if colours != 0 && colours != triangles {
                        return Err(fault(TreeFault::ColoursMismatched { colours, triangles }));
                    }
                }
                NodeContent::Repeat { of } => {
                    let repeated = (of.place < place).then(|| nodes.get(of.place)).flatten();
                    if !repeated.is_some_and(|n| matches!(n.content, NodeContent::Piece(_))) {
                        return Err(fault(TreeFault::RepeatNotAPiece));
                    }
                }
            }
        }
        Ok(MeshTree { nodes, unit, listed: Vec::new() })
    }

    /// The tree whose palette, where its format keeps one (3MF), lists the colours of its triangles in the order of
    /// `colours` - the order the author holds them in, as the released program listed the colours of the bodies it
    /// wrote in the order of the bodies, not of the parts - and any other after them in the order of the nodes.
    #[must_use]
    pub fn listing_colours(self, colours: Vec<Rgb>) -> MeshTree {
        MeshTree { listed: colours, ..self }
    }

    /// The colours of triangles as the author listed them ([`MeshTree::listing_colours`]).
    #[must_use]
    pub fn listed_colours(&self) -> &[Rgb] {
        &self.listed
    }

    /// The nodes, every parent before its children.
    #[must_use]
    pub fn nodes(&self) -> &[MeshNode] {
        &self.nodes
    }

    /// Whether the file said which unit it is in.
    #[must_use]
    pub fn unit(&self) -> FileUnitSeen {
        self.unit
    }

    /// The nodes, the tree taken apart.
    #[must_use]
    pub fn into_nodes(self) -> Vec<MeshNode> {
        self.nodes
    }

    /// The nodes whose parent is `parent` (`None` for the top), in order.
    pub fn children(&self, parent: Option<TreeIndex>) -> impl Iterator<Item = TreeIndex> + '_ {
        self.nodes.iter().enumerate().filter(move |(_, n)| n.parent == parent).map(|(place, _)| TreeIndex { place })
    }

    /// Where every node stands in the world, in the order of the nodes.
    #[must_use]
    pub fn world_places(&self) -> Vec<Placement> {
        let mut world: Vec<Placement> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let above = node.parent.and_then(|p| world.get(p.place).copied()).unwrap_or(Placement::IDENTITY);
            world.push(node.place.then(above));
        }
        world
    }

    /// The piece a node carries, its own or the one it repeats.
    #[must_use]
    pub fn piece_of(&self, at: TreeIndex) -> Option<&MeshPiece> {
        match &self.nodes.get(at.place)?.content {
            NodeContent::Group => None,
            NodeContent::Piece(piece) => Some(piece),
            NodeContent::Repeat { of } => match &self.nodes.get(of.place)?.content {
                NodeContent::Piece(piece) => Some(piece),
                NodeContent::Group | NodeContent::Repeat { .. } => None,
            },
        }
    }

    /// Every piece moved to where it stands in the world, repeats written out, in the order of the nodes.
    ///
    /// # Errors
    ///
    /// [`FileRefusal::Mesh`] when a piece moved lands past the farthest coordinate a mesh takes.
    pub fn flattened(&self) -> Result<Vec<WorldPiece>, FileRefusal> {
        let world = self.world_places();
        let mut out = Vec::new();
        for (place, node) in self.nodes.iter().enumerate() {
            let Some(piece) = self.piece_of(TreeIndex { place }) else { continue };
            let at = world.get(place).copied().unwrap_or(Placement::IDENTITY);
            // a piece at the identity keeps its numbers to the bit: moved, -0.0 + 0.0 would come out 0.0, and the
            // released program wrote the -0 of a body where it stands
            let mesh = if at == Placement::IDENTITY {
                piece.mesh.clone()
            } else {
                piece.mesh.transformed(Affine3::from(at))?
            };
            out.push(WorldPiece { name: node.name.clone(), piece: MeshPiece { mesh, ..piece.clone() } });
        }
        Ok(out)
    }

    /// Every piece in the frame of the group it stands in, with the groups it stands in from the top down, repeats
    /// written out, in the order of the nodes: what a window lays in as parts in subassemblies, as the released
    /// readers handed their pieces over.
    #[must_use]
    pub fn pieces_in_groups(&self) -> Vec<GroupedPiece> {
        let mut out = Vec::new();
        for NumberedPiece { at, piece, .. } in self.numbered_pieces() {
            let Some(node) = self.nodes.get(at.place) else { continue };
            let mut within = Vec::new();
            let mut above = node.parent;
            while let Some(group) = above {
                let Some(g) = self.nodes.get(group.place) else { break };
                within.push(GroupStand { group, name: g.name.clone(), place: g.place });
                above = g.parent;
            }
            within.reverse();
            out.push(GroupedPiece { name: node.name.clone(), piece: piece.clone(), place: node.place, within });
        }
        out
    }

    /// THE PIECES OF THE TREE NUMBERED, in the order of their nodes, a repeated piece counted again at every node that
    /// repeats it: the one numbering the landing of a mesh file gives its pieces and the rebuild reads a piece back by
    /// from the embedded file. Two numberings would land a piece and read another.
    #[must_use]
    pub fn numbered_pieces(&self) -> Vec<NumberedPiece<'_>> {
        let mut out = Vec::new();
        for place in 0..self.nodes.len() {
            let at = TreeIndex { place };
            if let Some(piece) = self.piece_of(at) {
                out.push(NumberedPiece { number: out.len(), at, piece });
            }
        }
        out
    }

    /// Every triangle of the tree, counted with repeats.
    #[must_use]
    pub fn triangle_count(&self) -> usize {
        (0..self.nodes.len())
            .filter_map(|place| self.piece_of(TreeIndex { place }))
            .map(|p| p.mesh.triangles().len())
            .sum()
    }
}

/// The colours of a piece's triangles as the piece carries them: a colour per triangle (the piece's own colour
/// standing for a triangle that names none) where any triangle shows another than the piece, and nothing where every
/// one shows the piece's colour.
pub(crate) fn several_colours(per: &[Option<Rgb>], colour: Option<Rgb>) -> Vec<Option<Rgb>> {
    let Some(fill) = colour.or_else(|| per.iter().flatten().next().copied()) else { return Vec::new() };
    let all: Vec<Option<Rgb>> = per.iter().map(|c| Some(c.unwrap_or(fill))).collect();
    if all.iter().all(|c| *c == Some(fill)) {
        return Vec::new();
    }
    all
}

/// The colour most of the coloured triangles have; of those tied, the one the last triangle of a tied colour has, as
/// the released reader picked it (the last of the greatest).
pub(crate) fn majority(per: &[Option<Rgb>]) -> Option<Rgb> {
    let mut count: std::collections::HashMap<Rgb, usize> = std::collections::HashMap::new();
    for colour in per.iter().flatten() {
        *count.entry(*colour).or_insert(0) += 1;
    }
    per.iter().flatten().copied().max_by_key(|c| count.get(c).copied().unwrap_or(0))
}

/// A name a writer puts where it has none is no name: writers number their pieces `empty_2`, `empty_3`, ... in
/// glTF and OBJ alike. Such a name, or a blank one, is none.
pub(crate) fn authored(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.strip_prefix("empty_") {
        Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => None,
        _ => Some(name.to_owned()),
    }
}

/// A piece at the top of a flat file, where it stands.
pub(crate) fn top_piece(name: Option<String>, piece: MeshPiece) -> MeshNode {
    MeshNode { name, parent: None, place: Placement::IDENTITY, content: NodeContent::Piece(piece) }
}
