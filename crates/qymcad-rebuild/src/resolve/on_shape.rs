//! A PICK FOUND ON A SHAPE NO REBUILD HOLDS: the name of a face or an edge looked for on a drawn shape - the copy of a
//! part a machining keeps, or the body that copy is taken from - by the very steps a reference of the CAD is found by
//! after a rebuild ([`super::pick`]: the name itself, the merge it gave way in, the same edge between the same faces,
//! the one element of the same recipe, the only face, the place it stood at, the other piece). The one job owned here:
//! the door of those steps for a shape given as values, so a workbench carries what it picked on one copy onto the
//! next and never writes a second matcher.

use qymcad_doc::{NameId, NameTable, Picked};
use qymcad_kernel_port::{EdgeLine, FaceKinds};
use qymcad_mesh::Built;

use super::Live;
use crate::Found;

/// A shape drawn with no rebuild behind it, and the table its names are read in: the names of the faces and edges of a
/// copy are those of the document it was copied from ([`qymcad_kernel_port::Drawn`]).
#[derive(Clone, Copy)]
pub struct ShapeNames<'a> {
    /// Its display mesh, faces and edges under their names.
    pub built: &'a Built<NameId>,
    /// Its edges as they are drawn, in the order of [`Built::edges`].
    pub lines: &'a [EdgeLine],
    /// The kind of every face and the axis of every round one: what a round face grown along its axis is found by.
    pub kinds: &'a FaceKinds,
    /// The table of names of the document as its last rebuild left it.
    pub names: &'a NameTable,
}

/// Where a pick stands on a shape.
#[derive(Clone, Debug, PartialEq)]
pub enum NameOn {
    /// The shape holds the name itself.
    Same,
    /// Carried onto another name, by the step [`Found::by`] tells.
    Carried(Found),
    /// Found nowhere: what was picked is gone from the shape.
    Lost,
}

impl NameOn {
    /// The name the pick stands for on the shape; `None` for one lost.
    #[must_use]
    pub fn now(&self, was: NameId) -> Option<NameId> {
        match self {
            NameOn::Same => Some(was),
            NameOn::Carried(found) => Some(found.now),
            NameOn::Lost => None,
        }
    }
}

/// WHERE `pick` STANDS ON `shape`, by the steps of the resolver of the CAD in their order: no witness of an earlier
/// run is read and none is written (the shape is no body of a rebuild), so a face lost by its name is looked for where
/// `pick` saw it, and with no place seen it is lost.
#[must_use]
pub fn name_on(pick: Picked, shape: ShapeNames<'_>) -> NameOn {
    let live = Live {
        built: shape.built,
        lines: shape.lines,
        axes: shape.kinds.axes(),
        names: shape.names,
        witnessing: None,
        pools: None,
    };
    let mut found = Vec::new();
    match super::pick(pick, &live, &mut found) {
        None => NameOn::Lost,
        Some(now) if now == pick.name => NameOn::Same,
        // the step that carried it wrote what it found; a name carried without a word of it is no find
        Some(now) => found.into_iter().find(|one| one.now == now).map_or(NameOn::Lost, NameOn::Carried),
    }
}
