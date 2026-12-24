//! A transform of a sketch: its curves, its texts and its points standing alone moved, copied, turned or scaled.

use super::{
    Angle, AnyId, Applied, Carry, Copying, DimensionValue, Edit, ItemTransform, Map2, Refusal, Scaled, Scaling, Specs,
    StoreEdit, TransformItems, ValueInput, ValueKey, Vec2, Work, copy_through, leave_the_frame, leave_the_frame_scaled,
    lift, move_points, points, scale_circles, scaled_dimensions, set_value, take_tangents, ties_to_what_stays,
    turn_sides,
};

/// Moves, copies, turns or scales curves.
pub(in crate::sketch) fn transform(edit: &mut Edit<'_>, op: &TransformItems) -> Result<Applied, Refusal> {
    let mut applied = transform_curves(edit, op)?;
    if !op.texts.is_empty() {
        let texts = transform_texts(edit, op)?;
        applied.made.extend(texts.made);
    }
    if let ItemTransform::Copy { by } = op.how {
        let points = points::copy_points(edit, op, by)?;
        applied.made.extend(points.made);
    }
    Ok(applied)
}

/// MOVES, COPIES OR TURNS THE TEXTS of a transform with its curves: a text's place goes where the map takes it, its
/// turn grows by a rotation, a copy is the same text, height, turn and font at its new place. A scale leaves them.
/// Reported behaviour: the Rotate tool did not take a text, and a text stood level always.
fn transform_texts(edit: &mut Edit<'_>, op: &TransformItems) -> Result<Applied, Refusal> {
    let map = match &op.how {
        ItemTransform::Move { by } | ItemTransform::Copy { by } => Map2::shift(*by),
        ItemTransform::Rotate { about, by } => {
            let degrees = super::super::check::number(super::super::work::numbers(edit).as_ref(), by)
                .ok_or_else(super::super::refusals::no_size)?;
            Map2::turn(*about, Angle::degrees(degrees))
        }
        ItemTransform::Scale { .. } => return Ok(Applied::in_place()),
    };
    let turned = map.vector(Vec2 { x: 1.0, y: 0.0 });
    let by = turned.heading();
    let mut work = Work::open(edit, op.sketch)?;
    for id in &op.texts {
        let Some(mut text) = work.sketch.texts.get(*id).cloned() else { continue };
        text.at = map.point(text.at);
        text.turn = Angle::radians(text.turn.to_radians() + by.to_radians());
        if let ItemTransform::Copy { .. } = op.how {
            text.id = work.edit.new_id();
            let made = text.id;
            StoreEdit::over(&mut work.sketch.texts).insert(text)?;
            work.made(AnyId::Text(made));
        } else if let Some(slot) = StoreEdit::over(&mut work.sketch.texts).get_mut(*id) {
            *slot = text;
        }
    }
    work.close()
}

/// Moves, copies, turns or scales the curves of a transform.
fn transform_curves(edit: &mut Edit<'_>, op: &TransformItems) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    match op.how.clone() {
        ItemTransform::Copy { by } => {
            copy_through(&mut work, &op.entities, Copying { map: Map2::shift(by), carry: Carry::Internal })?;
            work.close()
        }
        ItemTransform::Move { by } => {
            leave_the_frame(&mut work, &op.entities, Map2::shift(by))?;
            let going = points::moving(&work.sketch, op);
            let lifted = ties_to_what_stays(&work.sketch, &going);
            move_points(&mut work, &going, Map2::shift(by));
            let applied = work.close()?;
            lift(edit, applied, &lifted)
        }
        ItemTransform::Rotate { about, by: turn } => {
            let degrees = super::super::check::number(super::super::work::numbers(work.edit).as_ref(), &turn)
                .ok_or_else(super::super::refusals::no_size)?;
            let by = Angle::degrees(degrees);
            leave_the_frame(&mut work, &op.entities, Map2::turn(about, by))?;
            // one set of points goes round, the curves' and the lone ones': its ties to what stays let go of, the
            // dimensions of its whole sides read before it turns and laid along after, its sides turned
            let going = points::moving(&work.sketch, op);
            let lifted = ties_to_what_stays(&work.sketch, &going);
            let along = super::super::rect::axis_dims_of_whole_sides(&work.sketch, &going);
            let map = Map2::turn(about, by);
            move_points(&mut work, &going, map);
            take_tangents(&mut work, &going, &|v| map.vector(v));
            turn_sides(&mut work, &going, by);
            super::super::rect::lay_along(&mut work.sketch, &along, by);
            let applied = work.close()?;
            lift(edit, applied, &lifted)
        }
        ItemTransform::Scale { about, factor } => {
            leave_the_frame_scaled(&mut work, &op.entities, Scaling { about, factor })?;
            let moved = points::moving(&work.sketch, op);
            for point in &moved {
                if let Some(at) = work.at(*point) {
                    work.move_point(*point, about + (at - about) * factor);
                }
            }
            take_tangents(&mut work, &moved, &|v| v * factor);
            scale_circles(&mut work, &op.entities, factor);
            let sketch = work.sketch.id;
            let lengths = scaled_dimensions(&work, &moved);
            let applied = work.close()?;
            for Scaled { constraint, number } in lengths {
                let key = ValueKey::Dimension(DimensionValue { sketch, constraint });
                let specs = Specs;
                set_value(edit, key, &ValueInput::Literal(number * factor), &specs)?;
            }
            Ok(applied)
        }
    }
}
