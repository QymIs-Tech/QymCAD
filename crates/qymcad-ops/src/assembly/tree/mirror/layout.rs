//! THE PATTERNS OF COMPONENTS OF A SUB-ASSEMBLY LAID AGAIN OVER ITS IMAGE: the rows of a linear one and the axis of a
//! circular one reflected, the lines they read taken where they stand or laid again on the image. The one job owned
//! here: the layout of a pattern mirrored.

use super::{
    AnyId, AxisLine, AxisOnBody, BodyAxis, BodyRef, BodySlot, CompPatternAxis, CompPatternLayout, CompPatternRec,
    CompRow, DerivedFacts, Edit, Id, ImageRun, Mirrored, Phrase, Refusal, Value, at_record, datum_on_image, edge_run,
    image_of, key, negated,
};

/// A pattern of components of a sub-assembly laid again over the image: its layout, and what was made for it (a datum
/// axis on the image of a part).
pub(super) struct LaidAgain {
    pub(super) layout: CompPatternLayout,
    pub(super) made: Vec<AnyId>,
}

/// The axis of a circular pattern on the image, the angle it turns by there (`None` for an angle that could not be
/// turned by sign), and the datum axis made for it.
struct Turned {
    axis: CompPatternAxis,
    angle: Option<Value>,
    made: Vec<AnyId>,
}

/// The axis and the angle of a circular pattern of the source.
#[derive(Clone, Copy)]
struct Turn<'p> {
    axis: &'p CompPatternAxis,
    angle: &'p Value,
}

/// THE LAYOUT OF A PATTERN OF COMPONENTS IN THE IMAGE OF ITS SUB-ASSEMBLY: the rebuild reads the rows and a fixed line
/// of a pattern in the world, so the layout is the source's reflected through the mirror's world plane: a row's
/// direction reflected, a row along a line as [`row_on_image`] lays it, the axis of a circular one as [`turned_axis`]
/// lays it.
///
/// # Errors
///
/// The pattern refused at its record when its axis stands nowhere (a datum not placed, an axis through two vertices of
/// a body not mirrored), or its angle is a formula nested too deep to be turned by sign: no copy of it is dropped
/// without a word.
pub(super) fn reflected_layout(
    edit: &mut Edit<'_>,
    pattern: &CompPatternRec,
    mirrored: Mirrored<'_>,
) -> Result<LaidAgain, Refusal> {
    match &pattern.layout {
        CompPatternLayout::Linear(rows) => {
            let mut made = Vec::new();
            let mut row = |row: &CompRow| -> Result<CompRow, Refusal> {
                let Some(along) = &row.along else {
                    return Ok(CompRow { direction: mirrored.reflected(row.direction), ..row.clone() });
                };
                let laid = row_on_image(edit, mirrored, RowAlong { pattern: pattern.id, row, along })?;
                made.extend(laid.made);
                Ok(laid.row)
            };
            let layout = CompPatternLayout::Linear(Box::new(rows.try_map(&mut row)?));
            Ok(LaidAgain { layout, made })
        }
        CompPatternLayout::Circular { axis, angle, count } => {
            let turned = turned_axis(edit, mirrored, Turn { axis, angle })?;
            let not_laid = || at_record(Phrase::new(key!("mirror-pattern-not-laid")), AnyId::CompPattern(pattern.id));
            let angle = turned.angle.ok_or_else(not_laid)?;
            let layout = CompPatternLayout::Circular { axis: turned.axis, angle, count: count.clone() };
            Ok(LaidAgain { layout, made: turned.made })
        }
    }
}

/// A row of a linear pattern along a line, of the pattern `pattern`.
#[derive(Clone, Copy)]
struct RowAlong<'p> {
    pattern: Id<CompPatternRec>,
    row: &'p CompRow,
    along: &'p CompPatternAxis,
}

/// A row laid on the image, and what was made for it.
struct RowLaid {
    row: CompRow,
    made: Vec<AnyId>,
}

