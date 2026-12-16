//! WHERE A PART CAME FROM: a body of the CAD, or a sheet cut by a sketch of a part that has no body. The one job owned
//! here: that record, what makes two of them the same source, the print of a sheet, and the form a file keeps it in - a
//! body alone, as every version wrote it, or a sketch with a thickness.

use std::ops::RangeInclusive;

use qymcad_doc::{BodyRef, ComponentRec, Id, SketchRec};
use qymcad_math::{Bits128, Frame3, Length};
use serde::{Deserialize, Serialize};

use crate::codec::StoredFault;
use crate::{CurveRun, runs_print};

/// Where a part came from: the component of the CAD and the shape of it that was copied.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "SourceStored", into = "SourceStored")]
pub struct PartSource {
    /// The part of the CAD.
    pub component: Id<ComponentRec>,
    /// The shape of it copied.
    pub shape: ShapeSource,
}

/// The shape a part is a copy of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeSource {
    /// A body.
    Body(BodyRef),
    /// A sheet cut by the contours of a sketch.
    Sheet(SheetSource),
}

/// A sheet cut by a sketch: its top lies in the plane of the sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetSource {
    sketch: Id<SketchRec>,
    thickness: Length,
}

/// WHAT MAKES TWO SOURCES ONE: the body, or the sketch whatever the thickness of its sheet - the section holds one part
/// of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SourceOf {
    /// The body.
    Body(BodyRef),
    /// The sketch.
    Sketch(Id<SketchRec>),
}

impl SheetSource {
    /// The thickness a sheet may have, mm: from a foil of a hundredth to a block of a metre, past which it is a typing
    /// slip. The range of the field it is typed in.
    pub const THICKNESS: RangeInclusive<f64> = 0.01..=1000.0;

    /// The thickness offered first: the plywood and the plastic a router cuts most.
    pub const FIRST: Length = Length::mm(3.0);

    /// The sheet of `sketch`, `thickness` thick; `None` for a thickness outside [`SheetSource::THICKNESS`].
    #[must_use]
    pub fn new(sketch: Id<SketchRec>, thickness: Length) -> Option<SheetSource> {
        SheetSource::THICKNESS.contains(&thickness.mm).then_some(SheetSource { sketch, thickness })
    }

    /// The sketch.
    #[must_use]
    pub fn sketch(self) -> Id<SketchRec> {
        self.sketch
    }

    /// How thick it is.
    #[must_use]
    pub fn thickness(self) -> Length {
        self.thickness
    }

    /// THE PRINT OF THE SHEET over the contours `runs` in the frame `plane` of its part: the recipe of its shape, told
    /// with no kernel - a contour, the plane or the thickness changed prints otherwise.
    #[must_use]
    pub fn print(self, plane: Frame3, runs: &[CurveRun]) -> Bits128 {
        Bits128::of(qymcad_doc::record_digest(&Printed {
            contours: runs_print(plane, runs),
            thickness: self.thickness,
        }))
    }
}

/// What the print of a sheet is taken over.
#[derive(Serialize)]
struct Printed {
    contours: Bits128,
    thickness: Length,
}

impl ShapeSource {
    /// What makes it one with another.
    #[must_use]
    pub fn of(self) -> SourceOf {
        match self {
            ShapeSource::Body(body) => SourceOf::Body(body),
            ShapeSource::Sheet(sheet) => SourceOf::Sketch(sheet.sketch),
        }
    }

    /// The sheet, for a part that is one.
    #[must_use]
    pub fn sheet(self) -> Option<SheetSource> {
        match self {
            ShapeSource::Body(_) => None,
            ShapeSource::Sheet(sheet) => Some(sheet),
        }
    }
}

/// The source as a file keeps it: the component with the body, or with the sketch and the thickness.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceStored {
    component: Id<ComponentRec>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::codec::bare",
        serialize_with = "crate::codec::write_bare"
    )]
    body: Option<BodyRef>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::codec::bare",
        serialize_with = "crate::codec::write_bare"
    )]
    sheet: Option<SheetStored>,
}

/// A sheet as a file keeps it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SheetStored {
    sketch: Id<SketchRec>,
    thickness: Length,
}

impl TryFrom<SourceStored> for PartSource {
    type Error = StoredFault;

    fn try_from(stored: SourceStored) -> Result<PartSource, StoredFault> {
        let SourceStored { component, body, sheet } = stored;
        let shape = match (body, sheet) {
            (Some(body), None) => ShapeSource::Body(body),
            (None, Some(SheetStored { sketch, thickness })) => {
                ShapeSource::Sheet(SheetSource::new(sketch, thickness).ok_or(StoredFault::NoShape)?)
            }
            (Some(_), Some(_)) | (None, None) => return Err(StoredFault::NoShape),
        };
        Ok(PartSource { component, shape })
    }
}

impl From<PartSource> for SourceStored {
    fn from(source: PartSource) -> SourceStored {
        let PartSource { component, shape } = source;
        match shape {
            ShapeSource::Body(body) => SourceStored { component, body: Some(body), sheet: None },
            ShapeSource::Sheet(SheetSource { sketch, thickness }) => {
                SourceStored { component, body: None, sheet: Some(SheetStored { sketch, thickness }) }
            }
        }
    }
}
