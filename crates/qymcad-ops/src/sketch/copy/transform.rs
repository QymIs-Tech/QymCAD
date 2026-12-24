//! A transform of a sketch: its curves, its texts and its points standing alone moved, copied, turned or scaled.

use super::{
    Angle, AnyId, Applied, Carry, Copying, Edit, ItemTransform, Map2, Point2, Refusal, Scaled, Scaling, SketchItem,
    SketchItemValue, StoreEdit, TransformItems, TypedLength, ValueInput, ValueKey, Vec2, Work, copy_through,
    leave_the_frame, lift, move_points, points, take_tangents, ties_to_what_stays, turn_sides, write_lengths,
};

/// A transform with its number worked out: once, before anything is written, so a formula that reads a size the
/// transform changes gives the curves and the texts one number.
#[derive(Clone, Copy)]
enum Worked {
    /// Moved by this much.
    Move(Vec2),
    /// Copied this far.
    Copy(Vec2),
    /// Turned.
    Turn(Turn),
    /// Scaled.
    Scale(Scaling),
}

/// A turn about a point.
#[derive(Clone, Copy)]
struct Turn {
    /// The point that stays.
    about: Point2,
    /// How far.
    by: Angle,
}

impl Worked {
    /// The transform `how` against the values of the document as `edit` holds it.
    fn of(edit: &Edit<'_>, how: &ItemTransform) -> Result<Worked, Refusal> {
        let typed = |input: &ValueInput| {
            super::super::check::number(super::super::work::numbers(edit).as_ref(), input)
                .ok_or_else(super::super::refusals::no_size)
        };
        Ok(match how {
            ItemTransform::Move { by } => Worked::Move(*by),
            ItemTransform::Copy { by } => Worked::Copy(*by),
            ItemTransform::Rotate { about, by } => Worked::Turn(Turn { about: *about, by: Angle::degrees(typed(by)?) }),
            ItemTransform::Scale { about, factor } => Worked::Scale(Scaling { about: *about, factor: typed(factor)? }),
        })
    }
}

/// Moves, copies, turns or scales curves.
pub(in crate::sketch) fn transform(edit: &mut Edit<'_>, op: &TransformItems) -> Result<Applied, Refusal> {
    let how = Worked::of(edit, &op.how)?;
    let mut applied = transform_curves(edit, op, how)?;
    if !op.texts.is_empty() {
        let texts = transform_texts(edit, op, how)?;
        applied.made.extend(texts.made);
    }
    if let Worked::Copy(by) = how {
        let points = points::copy_points(edit, op, by)?;
        applied.made.extend(points.made);
    }
    Ok(applied)
}

/// MOVES, COPIES OR TURNS THE TEXTS of a transform with its curves: a text's place goes where the map takes it, its
/// turn grows by a rotation, a copy is the same text, height, turn and font at its new place; a scale is
/// [`scale_texts`].
/// Reported behaviour: the Rotate tool did not take a text, and a text stood level always.
fn transform_texts(edit: &mut Edit<'_>, op: &TransformItems, how: Worked) -> Result<Applied, Refusal> {
    let map = match how {
        Worked::Move(by) | Worked::Copy(by) => Map2::shift(by),
        Worked::Turn(Turn { about, by }) => Map2::turn(about, by),
        Worked::Scale(scaling) => return scale_texts(edit, op, scaling),
    };
    let turned = map.vector(Vec2 { x: 1.0, y: 0.0 });
    let by = turned.heading();
    let mut work = Work::open(edit, op.sketch)?;
    for id in &op.texts {
        let Some(mut text) = work.sketch.texts.get(*id).cloned() else { continue };
        text.at = map.point(text.at);
        text.turn = Angle::radians(text.turn.to_radians() + by.to_radians());
        if let Worked::Copy(_) = how {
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

/// SCALES THE TEXTS of a transform with its curves: the place of each goes where the scale takes it and a height typed
/// as a number is scaled; a height a formula holds is the formula's.
fn scale_texts(edit: &mut Edit<'_>, op: &TransformItems, scaling: Scaling) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let sketch = op.sketch;
    let mut heights = Vec::new();
    let mut texts = StoreEdit::over(&mut work.sketch.texts);
    for id in &op.texts {
        let Some(text) = texts.get_mut(*id) else { continue };
        text.at = scaling.point(text.at);
        let key = ValueKey::SketchItem(SketchItemValue { sketch, item: SketchItem::TextHeight(*id) });
        heights.extend(TypedLength::of(key, &text.height));
    }
    let applied = work.close()?;
    write_lengths(edit, heights, scaling.factor)?;
    Ok(applied)
}

/// Moves, copies, turns or scales the curves of a transform.
fn transform_curves(edit: &mut Edit<'_>, op: &TransformItems, how: Worked) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    match how {
        Worked::Copy(by) => {
            copy_through(&mut work, &op.entities, Copying { map: Map2::shift(by), carry: Carry::Internal })?;
            work.close()
        }
        Worked::Move(by) => {
            leave_the_frame(&mut work, &op.entities, &|at| at + by)?;
            let going = points::moving(&work.sketch, op);
            let lifted = ties_to_what_stays(&work.sketch, &going);
            move_points(&mut work, &going, Map2::shift(by));
            let applied = work.close()?;
            lift(edit, applied, &lifted)
        }
        Worked::Turn(Turn { about, by }) => {
            let map = Map2::turn(about, by);
            leave_the_frame(&mut work, &op.entities, &|at| map.point(at))?;
            // one set of points goes round, the curves' and the lone ones': its ties to what stays let go of, the
            // dimensions of its whole sides read before it turns and laid along after, its sides turned
            let going = points::moving(&work.sketch, op);
            let lifted = ties_to_what_stays(&work.sketch, &going);
            let along = super::super::rect::axis_dims_of_whole_sides(&work.sketch, &going);
            move_points(&mut work, &going, map);
            take_tangents(&mut work, &going, &|v| map.vector(v));
            turn_sides(&mut work, &going, by);
            super::super::rect::lay_along(&mut work.sketch, &along, by);
            let applied = work.close()?;
            lift(edit, applied, &lifted)
        }
        Worked::Scale(scaling) => {
            leave_the_frame(&mut work, &op.entities, &|at| scaling.point(at))?;
            // its ties to what stays are let go of, as those of a move and of a turn are, but the ones that hold after
            // the scale as before it: to the point it is about, to an axis through that point
            let taken = points::moving(&work.sketch, op);
            let lifted = ties_to_what_stays(&work.sketch, &taken);
            let going = Scaled::of(&work.sketch, &op.entities, taken, scaling);
            let lifted = going.broken(&work.sketch, lifted);
            let lengths = going.lengths(&work.sketch);
            going.write(&mut work);
            let applied = work.close()?;
            write_lengths(edit, lengths, scaling.factor)?;
            lift(edit, applied, &lifted)
        }
    }
}
