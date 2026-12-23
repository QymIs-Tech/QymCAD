//! Every value of a document worked out, in one pass, by one algorithm.
//!
//! A value is a literal or a formula over names ([`crate::ValueInput`]); a name belongs to exactly one value
//! ([`crate::Names`] for every value but a parameter, whose name is its record's). [`evaluate`] builds the graph of
//! which value reads which, finds the circles in one pass (Tarjan) and works the rest out in dependency order, each
//! value after the values it reads, so no value from an earlier evaluation goes into the next one. A value that has no
//! number gets a [`ValueFault`] saying why; there is no fallback to an older number.
//!
//! The same algorithm answers the field on every keystroke ([`crate::check_value`]): the document's values are copied
//! into a table, the typed input replaces the value under the key, and only what that key reaches is worked out, then
//! judged against the key's [`qymcad_value::ValueSpec`]. The field, the faults list, the parameters table and the
//! rebuild therefore read one answer.
//!
//! Reported behaviour: the values started from the ones before and went round up to eight times; a circle grew on
//! every evaluation, and a chain of twelve standing in reverse order stopped at its ninth name.

mod drivers;
pub(crate) mod names;
pub(crate) mod table;
pub(crate) mod walk;
pub(crate) mod written;

pub use drivers::*;

use std::collections::BTreeMap;

use qymcad_phrase::{Phrase, Said, Tone};
use qymcad_value::{ExprError, Ident, LimitError, Scope, ValueSpec};

use crate::{DocView, Document, Value, ValueKey, ValueRefusal};

/// Where the spec of each value comes from: the operation field tables, the dimension kinds, the joint kinds and the
/// parameter rule, all owned by `qymcad-ops`. The document crate asks; it never declares a range itself, so a range
/// lives in one place and the field, Apply, the file reader and the rebuild judge by the same spec.
///
/// The spec of a value depends on its owner (the kind of a node, of a dimension, of a joint), so every question
/// carries the document the value is judged in: a source holds no copy of the owners that could lag behind an edit.
/// It reads the owner alone, never the points of a sketch: a step that writes no owner of a value keeps the values of
/// the revision before.
pub trait SpecSource {
    /// The spec of the value stored under `key` in the document `view` shows.
    fn spec(&self, view: DocView<'_>, key: &ValueKey) -> ValueSpec;
}

/// What evaluating a document gave: the number of every value that has one, and why each other value has none.
///
/// Derived data: computed from a document, never stored in it, never part of an undo step or of the dirty key. Every
/// key of the document is in exactly one of the two maps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Evaluation {
    values: BTreeMap<ValueKey, f64>,
    faults: BTreeMap<ValueKey, ValueFault>,
    names: BTreeMap<Ident, ValueKey>,
}

impl Evaluation {
    /// The number of the value under `key`, or why it has none.
    ///
    /// # Errors
    ///
    /// The value's [`ValueFault`]; [`ValueFault::Missing`] when the document holds no value under `key`.
    pub fn number(&self, key: &ValueKey) -> Result<f64, ValueFault> {
        if let Some(number) = self.values.get(key) {
            return Ok(*number);
        }
        Err(self.faults.get(key).cloned().unwrap_or(ValueFault::Missing))
    }

    /// The number of the value named `name`, or why it has none.
    ///
    /// # Errors
    ///
    /// The named value's [`ValueFault`]; [`ValueFault::Missing`] when no value has that name.
    pub fn number_of_name(&self, name: &Ident) -> Result<f64, ValueFault> {
        self.names.get(name).map_or(Err(ValueFault::Missing), |key| self.number(key))
    }

    /// Every value that has a number.
    #[must_use]
    pub fn values(&self) -> &BTreeMap<ValueKey, f64> {
        &self.values
    }

    /// Every value that has no number, with the reason: the one list of value faults of the program. Parameters,
    /// sketch dimensions, sketch items, feature numbers, datum, joint, connector, relation and pattern numbers all
    /// appear here.
    #[must_use]
    pub fn faults(&self) -> &BTreeMap<ValueKey, ValueFault> {
        &self.faults
    }

    pub(crate) fn from_parts(parts: EvaluationParts) -> Evaluation {
        Evaluation { values: parts.values, faults: parts.faults, names: parts.names }
    }
}

/// The three maps an evaluation is made of, as the table hands them over.
pub(crate) struct EvaluationParts {
    /// The numbers.
    pub(crate) values: BTreeMap<ValueKey, f64>,
    /// The faults.
    pub(crate) faults: BTreeMap<ValueKey, ValueFault>,
    /// Which value each name belongs to.
    pub(crate) names: BTreeMap<Ident, ValueKey>,
}

