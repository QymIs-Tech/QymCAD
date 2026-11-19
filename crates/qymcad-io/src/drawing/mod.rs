//! The drawing formats: flat curves for a sketch, read from DXF, SVG and the curves of an IGES file, written to DXF
//! and SVG.
//!
//! A curve comes in as what it is - a line, an arc, an ellipse, a spline - never as a run of segments where the
//! file holds the curve itself. What a file holds that does not come in is counted by its kind and why
//! ([`LeftOutCount`]), never dropped in silence: a drawing that lost its texts or hatches must say so.

mod dxf_read;
mod dxf_write;
mod iges;
mod iges_parse;
mod lay;
mod svg_depth;
mod svg_read;
mod svg_write;

use std::collections::BTreeMap;

use qymcad_curve2::Curve;

use crate::format::FormatId;
use crate::limits::{Budget, ReadLimits};
use crate::refusal::FileRefusal;
use crate::unit::FileUnitSeen;

/// What a drawing gave.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawingCurves {
    /// The curves, in millimetres when the file states its unit.
    pub curves: Vec<Curve>,
    /// What did not come in as the file has it, by kind and why.
    pub left_out: Vec<LeftOutCount>,
    /// Whether the file said which unit it is in.
    pub unit: FileUnitSeen,
    /// Whether the curves are what the file places, or its definitions only.
    pub shown: Shown,
}

/// How many entities of one kind did not come in as the file has them, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOutCount {
    /// The kind.
    pub what: EntityName,
    /// How many.
    pub count: u64,
    /// Why.
    pub why: LeftOutWhy,
}

/// The kind of an entity as its file names it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntityName {
    /// A name of the format: `TEXT`, `HATCH`, `image`.
    Named {
        /// The name.
        name: String,
    },
    /// An IGES entity type number.
    IgesType {
        /// The number.
        number: u32,
    },
}

/// Why an entity did not come in as the file has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeftOutWhy {
    /// A kind that is not drawn: a text, a dimension, a surface, a hatch.
    NotRead,
    /// Its numbers make no curve (not finite, counts that do not fit): left out.
    Invalid,
    /// Its numbers make no curve, but it was drawn another way the file allows (a spline through its fit points):
    /// not quite what the file meant.
    Redrawn,
}

/// What the curves of a drawing are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// What the file places.
    Placed,
    /// The file places nothing and only defines subfigures - a library - so the definitions are what is shown.
    DefinitionsOnly,
}

/// The curves a drawing holds, read from its bytes, and what of it did not come in. A DXF or an SVG that draws
/// nothing comes back with no curve and its counts, so a drawing of texts alone still names its texts;
/// an IGES that draws nothing is refused, as the released `read_iges_drawing` refused it:
/// IGES lands as solids in the table, and its drawing is read here only when the kernel finds no solid in it.
///
/// # Errors
///
/// [`FileRefusal::NotReadHere`] for a format that is no drawing; else what the format's reader found: bytes of
/// another format, nesting past the limit, more curves or placements than `limits`, an IGES that draws nothing.
pub fn read_drawing(bytes: &[u8], format: FormatId, limits: &ReadLimits) -> Result<DrawingCurves, FileRefusal> {
    let mut pen = Pen::new(Budget::new(limits));
    let read = match format {
        FormatId::Dxf => dxf_read::read(bytes, &mut pen)?,
        FormatId::Svg => svg_read::read(bytes, &mut pen)?,
        FormatId::Iges => iges::read(bytes, &mut pen)?,
        FormatId::Qcad
        | FormatId::Qpart
        | FormatId::Step
        | FormatId::Stl
        | FormatId::Obj
        | FormatId::Ply
        | FormatId::Glb
        | FormatId::ThreeMf
        | FormatId::Amf => return Err(FileRefusal::NotReadHere { format }),
    };
    if pen.curves.is_empty() && format == FormatId::Iges {
        return Err(FileRefusal::Empty { format });
    }
    let left_out =
        pen.left.into_iter().map(|(key, count)| LeftOutCount { what: key.what, count, why: key.why }).collect();
    Ok(DrawingCurves { curves: pen.curves, left_out, unit: read.unit, shown: read.shown })
}

