//! THE ORDER THE OPERATIONS AND THEIR COPIES ARE CUT IN. The one job owned here: the plan of a setup read as the goings
//! of the cutter ([`OpCut`]) - an operation at every copy, or operations standing one after another cut copy by copy
//! ([`CopiesOrder::WholePart`]), but one that cuts the rest, which is planned at all its copies at once - for the
//! programs, the simulation and the count of the changes of the cutter alike.

use crate::{CamSection, CopiesOrder, CopyCut, CutsWhat, OpCopies, OperationId, RowEntry, RowUse, SetupId};

/// One going of the cutter: an operation and the copies of it cut then.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OpCut {
    /// The operation.
    pub operation: OperationId,
    /// Its copies.
    pub cut: CopyCut,
}

impl OpCut {
    /// The operation `operation` at every copy.
    #[must_use]
    pub fn every(operation: OperationId) -> OpCut {
        OpCut { operation, cut: CopyCut::Every }
    }
}

/// Operations standing one after another to be cut copy by copy, and their copies.
struct Run<'a> {
    rows: Vec<OperationId>,
    copies: &'a OpCopies,
}

impl Run<'_> {
    /// The run laid into `cuts`: all its operations at the first copy, then at the next. One operation alone is cut at
    /// every copy at once: the order is the same.
    fn laid_into(self, cuts: &mut Vec<OpCut>) {
        if let [alone] = self.rows.as_slice() {
            cuts.push(OpCut::every(*alone));
            return;
        }
        for copy in 0..self.copies.count() {
            cuts.extend(self.rows.iter().map(|row| OpCut { operation: *row, cut: CopyCut::At(copy) }));
        }
    }
}

impl CamSection {
    /// THE CUTS OF THE SETUP `setup` in the order they are made: its operations worked, those standing one after
    /// another at the same copies and asked by whole parts cut copy by copy.
    #[must_use]
    pub fn cuts_in(&self, setup: SetupId) -> Vec<OpCut> {
        cuts_of(self.rows_worked(setup))
    }

    /// The rows of `setup` that are worked, its manual steps among them, in the order of the plan.
    pub(crate) fn rows_worked(&self, setup: SetupId) -> impl Iterator<Item = RowEntry<'_>> {
        self.rows().filter(move |row| row.used == RowUse::Worked && row.row.setup() == setup)
    }

    /// The cuts of the operations of `setup` that `written` holds for, those of the setup ([`CamSection::cuts_in`]) in
    /// their order: what is left out changes nothing of when the others are cut, and the zero one of them moves is
    /// told to the next. An operation left with no other between its copies is cut at every copy at once.
    pub(crate) fn cuts_among(&self, setup: SetupId, written: impl Fn(OperationId) -> bool) -> Vec<OpCut> {
        let cuts: Vec<OpCut> = self.cuts_in(setup).into_iter().filter(|one| written(one.operation)).collect();
        let runs = cuts.chunk_by(|one, next| one.operation == next.operation);
        runs.flat_map(|run| match run {
            [first, _, ..] => vec![OpCut::every(first.operation)],
            [_] | [] => run.to_vec(),
        })
        .collect()
    }
}

/// The cuts of the rows `rows` in their order: a manual step between two operations parts them, as do other copies
/// and an operation that cuts the rest: what is left is found, and its path laid, at every copy at once.
pub(crate) fn cuts_of<'a>(rows: impl Iterator<Item = RowEntry<'a>>) -> Vec<OpCut> {
    let mut cuts = Vec::new();
    let mut run: Option<Run<'_>> = None;
    for RowEntry { id, row, .. } in rows {
        let op = row.operation();
        let joined = op.filter(|op| op.order == CopiesOrder::WholePart && op.copies.refused().is_none());
        let joined = joined.filter(|op| !op.copies.is_one() && op.kind.cuts() == CutsWhat::Whole);
        if let (Some(op), Some(held)) = (joined, run.as_mut())
            && *held.copies == op.copies
        {
            held.rows.push(id);
            continue;
        }
        if let Some(done) = run.take() {
            done.laid_into(&mut cuts);
        }
        match joined {
            Some(op) => run = Some(Run { rows: vec![id], copies: &op.copies }),
            None if op.is_some() => cuts.push(OpCut::every(id)),
            None => {}
        }
    }
    if let Some(done) = run {
        done.laid_into(&mut cuts);
    }
    cuts
}
