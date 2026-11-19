//! The numbers of a kind worked out and judged by their specs: the one evaluation a feature check and a datum check
//! read ([`Work`]).
//!
//! The numbers of a node being changed are judged together by the document's door for several inputs
//! ([`check_values`]): every new number in place at once, so a formula that reads another number of its own node,
//! directly or through a parameter or another value of the document, is judged against the values the change writes.
//! Reported behaviour: a box whose height read `15 - depth` was changed to a depth of 15; the height was judged against
//! the old depth of 5, taken, and the node went red at the next evaluation with a height of zero. A number the node
//! does not hold yet (a counterbore's second diameter on a plain hole reopened as a counterbore) and every number of a
//! node not made yet are worked out here: a formula reads the names of the document as the last revision evaluated
//! them, and the names given to the node's own numbers read their new values.

use std::borrow::Cow;
use std::collections::BTreeMap;

use qymcad_doc::{
    DocView, Evaluation, FeatureField, FeatureValue, Id, Node, Refusal, RefusalPlace, SpecSource, Value, ValueChange,
    ValueInput, ValueKey, ValueRefusal, check_values, evaluate,
};
use qymcad_value::{Ident, Scope, ValueSpec};

use super::table::{At, Number, Read, place, value_refused, whole};
use crate::{FieldTable, Specs};

/// Every number of a kind evaluated and judged by its spec, in the order of the kind's fields.
///
/// # Errors
///
/// The first number that does not evaluate (its formula, a circle through the node's own names) or is outside its
/// spec, placed at its field.
pub(super) fn evaluated<'a>(mut read: Read<'a>, numbers: &[Number<'_>]) -> Result<Read<'a>, Refusal> {
    let together = together(read.view, read.at, numbers)?;
    let typed = numbers
        .iter()
        .map(|n| Typed {
            field: n.decl.field,
            value: n.value,
            spec: n.decl.spec,
            at: place(read.at, n.decl.field, n.decl.label),
        })
        .collect();
    let names = match read.at {
        At::Node(node) => read
            .view
            .names()
            .all()
            .filter_map(|given| match given.key {
                ValueKey::Feature(value) if value.node == node => {
                    Some(OwnName { name: given.name.clone(), field: value.field })
                }
                ValueKey::Feature(_)
                | ValueKey::Param(_)
                | ValueKey::Dimension(_)
                | ValueKey::Datum(_)
                | ValueKey::Joint(_)
                | ValueKey::Connector(_)
                | ValueKey::Relation(_)
                | ValueKey::SketchItem(_)
                | ValueKey::CompPattern(_) => None,
            })
            .collect(),
        At::New => Vec::new(),
    };
    let mut work =
        Work::new(read.view, Numbers { whole: whole(read.at), typed, done: together, names }).over(read.evaluation);
    for number in numbers {
        let judged = work.number(number.decl.field, &mut Vec::new())?;
        read.hold(&number.decl, judged);
    }
    Ok(read)
}

/// The numbers of a node being changed that the node holds now, judged together by [`check_values`] against the specs
/// the new operation declares; none for a node not made yet.
///
/// # Errors
///
/// The refusal of the first such number, placed at its value.
fn together(view: DocView<'_>, at: At, numbers: &[Number<'_>]) -> Result<BTreeMap<FeatureField, f64>, Refusal> {
    let At::Node(node) = at else {
        return Ok(BTreeMap::new());
    };
    let Some(held) = view.node(node) else {
        return Ok(BTreeMap::new());
    };
    let changes: Vec<ValueChange> = numbers
        .iter()
        .filter(|n| held.kind.decl(n.decl.field).is_some())
        .map(|n| ValueChange {
            key: ValueKey::Feature(FeatureValue { node, field: n.decl.field }),
            input: n.value.input().clone(),
        })
        .collect();
    let set = check_values(&view, &changes, &Declared { node, numbers })?;
    Ok(set
        .into_iter()
        .filter_map(|s| match s.key {
            ValueKey::Feature(value) => Some((value.field, s.number)),
            ValueKey::Param(_)
            | ValueKey::Dimension(_)
            | ValueKey::Datum(_)
            | ValueKey::Joint(_)
            | ValueKey::Connector(_)
            | ValueKey::Relation(_)
            | ValueKey::SketchItem(_)
            | ValueKey::CompPattern(_) => None,
        })
        .collect())
}