/// THE ROW OF A LINEAR PATTERN ALONG A LINE ON THE IMAGE: the line laid on the image as the axis of a circular pattern
/// is ([`turned_axis`]), its step turned by sign the other way an angle is - a turn about a line reflected changes its
/// sense, a step along it keeps its way, and the other way round for a line reflected and turned round.
///
/// # Errors
///
/// [`Refusal`] of [`turned_axis`]; `mirror-pattern-not-laid` at the pattern for a step nested too deep to be turned.
fn row_on_image(edit: &mut Edit<'_>, mirrored: Mirrored<'_>, asked: RowAlong<'_>) -> Result<RowLaid, Refusal> {
    let RowAlong { pattern, row, along } = asked;
    let turned = turned_axis(edit, mirrored, Turn { axis: along, angle: &row.step })?;
    let not_laid = || at_record(Phrase::new(key!("mirror-pattern-not-laid")), AnyId::CompPattern(pattern));
    let step = turned.angle.as_ref().and_then(negated).ok_or_else(not_laid)?;
    let row = CompRow {
        direction: mirrored.reflected(row.direction),
        step,
        count: row.count.clone(),
        along: Some(turned.axis),
    };
    Ok(RowLaid { row, made: turned.made })
}

/// THE AXIS OF A CIRCULAR PATTERN ON THE IMAGE: a fixed line reflected and turned round, its angle kept
/// ([`Mirrored::turned_line`]); a datum axis on a part mirrored laid again on the image ([`datum_on_image`]) and an
/// axis on a body of a part mirrored read on the image's body by the name it kept, each turned by the angle as the
/// image's axis runs ([`image_angle`]). A datum axis that cannot be laid on the image (on a part not mirrored, through
/// two datum points, given by hand along no axis of its part), or an axis on a body not mirrored, is the line where it
/// stands now, reflected: the copies stand where the mirror puts them, though they no longer follow that axis.
///
/// # Errors
///
/// [`Refusal`] of making the datum axis; `mirror-pattern-not-laid` at the axis for an axis that stands nowhere (a
/// datum not placed, an axis through two vertices of a body not mirrored, an element not found).
fn turned_axis(edit: &mut Edit<'_>, mirrored: Mirrored<'_>, turn: Turn<'_>) -> Result<Turned, Refusal> {
    let nowhere = |at: AnyId| at_record(Phrase::new(key!("mirror-pattern-not-laid")), at);
    let kept = |axis: CompPatternAxis| Turned { axis, angle: Some(turn.angle.clone()), made: Vec::new() };
    Ok(match turn.axis {
        CompPatternAxis::Fixed { origin, direction } => {
            kept(mirrored.turned_line(AxisLine { origin: *origin, direction: *direction }))
        }
        CompPatternAxis::Datum(datum) => {
            if let Some(copy) = datum_on_image(edit, mirrored, *datum)? {
                Turned {
                    axis: CompPatternAxis::Datum(copy.axis),
                    angle: image_angle(turn.angle, copy.run),
                    made: copy.made,
                }
            } else {
                kept(mirrored.turned_line(
                    crate::seen_pattern_line(edit.view().as_view(), mirrored.facts, turn.axis).map_err(nowhere)?,
                ))
            }
        }
        CompPatternAxis::Line(_) => {
            kept(mirrored.turned_line(
                crate::seen_pattern_line(edit.view().as_view(), mirrored.facts, turn.axis).map_err(nowhere)?,
            ))
        }
        CompPatternAxis::Body(on) => {
            let part = qymcad_doc::part_of_body(edit.view().as_view(), on.body);
            if let Some(image) = part.and_then(|part| image_of(mirrored.images, part)) {
                let body = BodyRef { node: image.node, slot: BodySlot::OWN };
                let axis = CompPatternAxis::Body(Box::new(AxisOnBody { body, axis: on.axis.clone() }));
                Turned { axis, angle: image_angle(turn.angle, axis_run(mirrored.facts, on)), made: Vec::new() }
            } else {
                kept(mirrored.turned_line(
                    crate::seen_pattern_line(edit.view().as_view(), mirrored.facts, turn.axis).map_err(nowhere)?,
                ))
            }
        }
    })
}

/// How the axis of a pattern on a body runs on the image ([`ImageRun`]).
fn axis_run(facts: &dyn DerivedFacts, on: &AxisOnBody) -> ImageRun {
    match &on.axis {
        BodyAxis::Edge(edge) => edge_run(facts, on.body, edge),
        BodyAxis::Face(_) | BodyAxis::Vertices(_) => ImageRun::Reflected,
    }
}

/// The angle a pattern turns by about the image of its axis: the source's by sign turned about an axis reflected (a
/// reflection turns the sense of a turn), the source's about one reflected and turned round. `None` for a formula
/// nested too deep to be turned.
fn image_angle(angle: &Value, run: ImageRun) -> Option<Value> {
    match run {
        ImageRun::Reflected => negated(angle),
        ImageRun::TurnedRound => Some(angle.clone()),
    }
}