/// A formula checked on its own reads the document's names through the evaluation: a name with a number gives it, a
/// name with a fault or no owner gives nothing.
impl Scope for Evaluation {
    fn value_of(&self, name: &Ident) -> Option<f64> {
        self.names.get(name).and_then(|key| self.values.get(key)).copied()
    }
}

/// Why a value of the document has no number.
#[derive(Clone, Debug, PartialEq)]
pub enum ValueFault {
    /// The formula does not evaluate: an unknown name, a result that is not a number.
    Expr(ExprError),
    /// The value reads itself through a chain of names.
    Circle {
        /// The chain, the value's own name first and last: `a -> b -> a`.
        chain: Vec<Ident>,
    },
    /// The formula reads a name whose value has no number.
    NameWithoutValue {
        /// The first such name, in the order the formula reads them.
        name: Ident,
    },
    /// The number is outside the value's spec; for a count worked out from a formula, the nearest whole number is.
    Limit {
        /// How it is outside.
        error: LimitError,
    },
    /// The lower limit of a joint slot came out above its upper limit: both limits of the pair carry this fault.
    CrossedLimits {
        /// The lower limit as worked out.
        min: f64,
        /// The upper limit as worked out.
        max: f64,
    },
    /// The document holds no value under the key asked.
    Missing,
}

impl ValueFault {
    /// The same fact as a refusal: what a write door says when the value it was asked to write would have this fault.
    #[must_use]
    pub fn refusal(&self) -> ValueRefusal {
        match self {
            ValueFault::Expr(error) => ValueRefusal::Expr(error.clone()),
            ValueFault::Circle { chain } => ValueRefusal::Circle { chain: chain.clone() },
            ValueFault::NameWithoutValue { name } => ValueRefusal::NameWithoutValue { name: name.clone() },
            ValueFault::Limit { error } => ValueRefusal::Limit(*error),
            ValueFault::CrossedLimits { min, max } => ValueRefusal::CrossedLimits { min: *min, max: *max },
            ValueFault::Missing => ValueRefusal::NoSuchValue,
        }
    }
}

impl Said for ValueFault {
    fn phrase(&self) -> Phrase {
        self.refusal().phrase()
    }

    fn tone(&self) -> Tone {
        match self {
            ValueFault::Expr(_)
            | ValueFault::Circle { .. }
            | ValueFault::NameWithoutValue { .. }
            | ValueFault::Limit { .. }
            | ValueFault::CrossedLimits { .. }
            | ValueFault::Missing => Tone::Error,
        }
    }
}

/// One stored value with its key.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyedValue<'v> {
    /// Where it is stored.
    pub key: ValueKey,
    /// What is stored.
    pub value: &'v Value,
}

/// Every value stored in the document, with its key: the one walk over every [`ValueKey`] variant. Parameters first,
/// then sketches (dimensions, then items), nodes, datums, joints, connectors, relations and patterns of components,
/// each in id order. A slot that may hold a value and holds none (a free joint slot, an ellipse size left to the
/// geometry) is not listed.
pub fn value_keys<'v>(view: &'v DocView<'_>) -> impl Iterator<Item = KeyedValue<'v>> {
    walk::every(view).into_iter()
}

/// THE VALUE STORED UNDER `key`, found through the record that holds it: the one lookup of a key. `None` when the
/// record is gone, its kind has no such field, or the slot holds no value (a free joint slot). Reported behaviour:
/// every dimension row of a sketch's panel looked its value up each frame by listing every value of the document
/// ([`value_keys`]) and searching the list, a walk and a list made per row per frame.
#[must_use]
pub fn stored_value<'v>(view: &'v DocView<'_>, key: &ValueKey) -> Option<&'v Value> {
    match walk::slot(view, key) {
        walk::Slot::Held(value) => Some(value),
        walk::Slot::Empty | walk::Slot::Absent => None,
    }
}

/// Every value of the document worked out: numbers in dependency order, circles found, every number judged against
/// the spec `specs` declares for its key. Called once per committed revision by the history, with the settle of the
/// run as the spec source; everyone else reads the [`Evaluation`] of the revision.
///
/// A number outside its spec has no number here: it is a [`ValueFault::Limit`] in [`Evaluation::faults`], and the
/// values reading it are [`ValueFault::NameWithoutValue`]. A stored number that is not finite (a damaged file) is a
/// [`ValueFault::Limit`] too.
#[must_use]
pub fn evaluate(doc: &Document, specs: &dyn SpecSource) -> Evaluation {
    table::Table::of(doc.view()).evaluate(specs)
}
