//! THE CUTTER AND THE MATERIAL AS A LIBRARY AND A DOCUMENT KEEP THEM: a cutter with its name and what it is made of, a
//! material with its name, its family and its cutting data by class of cutter. The one job owned here: the shape of
//! the two records and their check, so a file of a library, a copy in a document and the door of the rates hold the
//! same law.

use qymcad_math::Length;
use qymcad_phrase::{DisplayName, Key, Phrase};
use serde::{Deserialize, Serialize};

use crate::{
    CutterClass, CutterMaterial, CutterPreset, CutterShape, Holder, InputRefusal, MaterialCutting, MaterialProblem,
    ToolReach,
};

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
    /// THE NAME AS SHOWN: typed as typed, a key among `known` by the catalogue (a key the program does not hold shown
    /// as written), `described` for a record with none - the one door from the name a resource file gives a record to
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

/// Which way the flutes of an end mill push the chips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChipFlow {
    /// Up, out of the cut: the common spiral. It lifts a thin sheet and frays its top.
    #[default]
    Up,
    /// Down, into the cut: the top stays clean, the chips pack.
    Down,
    /// Up at the tip, down above it: a sheet clean on both faces.
    Compression,
    /// Neither: straight flutes.
    Straight,
}

/// The sizes of a tool past its cutting edge, each as far as it is known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolBody {
    /// The diameter of its shank: what the collet holds.
    pub shank: Option<Length>,
    /// How long it is, whole.
    pub length: Option<Length>,
    /// How far it stands out of the collet.
    pub stickout: Option<Length>,
}

/// Where a tool is bought again, each as far as the person wrote it; empty where not.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bought {
    /// Who makes it.
    pub maker: String,
    /// The maker's article.
    pub article: String,
    /// A page of it.
    pub link: String,
    /// A word of the person's own.
    pub note: String,
}

/// A CUTTER AS A LIBRARY KEEPS IT: its name, its kind with its sizes, what it is made of, and what else is known of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolRecord {
    /// Its name.
    pub name: RecordName,
    /// Its kind and sizes.
    pub shape: CutterShape,
    /// What it is made of.
    pub made_of: CutterMaterial,
    /// Which way its chips go.
    #[serde(default)]
    pub chips: ChipFlow,
    /// Its shank and its lengths.
    #[serde(default)]
    pub body: ToolBody,
    /// Where it is bought.
    #[serde(default)]
    pub bought: Bought,
    /// The holder it stands in, where one is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder: Option<Holder>,
    /// Its own rates, taken before those of the material of the stock ([`ToolRecord::preset_for`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<CutterPreset>,
}

impl ToolRecord {
    /// A cutter of `shape` made of `made_of`, described by its sizes, nothing else known of it.
    #[must_use]
    pub fn of(shape: CutterShape, made_of: CutterMaterial) -> ToolRecord {
        ToolRecord {
            name: RecordName::Described,
            shape,
            made_of,
            chips: ChipFlow::default(),
            body: ToolBody::default(),
            bought: Bought::default(),
            holder: None,
            presets: Vec::new(),
        }
    }

    /// WHY THE RECORD IS NO CUTTER, or `None`: the refusal of its sizes ([`CutterShape::refused`]), a size of its body
    /// not above zero, a whole length shorter than its flutes, the refusal of its holder ([`Holder::refused`]) or of its
    /// presets ([`ToolRecord::presets_refused`]).
    #[must_use]
    pub fn refused(&self) -> Option<InputRefusal> {
        let ToolBody { shank, length, stickout } = self.body;
        self.shape
            .refused()
            .or_else(|| {
                let wrong = [shank, length, stickout].into_iter().flatten().find(|size| not_above_zero(*size));
                wrong.map(|size| InputRefusal::BodyNotPositive { size })
            })
            .or_else(|| {
                let length = length?;
                let flutes = self.shape.flute_length()?;
                (length.mm < flutes.mm).then_some(InputRefusal::ShorterThanFlutes { length, flute_length: flutes })
            })
            .or_else(|| self.holder.as_ref().and_then(Holder::refused))
            .or_else(|| self.presets_refused())
    }

    /// The tool whole as its record tells it: the cutter, its shank and its holder ([`ToolReach::of`]).
    #[must_use]
    pub fn reach(&self) -> ToolReach {
        ToolReach::of(&self.shape, self.body, self.holder.as_ref())
    }

    /// The class its cutting data is kept by: that of its sizes ([`CutterShape::class`]), a compression cutter of a
    /// class of its own.
    #[must_use]
    pub fn class(&self) -> CutterClass {
        let packs = self.chips == ChipFlow::Compression && matches!(self.shape, CutterShape::FlatEnd(_));
        if packs { CutterClass::Compression } else { self.shape.class() }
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
    /// Fibreglass, phenolic laminates, carbon fibre: their dust cuts the cutter and the lungs.
    Composite,
    /// Grey cast iron.
    CastIron,
    /// Carbon steels.
    Steel,
    /// Stainless steels.
    Stainless,
    /// Titanium alloys.
    Titanium,
}

/// A MATERIAL AS A LIBRARY KEEPS IT: its name, its family, its cutting data by class of cutter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialRecord {
    /// Its name.
    pub name: RecordName,
    /// Its family.
    pub family: MaterialFamily,
    /// What else it is called, for a search: grades and trade names, as written on the sheet.
    #[serde(default)]
    pub also: Vec<String>,
    /// Its cutting data, one for each class of cutter and what the cutter is made of.
    pub cutting: Vec<MaterialCutting>,
}

impl MaterialRecord {
    /// WHY THE RECORD DOES NOT READ, or `None`: no cutting data, data that do not read ([`MaterialCutting::problem`]),
    /// two for one class of cutter made of one material.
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
        twice.map(|(_, data)| MaterialProblem::Twice { class: data.class })
    }
}

/// Whether a size is not a finite length above zero: what a size of a tool or of its holder must be.
pub(crate) fn not_above_zero(size: Length) -> bool {
    !(size.mm.is_finite() && size.mm > 0.0)
}
