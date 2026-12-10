//! What the behaviour of every kind is written with: a typed number of a kind with its declaration ([`Number`]), the
//! spans the fields take with the measurements that chose them, and what a kind's own check reads ([`Read`]).
//!
//! Every range of a feature field is written in the behaviour files of this module through the helpers here and
//! nowhere else. The spans are the ones the fields of the tool bars took, measured from the old tool rows; the
//! placeholder `-100000..100000` the bars wrote where nobody had measured is gone: a length is bounded by the longest
//! a field of the program takes ([`LONGEST`]), and a size that builds nothing at zero refuses zero.

use std::collections::BTreeMap;

use qymcad_doc::{
    AnyId, ComponentRec, FeatureField, FeatureValue, Id, InputSlot, Node, Refusal, RefusalPlace, Value, ValueKey,
    ValueRefusal,
};
use qymcad_phrase::{Key, Phrase};
use qymcad_value::{Code, Limits, NumberKind, Quantity, Range, ValueSpec, ZeroRule};

use crate::operation::said;
use crate::{FieldDecl, field_spec};

/// The longest length a feature field takes, either way: 10 m, where the fields of the tool bars end (the sketch's
/// own limit). Reported behaviour: a thickness of -30 was taken by a field whose limits were written at the widget as
/// -100000..100000 and refused nowhere else.
pub(crate) const LONGEST: f64 = Limits::MAX_SKETCH_LENGTH.mm;

/// The two ends of a span of numbers, both taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Span {
    /// The lowest number taken.
    pub(crate) min: f64,
    /// The highest number taken.
    pub(crate) max: f64,
}

impl Span {
    /// A span symmetric about zero, `-reach..reach`.
    pub(crate) const fn both_ways(reach: f64) -> Span {
        Span { min: -reach, max: reach }
    }
}

/// What a field takes: what it measures, its span, whether it takes fractions and whether zero is a value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Takes {
    quantity: Quantity,
    span: Span,
    number: NumberKind,
    zero: ZeroRule,
}

/// A size that builds nothing at zero: a length above zero.
pub(crate) const fn size(span: Span) -> Takes {
    Takes { quantity: Quantity::Length, span, number: NumberKind::Real, zero: ZeroRule::Refused }
}

/// A length where zero is a value: a shift, an offset, a run-out, a rounding left out.
pub(crate) const fn offset(span: Span) -> Takes {
    Takes { quantity: Quantity::Length, span, number: NumberKind::Real, zero: ZeroRule::Takes }
}

/// A length taken in `span`, or zero as a point below it: the radius of a rounding at a vertex, brought to nothing
/// there.
pub(crate) const fn point_or(span: Span) -> Takes {
    Takes { quantity: Quantity::Length, span, number: NumberKind::Real, zero: ZeroRule::Point }
}

/// An angle in degrees; `zero` says whether zero builds anything.
pub(crate) const fn angle(span: Span, zero: ZeroRule) -> Takes {
    Takes { quantity: Quantity::Angle, span, number: NumberKind::Real, zero }
}

/// A whole count above zero.
pub(crate) const fn count(span: Span) -> Takes {
    Takes { quantity: Quantity::Count, span, number: NumberKind::Whole, zero: ZeroRule::Refused }
}

/// A share strictly between nothing and the whole: the shoulder of a conic.
pub(crate) const fn ratio(span: Span) -> Takes {
    Takes { quantity: Quantity::Ratio, span, number: NumberKind::Real, zero: ZeroRule::Refused }
}

/// A share of a whole, shown and typed in per cent (`50 %` is 0.5): where along an edge a span or a point stands;
/// `zero` says whether the very start is a place.
pub(crate) const fn share(span: Span, zero: ZeroRule) -> Takes {
    Takes { quantity: Quantity::Share, span, number: NumberKind::Real, zero }
}

/// A factor above zero.
pub(crate) const fn factor(span: Span) -> Takes {
    Takes { quantity: Quantity::Scale, span, number: NumberKind::Real, zero: ZeroRule::Refused }
}

/// What one field of a kind takes: a row of a kind's table of spans, for [`declared`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Declared {
    /// The field.
    pub(crate) field: FeatureField,
    /// What it takes.
    pub(crate) takes: Takes,
}

/// What `field` takes by the rows of a kind's table of spans, when a row names it.
pub(crate) fn declared(rows: &[Declared], field: FeatureField) -> Option<Takes> {
    rows.iter().find(|row| row.field == field).map(|row| row.takes)
}

/// The spec of `field` taking what `takes` says. Every span of this module is written with `min <= max`; the table
/// test of the crate walks every declaration, so a span written the wrong way round shows there rather than refusing
/// every number. Here it widens to the field's unnarrowed spec instead of refusing.
pub(crate) fn spec_of(field: FeatureField, takes: Takes) -> ValueSpec {
    let range = Range::new(takes.span.min..=takes.span.max).unwrap_or(field_spec(field).range);
    ValueSpec { quantity: takes.quantity, range, number: takes.number, zero: takes.zero }
}

