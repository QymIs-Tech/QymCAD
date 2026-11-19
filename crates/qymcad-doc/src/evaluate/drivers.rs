//! The values a formula may read by name - the drivers - with where each lives and its number, for the completion
//! list of a field and the parameters table.
//!
//! A name alone does not say which part it lives in; the path does. A path is a list of records from the top
//! assembly down to the owner (the top assembly itself left out, being the same for everyone), each with its
//! [`Name`], so the words of an automatic name are chosen by the person's language at display time, by the one door
//! [`crate::display_name`] of the record the step names.

use qymcad_value::{Ident, Quantity};

use crate::{AnyId, DocView, Evaluation, Name, SpecSource, ValueFault, ValueKey};

/// A value that has a name, as completion and the parameters table show it.
#[derive(Clone, Debug, PartialEq)]
pub struct DriverRow {
    /// The name, as a formula reads it.
    pub name: Ident,
    /// The value it names.
    pub key: ValueKey,
    /// Where the value lives; empty for a parameter, which lives in the document.
    pub path: DriverPath,
    /// Its number, or why it has none.
    pub value: Result<f64, ValueFault>,
    /// What the number measures, from the value's spec: the digits and the unit the row shows it with, so a length
    /// reads `12.5 mm` and an angle `30.0 deg` as their fields show them.
    pub quantity: Quantity,
}

/// Where a named value lives: the records from the top assembly down to its owner.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DriverPath {
    /// The records, outermost first.
    pub steps: Vec<DriverStep>,
}

/// One record of a driver's path.
#[derive(Clone, Debug, PartialEq)]
pub struct DriverStep {
    /// The record.
    pub item: AnyId,
    /// Its name.
    pub name: Name,
}

/// Every named value of the document: the parameters in id order, then the other named values in the order they were
/// named. The order is stable, so a completion list does not jump between frames. Computed once per revision from the
/// revision's [`Evaluation`]; a field filters the rows with [`drivers_matching`] on every keystroke. The quantity of
/// each row is its value's spec as `specs` declares it, the same spec its own field judges by.
#[must_use]
pub fn drivers(view: &DocView<'_>, evaluation: &Evaluation, specs: &dyn SpecSource) -> Vec<DriverRow> {
    let mut rows = Vec::new();
    for param in view.params().iter() {
        let key = ValueKey::Param(param.id);
        let value = evaluation.number(&key);
        let quantity = specs.spec(*view, &key).quantity;
        rows.push(DriverRow { name: param.name.clone(), key, path: DriverPath::default(), value, quantity });
    }
    for entry in view.names().all() {
        rows.push(DriverRow {
            name: entry.name.clone(),
            key: entry.key.clone(),
            path: path_of(*view, entry.key),
            value: evaluation.number(entry.key),
            quantity: specs.spec(*view, entry.key).quantity,
        });
    }
    rows
}

/// The rows matching what has been typed, best first: the name starting with it, then the name holding it, then a
/// typed name on the path holding it; case is ignored. A match at the start of the name ranks first, or typing `len`
/// would put a value of `Part.Sketch` whose name merely holds the letters somewhere first. An empty query keeps every
/// row, so the list opens before the first letter. Rows of one rank keep their order.
#[must_use]
pub fn drivers_matching<'r>(rows: &'r [DriverRow], query: &str) -> Vec<&'r DriverRow> {
    let wanted = query.trim().to_lowercase();
    let mut ranked = Vec::new();
    for row in rows {
        if let Some(rank) = rank_of(row, &wanted) {
            ranked.push(Ranked { rank, row });
        }
    }
    ranked.sort_by_key(|ranked| ranked.rank);
    ranked.into_iter().map(|ranked| ranked.row).collect()
}

/// How well a row matches a query.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// The name starts with the query.
    NameStarts,
    /// The name holds the query.
    NameHolds,
    /// A typed name on the path holds the query.
    PathHolds,
}

/// A row with its rank.
struct Ranked<'r> {
    rank: Rank,
    row: &'r DriverRow,
}

fn rank_of(row: &DriverRow, wanted: &str) -> Option<Rank> {
    let name = row.name.as_str().to_lowercase();
    if name.starts_with(wanted) {
        Some(Rank::NameStarts)
    } else if name.contains(wanted) {
        Some(Rank::NameHolds)
    } else if row.path.steps.iter().any(|step| given_holds(&step.name, wanted)) {
        Some(Rank::PathHolds)
    } else {
        None
    }
}

/// Whether a name the person typed holds the query. An automatic name has no letters until the catalogue gives it
/// some, so it is matched by the field that shows it, not here.
fn given_holds(name: &Name, wanted: &str) -> bool {
    match name {
        Name::Given(text) => text.to_lowercase().contains(wanted),
        Name::Auto(_) => false,
    }
}

/// Where the value under `key` lives: the path of the record it lives in ([`crate::record_place`]); none for a
/// parameter of the document.
pub(crate) fn path_of(view: DocView<'_>, key: &ValueKey) -> DriverPath {
    crate::value_record(key)
        .and_then(|record| crate::record_place(view, record))
        .map(|place| place.path)
        .unwrap_or_default()
}
