//! A row of a linear pattern of schema 2 as schema 3 holds it. Schema 2 kept a step per axis of the sketch; schema 3
//! keeps a spacing, an angle from an axis and a way along it. A row along one axis keeps its number, and its formula,
//! as the spacing, measured from that axis, the sign of the step becoming the way; a slanted row takes its spacing and
//! its angle from both numbers, a formula on either left out.

use qymcad_doc::{PatternField, PatternRow, RowDirection, RowFrom, RowWay, Value};
use qymcad_math::{Vec2, tol};

use super::Ctx;

/// The keys of the numbers of a row of schema 2.
#[derive(Clone, Copy)]
pub(crate) struct RowKeys {
    /// The step along the sketch's X axis.
    pub(crate) x: &'static str,
    /// The step along the sketch's Y axis.
    pub(crate) y: &'static str,
    /// The field of schema 3 the spacing of the row is.
    pub(crate) spacing: PatternField,
}

/// The keys of the first row.
pub(crate) const FIRST_KEYS: RowKeys = RowKeys { x: "dx", y: "dy", spacing: PatternField::Spacing };

/// The keys of the second row.
pub(crate) const SECOND_KEYS: RowKeys = RowKeys { x: "dx2", y: "dy2", spacing: PatternField::SecondSpacing };

/// A row of schema 2.
#[derive(Clone, Copy)]
pub(crate) struct OldRow {
    /// The id of its pattern.
    pub(crate) pattern: u64,
    /// The step it stored, per axis.
    pub(crate) step: Vec2,
    /// The keys of its numbers.
    pub(crate) keys: RowKeys,
}

/// Which way a row of schema 2 runs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OldRun {
    /// Along the X axis only.
    AlongX,
    /// Along the Y axis only.
    AlongY,
    /// Along both.
    Slanted,
}

/// Which way a step runs: along one axis when the other number is no length.
fn run_of(step: Vec2) -> OldRun {
    let none = |n: f64| n.abs() <= tol::SAME_POINT.mm;
    if none(step.y) {
        OldRun::AlongX
    } else if none(step.x) {
        OldRun::AlongY
    } else {
        OldRun::Slanted
    }
}

/// The row of schema 3 an old row is, with `count` copies.
pub(crate) fn row_of(cx: &mut Ctx<'_>, count: Value, old: OldRow) -> PatternRow {
    let OldRow { pattern, step, keys } = old;
    let along = |cx: &mut Ctx<'_>, key: &str, number: f64, from: RowFrom| {
        // a step against the axis is a spacing the other way: its number, and its formula, turned to stay a length
        let way = if number < 0.0 { RowWay::Against } else { RowWay::Along };
        let spacing = match way {
            RowWay::Along => cx.value(pattern, key, number),
            RowWay::Against => cx.negated(pattern, key, number),
        };
        PatternRow { count: count.clone(), spacing, direction: RowDirection { from, angle: Value::literal(0.0), way } }
    };
    match run_of(step) {
        OldRun::AlongX => along(cx, keys.x, step.x, RowFrom::AxisX),
        OldRun::AlongY => along(cx, keys.y, step.y, RowFrom::AxisY),
        OldRun::Slanted => PatternRow {
            count,
            spacing: Value::literal(step.length()),
            direction: RowDirection {
                from: RowFrom::AxisX,
                angle: Value::literal(step.heading().to_degrees()),
                way: RowWay::Along,
            },
        },
    }
}

/// The field of schema 3 a number `key` of an old row is: the step along the one axis the row runs along is its
/// spacing; a step across it, and either step of a slanted row, is no field of schema 3.
pub(crate) fn field_of(step: Vec2, keys: RowKeys, key: &str) -> Option<PatternField> {
    let kept = match run_of(step) {
        OldRun::AlongX => keys.x,
        OldRun::AlongY => keys.y,
        OldRun::Slanted => return None,
    };
    (key == kept).then_some(keys.spacing)
}