/// The bytes of a drawing file holding `curves`.
///
/// # Errors
///
/// [`FileRefusal::NotWrittenHere`] for a format that is no drawing; [`FileRefusal::Empty`] for no curves;
/// [`FileRefusal::NotFinite`] for a curve that is not finite.
pub fn write_drawing(curves: &[Curve], format: FormatId) -> Result<Vec<u8>, FileRefusal> {
    if curves.is_empty() {
        return Err(FileRefusal::Empty { format });
    }
    if let Some(k) = curves.iter().position(|c| !c.is_finite()) {
        let at = crate::refusal::FileSpot::Element { kind: crate::refusal::ElementKind::Curve, number: k + 1 };
        // a curve is judged whole: no single number of it is named
        return Err(FileRefusal::NotFinite { format, at, read: String::new() });
    }
    match format {
        FormatId::Dxf => dxf_write::write(curves),
        FormatId::Svg => Ok(svg_write::write(curves)),
        FormatId::Qcad
        | FormatId::Qpart
        | FormatId::Step
        | FormatId::Iges
        | FormatId::Stl
        | FormatId::Obj
        | FormatId::Ply
        | FormatId::Glb
        | FormatId::ThreeMf
        | FormatId::Amf => Err(FileRefusal::NotWrittenHere { format }),
    }
}

/// What a reader says of its file beside its curves.
pub(crate) struct ReadDrawing {
    pub(crate) unit: FileUnitSeen,
    pub(crate) shown: Shown,
}

/// A kind of entity and why, the key of a count.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LeftKey {
    what: EntityName,
    why: LeftOutWhy,
}

/// Where the curves of a read go, with the counts of what did not come in and the budget they spend.
pub(crate) struct Pen {
    curves: Vec<Curve>,
    left: BTreeMap<LeftKey, u64>,
    budget: Budget,
}

impl Pen {
    fn new(budget: Budget) -> Pen {
        Pen { curves: Vec::new(), left: BTreeMap::new(), budget }
    }

    /// One more curve. A line of no length is no curve and is passed over.
    pub(crate) fn push(&mut self, curve: Curve) -> Result<(), FileRefusal> {
        if let Curve::Line(s) = &curve {
            let length = s.from.distance(s.to);
            // a length that is not a number keeps the line, for the check of its entity to leave it out by name
            if length <= qymcad_math::tol::SAME_POINT.mm {
                return Ok(());
            }
        }
        self.budget.curve()?;
        self.curves.push(curve);
        Ok(())
    }

    /// How many curves so far: the mark an entity's curves start at.
    pub(crate) fn mark(&self) -> usize {
        self.curves.len()
    }

    /// Whether the curves since `mark` are all finite; those that are not leave out the whole entity, counted.
    ///
    /// A number that is not a number leaves its entity out, named: readers parse `nan`, `inf` and `1e400` as
    /// numbers, and a finite one can overflow under the place of a block. Reported behaviour: a LINE at x = nan came
    /// into the sketch as a NaN point with no word, and one at x = inf panicked in the weld of the sketch's ends.
    pub(crate) fn keep_finite(&mut self, mark: usize, what: &EntityName) -> bool {
        let bad = self.curves.get(mark..).is_some_and(|c| c.iter().any(|c| !c.is_finite()));
        if bad {
            self.curves.truncate(mark);
            self.count(what.clone(), LeftOutWhy::Invalid);
        }
        !bad
    }

    /// One more entity of `what` that did not come in, for `why`.
    pub(crate) fn count(&mut self, what: EntityName, why: LeftOutWhy) {
        *self.left.entry(LeftKey { what, why }).or_insert(0) += 1;
    }

    /// The budget, for the placements of a reader.
    pub(crate) fn budget(&mut self) -> &mut Budget {
        &mut self.budget
    }
}

/// The name of a kind of entity.
pub(crate) fn named(name: &str) -> EntityName {
    EntityName::Named { name: name.to_owned() }
}
