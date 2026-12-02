//! The patterns of a body. The linear one (`linear`): copies along up to three directions, each along an axis of the
//! part or along an edge of the body, with its count and its pitch at the geometry, the second direction switched on
//! in the bar and the third once the second is on. The circular one (`circular`): copies about the part's Z axis, a
//! datum axis, or an axis taken off the body (an edge, a round face, two vertices), a count and the angle they fill.
//! Both unite the copies with the body - or, with features picked as rows of the tree (a hole, a cut, a boss), repeat
//! what those features did to the body in place of the whole body ([`super::copied`]). The one job owned here: what the
//! two pattern tools share - a field of a pattern's node and the outcomes of their contracts.

mod circular;
mod linear;

use qymcad_doc::{FeatureCode, FeatureField, Value, ValueInput};
use qymcad_math::{Point3, tol};
use qymcad_phrase::Key;
use qymcad_tool::{
    Condition, FieldAnchor, FieldDefault, FieldKey, FieldSpec, FieldValue, NameReach, Naming, OpField, Outcome,
    PiecesOutcome, Shown,
};

pub(super) use circular::circular;
pub(super) use linear::linear;

use super::{block, from_origin};
use crate::common::builtin;

/// `shown` and `more` together.
fn and(shown: &Shown, more: Condition) -> Shown {
    match shown {
        Shown::Always => Shown::When(more),
        Shown::When(condition) => Shown::When(Condition::All(vec![condition.clone(), more])),
    }
}

/// A field of a pattern, a number of its node.
fn pattern_field(key: FieldKey, caption: Key, number: OpNumber) -> FieldSpec {
    FieldSpec {
        key,
        caption: builtin(caption),
        value: FieldValue::Op(OpField::Feature { kind: number.kind, field: number.field }),
        default: FieldDefault::Number(number.default),
        anchor: FieldAnchor::InBox,
        naming: Naming::Nameable(NameReach::Number),
        shown: number.shown,
    }
}

/// A number of a pattern's node, as its field declares it.
struct OpNumber {
    kind: FeatureCode,
    field: FeatureField,
    default: f64,
    shown: Shown,
}

/// Whether a value is a plain zero: a formula is a step someone wrote.
fn is_zero(value: &Value) -> bool {
    matches!(value.input(), ValueInput::Literal(number) if number.abs() <= tol::VALUE)
}

/// Whether a count is a plain one: a direction left unused.
fn is_one(value: &Value) -> bool {
    matches!(value.input(), ValueInput::Literal(number) if (number - 1.0).abs() <= tol::VALUE)
}

/// One body of the contracts, by its volume and its far corner from the origin.
fn row_body(volume: f64, far: Point3) -> Outcome {
    block(volume, from_origin(far))
}

/// Separate pieces of the contracts.
fn pieces(count: u32, volume: f64) -> Outcome {
    Outcome::Pieces(PiecesOutcome { pieces: count, volume })
}
