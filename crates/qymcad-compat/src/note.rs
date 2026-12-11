//! What bringing a file to the current schema did: from which schema, and what found no place in the current one.
//! Said to the person once, when the file is opened: a warning naming each kind of record left out and how many, or a
//! plain word that the file was brought up when nothing was.

use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

/// The kinds of saved data a step finds no place for in the current schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LeftWhat {
    /// A name given to a body: bodies have no names of their own now, a part is named.
    BodyName,
    /// A body brought in from a mesh file without a step that makes it: there is nothing to make it from again.
    BodyWithoutStep,
    /// A step that reads a body which is gone, and every step after it that reads its result.
    StepWithoutBody,
    /// A step whose sketch or contours are gone.
    StepWithoutProfile,
    /// A dimension of a sketch whose number has no place now: zero, or past the range of its kind.
    Dimension,
    /// A formula the reader of formulas refuses; the number it came to is kept.
    Formula,
    /// A formula kept under a number that has no place now.
    FormulaWithoutPlace,
    /// A name given to a value that is gone or has no place now.
    ValueName,
    /// A parameter whose name a formula cannot read (a name taken twice, the name of a constant).
    ParamName,
    /// A datum point standing at a vertex: it stays where it last stood, no longer following the vertex.
    PointAtVertex,
    /// A projection whose body is gone: its curves stay as plain curves of the sketch.
    ProjectionWithoutBody,
    /// A projection whose body is built at or after its sketch: it cannot follow a body that does not stand yet, and
    /// its curves stay as plain curves of the sketch.
    ProjectionOfLaterBody,
    /// A pattern of a sketch one of whose curves is gone: its copies stay as plain curves of the sketch.
    PatternWithoutSource,
    /// A figure of a sketch (a rectangle, a polygon, a slot) one of whose points or curves is gone: its curves that stay
    /// are plain curves of the sketch.
    FigureWithoutCurves,
    /// A sketch placed on a face of a body that is gone: it lies on the XY plane.
    SketchWithoutFace,
    /// The marks of references found by place that the person had not yet accepted.
    PlacedMark,
    /// A record of the assembly (a connector, a joint, a mate, a relation, a reference) standing on something gone.
    AssemblyRecord,
}

impl LeftWhat {
    /// The catalogue key naming this kind with its count, taking `{ $count }`.
    #[must_use]
    pub fn key(self) -> Key {
        match self {
            LeftWhat::BodyName => key!("upgrade-left-body-name"),
            LeftWhat::BodyWithoutStep => key!("upgrade-left-body-without-step"),
            LeftWhat::StepWithoutBody => key!("upgrade-left-step-without-body"),
            LeftWhat::StepWithoutProfile => key!("upgrade-left-step-without-profile"),
            LeftWhat::Dimension => key!("upgrade-left-dimension"),
            LeftWhat::Formula => key!("upgrade-left-formula"),
            LeftWhat::FormulaWithoutPlace => key!("upgrade-left-formula-without-place"),
            LeftWhat::ValueName => key!("upgrade-left-value-name"),
            LeftWhat::ParamName => key!("upgrade-left-param-name"),
            LeftWhat::PointAtVertex => key!("upgrade-left-point-at-vertex"),
            LeftWhat::ProjectionWithoutBody => key!("upgrade-left-projection-without-body"),
            LeftWhat::ProjectionOfLaterBody => key!("upgrade-left-projection-of-later-body"),
            LeftWhat::PatternWithoutSource => key!("upgrade-left-pattern-without-source"),
            LeftWhat::FigureWithoutCurves => key!("upgrade-left-figure-without-curves"),
            LeftWhat::SketchWithoutFace => key!("upgrade-left-sketch-without-face"),
            LeftWhat::PlacedMark => key!("upgrade-left-placed-mark"),
            LeftWhat::AssemblyRecord => key!("upgrade-left-assembly-record"),
        }
    }

    /// Every kind, in the order of the enum: what a table test over all kinds walks.
    pub const ALL: [LeftWhat; 17] = [
        LeftWhat::BodyName,
        LeftWhat::BodyWithoutStep,
        LeftWhat::StepWithoutBody,
        LeftWhat::StepWithoutProfile,
        LeftWhat::Dimension,
        LeftWhat::Formula,
        LeftWhat::FormulaWithoutPlace,
        LeftWhat::ValueName,
        LeftWhat::ParamName,
        LeftWhat::PointAtVertex,
        LeftWhat::ProjectionWithoutBody,
        LeftWhat::ProjectionOfLaterBody,
        LeftWhat::PatternWithoutSource,
        LeftWhat::FigureWithoutCurves,
        LeftWhat::SketchWithoutFace,
        LeftWhat::PlacedMark,
        LeftWhat::AssemblyRecord,
    ];
}

/// One kind of saved data left out, and how many of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LeftOut {
    /// The kind.
    pub what: LeftWhat,
    /// How many.
    pub count: u32,
}

/// What bringing a file to the current schema did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpgradeNote {
    /// The schema the file was written in.
    pub from: u32,
    /// The schema it was brought to.
    pub to: u32,
    /// What found no place, each kind once, in the order of [`LeftWhat`]; empty when everything did.
    pub left_out: Vec<LeftOut>,
}

impl Said for UpgradeNote {
    fn phrase(&self) -> Phrase {
        let schemas = |phrase: Phrase| phrase.with("from", Arg::count(self.from)).with("to", Arg::count(self.to));
        if self.left_out.is_empty() {
            return schemas(Phrase::new(key!("upgrade-brought")));
        }
        let list = self
            .left_out
            .iter()
            .map(|left| Arg::Phrase(Box::new(Phrase::new(left.what.key()).with("count", Arg::count(left.count)))))
            .collect();
        schemas(Phrase::new(key!("upgrade-brought-left-out"))).with("left", Arg::List(list))
    }

    fn tone(&self) -> Tone {
        if self.left_out.is_empty() { Tone::Info } else { Tone::Warning }
    }
}
