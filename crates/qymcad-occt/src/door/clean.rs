//! THE CLEANING AND THE CHECK of a result before it lands or answers a trial: pinched faces resolved, cracks taken
//! out, an empty result refused as empty, a broken one repaired or refused, a solid of no volume refused. The result
//! of every operation passes here; a stop asked on the way breaks it off between its steps (measured: on a body of
//! 144 381 faces each step took seconds to minutes, and Cancel waited for all of them).

use qymcad_kernel_port::{Diagnostic, OpKind, RefusalReason, Validity};
use qymcad_math::Length;

use super::{Run, heard};
use crate::bridge::{self, BodyKindOf, Precision, Refused, Shape};

/// The rough volume a solid must exceed to be a body, mm^3: pushing an inner wall gave a formally sound result of zero
/// volume, the part disappeared and the timeline said nothing; a negative volume is a shell turned inside out.
const EMPTY_VOLUME: f64 = 1e-9;

/// `shape`, the result of `op`, cleaned and checked; what the cleaning changed is noted in the sink.
///
/// Emptiness is asked first: an empty shape fails the validity check, and a broken body was reported where the
/// operation produced nothing at all - different faults calling for different actions. A broken shape is repaired
/// before it is refused: the kernel sometimes returns a body with a minor flaw a standard repair mends. A sheet has no
/// volume by nature and is judged by whether it exists at all.
pub(super) fn clean(run: Run<'_>, op: OpKind, shape: Shape, sliver: Length) -> Result<Shape, Refused> {
    let mut shape = shape;
    flaws_taken_out(run, Flawed { op, sliver }, &mut shape)?;
    let made = bridge::kind(run.cx, &shape)?.body;
    if made == BodyKindOf::Empty {
        return Err(empty());
    }
    let shape = repaired(run, shape)?;
    judged(run, made, &shape)?;
    heard(run.stop)?;
    Ok(shape)
}

/// The refusal of a result that is empty.
fn empty() -> Refused {
    Refused::of(RefusalReason::EmptyResult, "clean/empty")
}

/// The operation a result came of, and the width of the cracks taken out of it.
#[derive(Clone, Copy)]
struct Flawed {
    op: OpKind,
    sliver: Length,
}

/// The flaws taken out of a result: a face lying in two places under one label (a blend eating a face down to zero
/// width) is not a face; a crack narrower than the sliver width left standing breaks the next blend beside it.
fn flaws_taken_out(run: Run<'_>, flawed: Flawed, shape: &mut Shape) -> Result<(), Refused> {
    let Flawed { op, sliver } = flawed;
    let taken_apart = bridge::pinched(run.cx, shape)?;
    noted(run, Change { op, step: "clean/pinched", count: taken_apart, what: "faces lying in two places taken apart" });
    heard(run.stop)?;
    let taken_out = bridge::drop_slivers(run.cx, shape, sliver)?;
    noted(run, Change { op, step: "clean/slivers", count: taken_out, what: "cracks taken out" });
    heard(run.stop)
}

/// A broken result repaired; a sound one as it is.
fn repaired(run: Run<'_>, shape: Shape) -> Result<Shape, Refused> {
    if bridge::validity(run.cx, &shape)? == Validity::Broken {
        heard(run.stop)?;
        return bridge::fix(run.cx, &shape);
    }
    Ok(shape)
}

/// The result judged by what it is after the repair: a solid the repair turned into a sheet refused, an empty one
/// refused, a solid of no volume refused; a sheet stands.
fn judged(run: Run<'_>, made: BodyKindOf, shape: &Shape) -> Result<(), Refused> {
    let kind = bridge::kind(run.cx, shape)?;
    // A REPAIR DOES NOT TURN A SOLID INTO A SHEET: a broken shell of a block read from a file came out of the repair as
    // faces with no inside, and a part made solid by every node before landed as a surface
    if made == BodyKindOf::Solid && kind.body != BodyKindOf::Solid {
        return Err(Refused::of(RefusalReason::BrokenSolid, "clean/fix"));
    }
    match kind.body {
        BodyKindOf::Empty => Err(empty()),
        BodyKindOf::Solid if empty_solid(run, shape)? => Err(empty()),
        BodyKindOf::Solid | BodyKindOf::Sheet => Ok(()),
    }
}

/// Whether a solid holds no volume. THE ROUGH VOLUME IS NOT TRUSTED TO SAY EMPTY: on helical faces OCCT's rough
/// integrator is off by more than the body - a shaft of M12 x 1.75 with a fit of 0.15, 20 of thread on 30, read -192 to
/// -661 mm^3 for every standard against an exact 2842 to 2945, and the shafts of M30 read 13 833 to 16 650 against
/// 17 976 to 19 646. A body the rough measure calls empty is measured exactly before it is refused; the exact measure
/// is asked of those alone, every other body passes on the rough one.
fn empty_solid(run: Run<'_>, shape: &Shape) -> Result<bool, Refused> {
    Ok(bridge::volume(run.cx, shape, Precision::Rough)?.mm3 <= EMPTY_VOLUME
        && bridge::volume(run.cx, shape, Precision::Exact)?.mm3 <= EMPTY_VOLUME)
}

/// What a step of the cleaning changed.
#[derive(Clone, Copy)]
struct Change {
    /// The operation whose result was cleaned.
    op: OpKind,
    /// The step.
    step: &'static str,
    /// How many it changed.
    count: u32,
    /// What it changed, in words after the count.
    what: &'static str,
}

/// `change` noted in the sink; a step that changed nothing is not noted.
fn noted(run: Run<'_>, change: Change) {
    if change.count > 0 {
        let Change { op, step, count, what } = change;
        run.sink.note(Diagnostic { op, step, detail: format!("{count} {what}") });
    }
}
