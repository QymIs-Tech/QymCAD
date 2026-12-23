//! THE NAMES OF THE RECORDS OF A LIBRARY as a person reads them: a name typed as typed, a built-in name by its key of
//! the catalogue, a cutter with no name by its kind and its sizes. The one job owned here: a record's name turned into
//! the name shown, for the shelf, the bar and the panel alike.

use qymcad_phrase::{Arg, DisplayName, Key, Phrase, key};
use qymcad_toolpath::{ChipFlow, CutterMaterial, CutterShape, MaterialRecord, RecordName, ToolRecord};

use crate::{Library, Shelvable};

/// The keys of the catalogue the built-in records name themselves by: a key written in a file of the person's that is
/// not here is shown as written.
const KNOWN_NAMES: [Key; 40] = [
    key!("cam-lib-router-start"),
    key!("cam-lib-holders-start"),
    key!("cam-holder-er11-nut"),
    key!("cam-holder-er16-nut"),
    key!("cam-holder-er20-nut"),
    key!("cam-holder-er25-nut"),
    key!("cam-holder-er32-nut"),
    key!("cam-holder-bt30-er32"),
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
    key!("cam-material-laminate"),
    key!("cam-material-polycarbonate"),
    key!("cam-material-abs"),
    key!("cam-material-fr4"),
    key!("cam-material-phenolic"),
    key!("cam-material-brass"),
    key!("cam-material-bronze"),
    key!("cam-material-copper"),
    key!("cam-material-steel-low"),
    key!("cam-material-steel-medium"),
    key!("cam-material-stainless"),
    key!("cam-material-cast-iron"),
    key!("cam-material-titanium"),
    key!("cam-lib-templates-start"),
    key!("cam-template-face-contour"),
    key!("cam-template-pocket-finish"),
    key!("cam-template-flats-outline"),
    key!("cam-template-thread-m6"),
    key!("cam-template-thread-m8"),
];

/// The name of `name`, or of `described` for a record with none ([`RecordName::shown`] over the built-in names).
fn shown(name: &RecordName, described: impl FnOnce() -> DisplayName) -> DisplayName {
    name.shown(&KNOWN_NAMES, described)
}

/// A CUTTER DESCRIBED: its kind - of a flat end mill by the way its chips go too - its diameter and its flutes ("Flat
/// end mill 6 mm, 2 flutes", "Compression end mill 6 mm, 2 flutes").
#[must_use]
pub fn described(tool: &ToolRecord) -> Phrase {
    let shape = &tool.shape;
    let kind = match shape {
        CutterShape::FlatEnd(_) => match tool.chips {
            ChipFlow::Up => key!("cam-cutter-flat-end"),
            ChipFlow::Down => key!("cam-cutter-down-cut"),
            ChipFlow::Compression => key!("cam-cutter-compression"),
            ChipFlow::Straight => key!("cam-cutter-straight"),
        },
        CutterShape::BallEnd(_) => key!("cam-cutter-ball-end"),
        CutterShape::BullNose(_) => key!("cam-cutter-bull-nose"),
        CutterShape::TaperedBall(_) => key!("cam-cutter-tapered-ball"),
        CutterShape::VBit(_) => key!("cam-cutter-v-bit"),
        CutterShape::Chamfer(_) => key!("cam-cutter-chamfer"),
        CutterShape::Drill(_) => key!("cam-cutter-drill"),
        CutterShape::Spot(_) => key!("cam-cutter-spot"),
        CutterShape::Tap(_) => key!("cam-cutter-tap"),
        CutterShape::Reamer(_) => key!("cam-cutter-reamer"),
        CutterShape::Counterbore(_) => key!("cam-cutter-counterbore"),
        CutterShape::ThreadMill(_) => key!("cam-cutter-thread-mill"),
        CutterShape::FaceMill(_) => key!("cam-cutter-face-mill"),
    };
    Phrase::new(key!("cam-cutter-described"))
        .with("kind", Arg::Phrase(Box::new(Phrase::new(kind))))
        .with("diameter", Arg::length(shape.rated_diameter().mm))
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
    shown(&tool.name, || DisplayName::Made(described(tool)))
}

/// THE NAME OF A MATERIAL AS SHOWN: its own, else its key `key` - for a library and a copy a setup keeps alike.
#[must_use]
pub fn shown_material(material: &MaterialRecord, key: &str) -> DisplayName {
    shown_or_key(&material.name, key)
}

/// THE NAME OF A RECORD AS SHOWN: `name`, else its key `key` - a material, a template of operations.
#[must_use]
pub fn shown_or_key(name: &RecordName, key: &str) -> DisplayName {
    shown(name, || DisplayName::Given(key.to_owned()))
}

impl<R: Shelvable> Library<R> {
    /// The name of the library as shown: its own, else its id.
    #[must_use]
    pub fn shown(&self) -> DisplayName {
        shown(self.name(), || DisplayName::Given(self.id().as_str().to_owned()))
    }
}
