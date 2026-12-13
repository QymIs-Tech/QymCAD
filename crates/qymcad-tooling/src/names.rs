//! THE NAMES OF THE RECORDS OF A LIBRARY as a person reads them: a name typed as typed, a built-in name by its key of
//! the catalogue, a cutter with no name by its kind and its sizes. The one job owned here: a record's name turned into
//! the name shown, for the shelf, the bar and the panel alike.

use qymcad_phrase::{Arg, DisplayName, Key, Phrase, key};
use qymcad_toolpath::{CutterMaterial, CutterShape, RecordName, ToolRecord};

use crate::{MaterialEntry, MaterialLibrary, ToolEntry, ToolLibrary};

/// The keys of the catalogue the built-in records name themselves by: a key written in a file of the person's that is
/// not here is shown as written.
const KNOWN_NAMES: [Key; 14] = [
    key!("cam-lib-router-start"),
    key!("cam-lib-materials-start"),
    key!("cam-tool-compression"),
    key!("cam-tool-o-flute"),
    key!("cam-tool-engraver"),
    key!("cam-material-softwood"),
    key!("cam-material-plywood"),
    key!("cam-material-hardwood"),
    key!("cam-material-mdf"),
    key!("cam-material-soft-plastic"),
    key!("cam-material-acrylic"),
    key!("cam-material-pom"),
    key!("cam-material-foam"),
    key!("cam-material-aluminium"),
];

/// The name of `name`, or of `described` for a record with none; a key the program does not hold shown as written.
fn shown(name: &RecordName, described: impl FnOnce() -> DisplayName) -> DisplayName {
    match name {
        RecordName::Described => described(),
        RecordName::Catalogue(text) => qymcad_phrase::key_written(text, &KNOWN_NAMES)
            .map_or_else(|| DisplayName::Given(text.clone()), |key| DisplayName::Made(Phrase::new(key))),
        RecordName::Typed(text) => DisplayName::Given(text.clone()),
    }
}

/// A CUTTER DESCRIBED: its kind, its diameter and its flutes ("Flat end mill 6 mm, 2 flutes").
#[must_use]
pub fn described(shape: &CutterShape) -> Phrase {
    let kind = match shape {
        CutterShape::FlatEnd(_) => key!("cam-cutter-flat-end"),
        CutterShape::BallEnd(_) => key!("cam-cutter-ball-end"),
        CutterShape::BullNose(_) => key!("cam-cutter-bull-nose"),
        CutterShape::VBit(_) => key!("cam-cutter-v-bit"),
        CutterShape::Chamfer(_) => key!("cam-cutter-chamfer"),
        CutterShape::Drill(_) => key!("cam-cutter-drill"),
    };
    Phrase::new(key!("cam-cutter-described"))
        .with("kind", Arg::Phrase(Box::new(Phrase::new(kind))))
        .with("diameter", Arg::length(shape.diameter().mm))
        .with("flutes", Arg::count(shape.flutes()))
}

/// WHAT A CUTTER IS MADE OF, in words ("Solid carbide").
#[must_use]
pub fn made_of(material: CutterMaterial) -> Phrase {
    match material {
        CutterMaterial::Hss => Phrase::new(key!("cam-cutter-made-hss")),
        CutterMaterial::Carbide => Phrase::new(key!("cam-cutter-made-carbide")),
    }
}

/// THE NAME OF A CUTTER AS SHOWN: its own, else described by its kind and sizes ([`described`]) - the one name of a
/// cutter, for a library, the table of a section and a program alike.
#[must_use]
pub fn shown_tool(tool: &ToolRecord) -> DisplayName {
    shown(&tool.name, || DisplayName::Made(described(&tool.shape)))
}

impl ToolEntry {
    /// The name of the cutter as shown ([`shown_tool`]).
    #[must_use]
    pub fn shown(&self) -> DisplayName {
        shown_tool(&self.tool)
    }
}

impl MaterialEntry {
    /// The name of the material as shown: its own, else its key.
    #[must_use]
    pub fn shown(&self) -> DisplayName {
        shown(&self.material.name, || DisplayName::Given(self.key.clone()))
    }
}

impl ToolLibrary {
    /// The name of the library as shown: its own, else its id.
    #[must_use]
    pub fn shown(&self) -> DisplayName {
        shown(self.name(), || DisplayName::Given(self.id().as_str().to_owned()))
    }
}

impl MaterialLibrary {
    /// The name of the library as shown: its own, else its id.
    #[must_use]
    pub fn shown(&self) -> DisplayName {
        shown(self.name(), || DisplayName::Given(self.id().as_str().to_owned()))
    }
}