/// One typed number of a kind as it stands: its declaration and the value stored.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Number<'k> {
    /// The field, its spec and its caption.
    pub(crate) decl: FieldDecl,
    /// The value the kind holds there.
    pub(crate) value: &'k Value,
}

/// The number of `value` under `field`, captioned `label`, taking what `takes` says.
pub(crate) fn number(field: FeatureField, label: Key, takes: Takes, value: &Value) -> Number<'_> {
    Number { decl: FieldDecl { field, spec: spec_of(field, takes), label }, value }
}

/// The number of `value` under `field`, captioned `label`, taking what the kind's table of spans `takes_of` says: the
/// one place a span of a field is written, read both by the declarations of the kind and by [`kind_spec`] for a
/// node not made yet. A field the table does not name takes its unnarrowed spec.
///
/// [`kind_spec`]: super::kind_spec
pub(crate) fn listed(
    takes_of: fn(FeatureField) -> Option<Takes>,
    field: FeatureField,
    label: Key,
    value: &Value,
) -> Number<'_> {
    let spec = takes_of(field).map_or_else(|| field_spec(field), |takes| spec_of(field, takes));
    Number { decl: FieldDecl { field, spec, label }, value }
}

/// Where the kind being checked stands: a node not made yet, or the node it is the new operation of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum At {
    /// A node about to be made: its numbers are the inputs of the tool, named by their captions.
    New,
    /// An existing node whose operation is replaced.
    Node(Id<Node>),
}

/// What a kind's own check reads: the document, where the kind stands, and its numbers as they evaluate, each already
/// judged by its spec.
pub(crate) struct Read<'a> {
    /// The document as it stands.
    pub(crate) view: qymcad_doc::DocView<'a>,
    /// Where the kind stands.
    pub(crate) at: At,
    /// The part the node belongs to.
    pub(crate) part: Id<ComponentRec>,
    /// The evaluation of the document's values, when the revision read holds one ([`crate::CheckCtx::revision`]).
    pub(crate) evaluation: Option<&'a qymcad_doc::Evaluation>,
    numbers: BTreeMap<FeatureField, f64>,
    labels: BTreeMap<FeatureField, Key>,
}

impl<'a> Read<'a> {
    /// A read with no number yet, of a kind standing `at` in `part`.
    pub(crate) fn new(view: qymcad_doc::DocView<'a>, at: At, part: Id<ComponentRec>) -> Read<'a> {
        Read { view, at, part, evaluation: None, numbers: BTreeMap::new(), labels: BTreeMap::new() }
    }

    /// The same read with the numbers of the revision checked: a formula of a field that reads a name of the document
    /// reads it from there instead of evaluating the document again.
    #[must_use]
    pub(crate) fn of_revision(mut self, revision: Option<&'a qymcad_doc::DocState>) -> Read<'a> {
        self.evaluation = revision.map(|state| state.evaluation.as_ref());
        self
    }

    /// Records the number a field evaluated to.
    pub(crate) fn hold(&mut self, decl: &FieldDecl, number: f64) {
        self.numbers.insert(decl.field, number);
        self.labels.insert(decl.field, decl.label);
    }

    /// The number of a field, when the kind holds it.
    pub(crate) fn get(&self, field: FeatureField) -> Option<f64> {
        self.numbers.get(&field).copied()
    }

    /// A refusal of the kind's inputs about one field, put as `phrase`: placed at the field, or at the kind as a whole
    /// when the kind does not hold the field.
    pub(crate) fn refuse_at(&self, field: FeatureField, phrase: Phrase) -> Refusal {
        let at = self.labels.get(&field).map_or_else(|| whole(self.at), |label| place(self.at, field, *label));
        said(phrase, at)
    }

    /// A refusal of the kind as a whole, put as `phrase`.
    pub(crate) fn refuse(&self, phrase: Phrase) -> Refusal {
        said(phrase, whole(self.at))
    }
}

/// Where a refusal about `field` of a kind standing `at` is placed: the stored value of a node, or the field of the
/// tool by its caption for a node not made yet. Every caption is a catalogue key, kebab-case and of the code grammar,
/// so the kind as a whole answers for no caption written in this crate.
pub(crate) fn place(at: At, field: FeatureField, label: Key) -> RefusalPlace {
    match at {
        At::Node(node) => RefusalPlace::Value(ValueKey::Feature(FeatureValue { node, field })),
        At::New => input_place(label),
    }
}

/// The field of the tool a number of a record not made yet was typed in, named by its caption: what a refusal of that
/// number lands on, for a node and a datum alike.
pub(crate) fn input_place(label: Key) -> RefusalPlace {
    Code::fixed(label.as_str()).map_or(RefusalPlace::Whole, |code| RefusalPlace::Input(InputSlot { code }))
}

/// Where a refusal of a kind as a whole is placed.
pub(crate) fn whole(at: At) -> RefusalPlace {
    match at {
        At::Node(node) => RefusalPlace::Record(AnyId::Node(node)),
        At::New => RefusalPlace::Whole,
    }
}

/// A refusal of a number by its spec or its formula.
pub(crate) fn value_refused(cause: ValueRefusal, at: RefusalPlace) -> Refusal {
    cause.placed(at)
}