/// The specs a change of a node is judged by: its own numbers by what the new operation declares (its choices may
/// narrow a field differently from the operation stored), every other value by its owner in the document.
struct Declared<'s, 'k> {
    node: Id<Node>,
    numbers: &'s [Number<'k>],
}

impl SpecSource for Declared<'_, '_> {
    fn spec(&self, view: DocView<'_>, key: &ValueKey) -> ValueSpec {
        if let ValueKey::Feature(value) = key
            && value.node == self.node
            && let Some(number) = self.numbers.iter().find(|n| n.decl.field == value.field)
        {
            return number.decl.spec;
        }
        Specs.spec(view, key)
    }
}

/// One typed number of a record being worked out: which number it is, the value stored, the spec it is judged by and
/// where a refusal of it lands. A feature's numbers and a datum's are worked out alike, keyed by their own fields.
pub(super) struct Typed<'k, K> {
    /// Which number.
    pub(super) field: K,
    /// The value the record holds there.
    pub(super) value: &'k Value,
    /// The spec it is judged by.
    pub(super) spec: ValueSpec,
    /// Where a refusal of it lands.
    pub(super) at: RefusalPlace,
}

/// A name given to a number of the record being changed.
pub(super) struct OwnName<K> {
    /// The name.
    pub(super) name: Ident,
    /// The number it names.
    pub(super) field: K,
}

/// What one working out takes: the numbers of a record, those judged already, and the names of its own numbers.
pub(super) struct Numbers<'k, K> {
    /// Where a refusal of the record as a whole lands.
    pub(super) whole: RefusalPlace,
    /// Its numbers.
    pub(super) typed: Vec<Typed<'k, K>>,
    /// The numbers judged already, together with the values the change writes ([`check_values`]).
    pub(super) done: BTreeMap<K, f64>,
    /// The names given to its numbers; none for a record not made yet.
    pub(super) names: Vec<OwnName<K>>,
}

/// Where one number stands in its working out.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Worked {
    /// Not worked out yet.
    Waiting,
    /// Being worked out: a formula that reaches it again reads itself.
    Working,
    /// Worked out and judged.
    Done(f64),
}

/// One number and where its working out stands.
struct Slot<'k, K> {
    number: Typed<'k, K>,
    worked: Worked,
}

/// THE working out of the numbers of one record, a feature's or a datum's: a literal taken as it is, a formula read
/// against the names of the document as the last revision evaluated them, the names of the record's own numbers read
/// as their new values (worked out first, a circle through them refused), every number judged by its spec.
pub(super) struct Work<'v, 'k, K> {
    view: DocView<'v>,
    whole: RefusalPlace,
    slots: BTreeMap<K, Slot<'k, K>>,
    /// The names given to the numbers of the record being changed, with the number each names.
    own: BTreeMap<Ident, K>,
    /// The same names by the number they name.
    named: BTreeMap<K, Ident>,
    /// The document's evaluation: the revision's own when the work was given it, else made the first time a formula
    /// reads a name of the document.
    scope: Option<Cow<'v, Evaluation>>,
}

