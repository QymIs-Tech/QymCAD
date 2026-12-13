//! THE CUTTER AND THE MATERIAL AS A LIBRARY AND A DOCUMENT KEEP THEM: a cutter with its name and what it is made of, a
//! material with its name, its family and its cutting data by class of cutter. The one job owned here: the shape of
//! the two records and their check, so a file of a library, a copy in a document and the door of the rates hold the
//! same law.

use qymcad_phrase::{DisplayName, Key, Phrase};
use serde::{Deserialize, Serialize};

use crate::{CutterMaterial, CutterShape, InputRefusal, MaterialCutting, MaterialProblem};

/// The name of a record of a library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordName {
    /// None given: said by its kind and its sizes in the words of the interface.
    Described,
    /// A key of the catalogue of the program: the name of a built-in record, said in the person's language.
    Catalogue(String),
    /// As the person typed it.
    Typed(String),
}

impl RecordName {
    /// THE NAME AS SHOWN: typed as typed, a key among `known` by the catalogue (a key the program does not hold shown as
    /// written), `described` for a record with none - the one door from the name a resource file gives a record to
    /// the name a person reads.
    #[must_use]
    pub fn shown(&self, known: &[Key], described: impl FnOnce() -> DisplayName) -> DisplayName {
        match self {
            RecordName::Described => described(),
            RecordName::Catalogue(text) => qymcad_phrase::key_written(text, known)
                .map_or_else(|| DisplayName::Given(text.clone()), |key| DisplayName::Made(Phrase::new(key))),
            RecordName::Typed(text) => DisplayName::Given(text.clone()),
        }
    }
}

/// A CUTTER AS A LIBRARY KEEPS IT: its name, its kind with its sizes, what it is made of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolRecord {
    /// Its name.
    pub name: RecordName,
    /// Its kind and sizes.
    pub shape: CutterShape,
    /// What it is made of.
    pub made_of: CutterMaterial,
}

impl ToolRecord {
    /// Why the record is no cutter: the refusal of its sizes ([`CutterShape::refused`]), or `None`.
    #[must_use]
    pub fn refused(&self) -> Option<InputRefusal> {
        self.shape.refused()
    }
}

/// A family of materials of the stock: what the cautions of a material follow (the dust of fibreboard, a plastic that
/// melts, aluminium that sticks).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MaterialFamily {
    /// Pine, spruce.
    Softwood,
    /// Oak, beech, birch.
    Hardwood,
    /// Plywood.
    SheetWood,
    /// MDF, HDF, chipboard.
    Fibreboard,
    /// PE, PP, foamed PVC.
    SoftPlastic,
    /// Acrylic, polycarbonate.
    HardPlastic,
    /// POM.
    Acetal,
    /// Tooling boards and foams.
    Foam,
    /// Aluminium alloys.
    Aluminium,
    /// Brass, bronze, copper.
    CopperAlloy,
    /// Carbon steels.
    Steel,
    /// Stainless steels.
    Stainless,
}

/// A MATERIAL AS A LIBRARY KEEPS IT: its name, its family, its cutting data by class of cutter, and where its numbers
/// come from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialRecord {
    /// Its name.
    pub name: RecordName,
    /// Its family.
    pub family: MaterialFamily,
    /// Its cutting data, one for each class of cutter and what the cutter is made of.
    pub cutting: Vec<MaterialCutting>,
    /// Where its numbers come from: a source for every number.
    pub sources: Vec<String>,
}

impl MaterialRecord {
    /// WHY THE RECORD DOES NOT READ, or `None`: no cutting data, data that do not read ([`MaterialCutting::problem`]),
    /// two for one class of cutter made of one material, no source named.
    #[must_use]
    pub fn problem(&self) -> Option<MaterialProblem> {
        if self.cutting.is_empty() {
            return Some(MaterialProblem::NoCutting);
        }
        if let Some(problem) = self.cutting.iter().find_map(MaterialCutting::problem) {
            return Some(problem);
        }
        let twice = self.cutting.iter().enumerate().find(|(index, data)| {
            self.cutting.iter().skip(index + 1).any(|other| other.class == data.class && other.cutter == data.cutter)
        });
        if let Some((_, data)) = twice {
            return Some(MaterialProblem::Twice { class: data.class });
        }
        self.sources.is_empty().then_some(MaterialProblem::NoSource)
    }
}
