//! What a pass knows of a sketch as its constraints place it: not looked at, standing where they place it, or a copy
//! solved for building with the record it was solved from.

use std::sync::Arc;

use qymcad_doc::SketchRec;

/// What a pass knows of a sketch as its constraints place it.
#[derive(Clone, Debug, PartialEq)]
pub enum SketchSettled {
    /// Not looked at: a sketch read back from the cache of a file; the next pass solves it as it takes it.
    Unchecked,
    /// The sketch stands where its constraints place it: it is built as held.
    AsHeld,
    /// Its constraints place it elsewhere: the record it was solved from and the copy built from in its place.
    Copy(Arc<SettledCopy>),
}

/// A sketch solved for building, and the record it was solved from.
#[derive(Clone, Debug, PartialEq)]
pub struct SettledCopy {
    /// The record as the document held it when it was solved.
    pub from: SketchRec,
    /// The sketch as its constraints place it.
    pub copy: SketchRec,
}

impl SketchSettled {
    /// The settled state of `held` solved by the pass: [`SketchSettled::Copy`] of what [`qymcad_ops::solved_copy`]
    /// gives, or [`SketchSettled::AsHeld`].
    pub(crate) fn of(held: &SketchRec, solved: Option<SketchRec>) -> SketchSettled {
        match solved {
            Some(copy) => SketchSettled::Copy(Arc::new(SettledCopy { from: held.clone(), copy })),
            None => SketchSettled::AsHeld,
        }
    }

    /// The sketch the nodes reading `held` are built from: the copy, while it was solved from this very record (the
    /// stores of a record no edit touched are shared, so a later revision's edit is seen at once), else `held`.
    pub(crate) fn built_from<'s>(&'s self, held: &'s SketchRec) -> &'s SketchRec {
        match self {
            SketchSettled::Copy(settled)
                if settled.from.points.shares(&held.points)
                    && settled.from.entities.shares(&held.entities)
                    && settled.from.constraints.shares(&held.constraints) =>
            {
                &settled.copy
            }
            SketchSettled::Copy(_) | SketchSettled::Unchecked | SketchSettled::AsHeld => held,
        }
    }
}