impl<'v, 'k, K: Copy + Ord> Work<'v, 'k, K> {
    /// The working out of `numbers` against `view`.
    pub(super) fn new(view: DocView<'v>, numbers: Numbers<'k, K>) -> Work<'v, 'k, K> {
        let Numbers { whole, typed, done, names } = numbers;
        let mut slots = BTreeMap::new();
        for number in typed {
            let worked = done.get(&number.field).map_or(Worked::Waiting, |n| Worked::Done(*n));
            slots.insert(number.field, Slot { number, worked });
        }
        let mut own = BTreeMap::new();
        let mut named = BTreeMap::new();
        for given in names {
            own.insert(given.name.clone(), given.field);
            named.insert(given.field, given.name);
        }
        Work { view, whole, slots, own, named, scope: None }
    }

    /// The same work reading the names of the document from `evaluation`, the evaluation of the revision checked.
    #[must_use]
    pub(super) fn over(mut self, evaluation: Option<&'v Evaluation>) -> Work<'v, 'k, K> {
        self.scope = evaluation.map(Cow::Borrowed);
        self
    }

    /// The number of `field` worked out and judged; `chain` holds the numbers being worked out on the way to it.
    ///
    /// # Errors
    ///
    /// A number the record does not hold; a formula that does not evaluate or reaches its own number again; a number
    /// outside its spec. Placed at the number.
    pub(super) fn number(&mut self, field: K, chain: &mut Vec<K>) -> Result<f64, Refusal> {
        let Some(slot) = self.slots.get_mut(&field) else {
            return Err(value_refused(ValueRefusal::NoSuchValue, self.whole.clone()));
        };
        let value = slot.number.value;
        let spec = slot.number.spec;
        let at = slot.number.at.clone();
        match slot.worked {
            Worked::Done(n) => return Ok(n),
            Worked::Working => {
                return Err(value_refused(ValueRefusal::Circle { chain: self.circle(field, chain) }, at));
            }
            Worked::Waiting => slot.worked = Worked::Working,
        }
        chain.push(field);
        let raw = match value.input() {
            ValueInput::Literal(n) => *n,
            ValueInput::Formula(formula) => {
                formula.units_fit(spec.quantity).map_err(|e| value_refused(ValueRefusal::Expr(e), at.clone()))?;
                if let Some(n) = formula.as_literal() {
                    n
                } else {
                    let mut new = BTreeMap::new();
                    for name in formula.names() {
                        if let Some(sibling) = self.own.get(name).copied()
                            && self.slots.contains_key(&sibling)
                        {
                            new.insert(name.clone(), self.number(sibling, chain)?);
                        }
                    }
                    let view = self.view;
                    let base = self.scope.get_or_insert_with(|| Cow::Owned(evaluate(view.doc(), &Specs)));
                    formula
                        .eval(&Overlay { own: &self.own, new: &new, base })
                        .map_err(|e| value_refused(ValueRefusal::Expr(e), at.clone()))?
                }
            }
        };
        let judged = spec.judge(raw).map_err(|e| value_refused(ValueRefusal::Limit(e), at))?;
        chain.pop();
        if let Some(slot) = self.slots.get_mut(&field) {
            slot.worked = Worked::Done(judged);
        }
        Ok(judged)
    }

    /// The names of the circle that reaches `field` again, its name first and last.
    fn circle(&self, field: K, chain: &[K]) -> Vec<Ident> {
        let from = chain.iter().position(|f| *f == field).unwrap_or(0);
        chain.iter().skip(from).chain(core::iter::once(&field)).filter_map(|f| self.named.get(f).cloned()).collect()
    }
}

/// The names a formula of the kind reads: a name given to a number of the node being changed reads that number's new
/// value, worked out first; a name given to a number the change no longer holds reads nothing, as it will once the
/// change takes the name off; every other name reads the document's evaluation.
struct Overlay<'s, K> {
    own: &'s BTreeMap<Ident, K>,
    new: &'s BTreeMap<Ident, f64>,
    base: &'s Evaluation,
}

impl<K> Scope for Overlay<'_, K> {
    fn value_of(&self, name: &Ident) -> Option<f64> {
        if self.own.contains_key(name) { self.new.get(name).copied() } else { self.base.value_of(name) }
    }
}
