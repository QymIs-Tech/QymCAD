//! The check of a constraint or a dimension added ([`crate::SketchOp::Constrain`], [`crate::SketchOp::Dimension`]): its
//! points are there, a dimension's value is in its range and its name free, and what it holds against the sketch as it
//! stands - something of its own, nothing new, or an argument with the others.

use qymcad_doc::{
    AnyId, ConstraintKind, DimMode, Id, Refusal, RefusalCode, SketchPointRec, SketchRec, check_free_name,
};

use super::super::refusals::{self as r, input};
use super::super::solve::{Independence, Pin, candidate_holds, pin_holding};
use super::super::translate::solver_row;
use super::{Checked, held_alone, judged, sketch};
use crate::{AddConstraint, AddDimension, DIMENSION_CODE, DimStanding, HeldSize, HeldTie, TrialProbe, dimension_spec};

/// The points a constraint names are in the sketch, and it does not tie a point to itself.
pub(super) fn points_there(s: &SketchRec, kind: &ConstraintKind) -> Result<(), Refusal> {
    let mut missing = None;
    let mut seen: Vec<Id<SketchPointRec>> = Vec::new();
    kind.each_point(&mut |p| {
        if !s.points.contains(p) && missing.is_none() {
            missing = Some(p);
        }
        seen.push(p);
    });
    if let Some(p) = missing {
        return Err(Refusal::gone(AnyId::SketchPoint(p)));
    }
    let pair = matches!(
        kind,
        ConstraintKind::Coincident { .. }
            | ConstraintKind::Horizontal { .. }
            | ConstraintKind::Vertical { .. }
            | ConstraintKind::Distance { .. }
            | ConstraintKind::Concentric { .. }
            | ConstraintKind::EqualRadius { .. }
    );
    if pair && seen.first() == seen.get(1) {
        return Err(r::same_point());
    }
    Ok(())
}

/// The check of a new constraint: it measures nothing, its points are there, it holds something of its own, or one
/// the others hold already is asked to be left out then.
pub(super) fn constraint(view: Checked<'_>, add: &AddConstraint, probe: &dyn TrialProbe) -> Result<(), Refusal> {
    match (tie_holding(view, add, probe)?, add.if_held) {
        (Independence::Redundant, HeldTie::LeftOut) => Ok(()),
        (found, HeldTie::Refused | HeldTie::LeftOut) => held_alone(found),
    }
}

/// What a new constraint holds against the sketch as it stands (a point pinned already, or the frame's own, holds
/// nothing new pinned again), its records judged first.
///
/// # Errors
///
/// The sketch or a point is gone, the constraint measures (a dimension is a request of its own), or it has no row.
pub(in crate::sketch) fn tie_holding(
    view: Checked<'_>,
    add: &AddConstraint,
    probe: &dyn TrialProbe,
) -> Result<Independence, Refusal> {
    let s = sketch(view, add.sketch)?;
    if add.kind.dimension_kind().is_some() {
        return Err(r::measures());
    }
    points_there(s, &add.kind)?;
    if let ConstraintKind::Fixed { point } = add.kind {
        return Ok(pin_holding(s, point, Pin::Asked));
    }
    let mut prepared = s.clone();
    super::super::prep::prepare(&mut prepared, &add.kind);
    let row = solver_row(&prepared, &add.kind, None).ok_or_else(r::conflicts)?;
    let values = view.values;
    let found = candidate_holds(&prepared, values, row, super::super::solve::Solver::Probe(probe));
    if found == Independence::Holds && super::super::prep::shrinks(&prepared, values, &add.kind, probe) {
        return Err(r::shrinks());
    }
    Ok(found)
}

/// The mode a new dimension is laid in: as asked, or a reference where a driving one the others hold already is asked
/// to be laid as one ([`HeldSize::Reference`]). What the write of a dimension lays it by, after its check.
///
/// # Errors
///
/// The refusal of the check of the dimension ([`dimension`]).
pub(in crate::sketch) fn laid_mode(
    view: Checked<'_>,
    add: &AddDimension,
    probe: &dyn TrialProbe,
) -> Result<DimMode, Refusal> {
    match (add.mode, add.if_held) {
        (DimMode::Driving, HeldSize::Reference) => dimension(view, add, probe),
        (DimMode::Driving, HeldSize::Refused) | (DimMode::Driven, HeldSize::Refused | HeldSize::Reference) => {
            Ok(add.mode)
        }
    }
}

/// The check of a new dimension: it measures, its points are there, its value is in its range, a driving one holds
/// something of its own or is laid as a reference where asked, its name is free. Answers the mode it is laid in.
pub(in crate::sketch) fn dimension(
    view: Checked<'_>,
    add: &AddDimension,
    probe: &dyn TrialProbe,
) -> Result<DimMode, Refusal> {
    dimension_found(view, add, probe).map(|found| found.mode)
}

/// What the check of a new dimension found: the mode it is laid in and what it stands as.
struct DimFound {
    /// The mode it is laid in.
    mode: DimMode,
    /// What it stands as against the others.
    standing: DimStanding,
}

/// The check of a new dimension ([`dimension`]) with what it stands as.
fn dimension_found(view: Checked<'_>, add: &AddDimension, probe: &dyn TrialProbe) -> Result<DimFound, Refusal> {
    let s = sketch(view, add.sketch)?;
    let Some(measured) = add.kind.dimension_kind() else {
        return Err(r::measures_nothing());
    };
    points_there(s, &add.kind)?;
    // a number outside its limits is said in the words of the dimension's kind
    let value = judged(view.values, &add.value, dimension_spec(measured), DIMENSION_CODE).map_err(|refusal| {
        match refusal.cause {
            RefusalCode::Value(why) => (why.of_dimension(measured)).placed(refusal.at),
            cause @ (RefusalCode::Structure(_)
            | RefusalCode::Kernel(_)
            | RefusalCode::Broken { .. }
            | RefusalCode::Said(_)) => Refusal { cause, at: refusal.at },
        }
    })?;
    if let Some(name) = &add.name {
        check_free_name(&view.view, name).map_err(|refusal| Refusal { cause: refusal.cause, at: input("name") })?;
    }
    let reference = DimFound { mode: DimMode::Driven, standing: DimStanding::Reference };
    if add.mode == DimMode::Driven {
        return Ok(reference);
    }
    // an angle dimension on a side of a rectangle is judged against the rectangle that gave it its turn
    let mut given = s.clone();
    let _taken = super::super::rect::give_turn(&mut given, &add.kind);
    let s = &given;
    let row = solver_row(s, &add.kind, Some(value)).ok_or_else(r::conflicts)?;
    let driving = |standing| DimFound { mode: DimMode::Driving, standing };
    match (candidate_holds(s, view.values, row, super::super::solve::Solver::Probe(probe)), add.if_held) {
        (Independence::Redundant, HeldSize::Reference) => Ok(reference),
        // A DIMENSION THAT ARGUES WITH THE OTHERS IS LAID DRIVING, and the sketch shows the conflict: the released
        // dimension tool laid it, said the conflict (`finish_dim`, `sk-dim-conflict`) and left the ruler of its row
        // to make it a reference by hand; laid as a reference here it would measure geometry averaged between them
        // and hide the conflict
        (Independence::Conflicts, HeldSize::Refused | HeldSize::Reference) => Ok(driving(DimStanding::Argues)),
        (found, HeldSize::Refused | HeldSize::Reference) => held_alone(found).map(|()| driving(DimStanding::Driving)),
    }
}

/// What a new dimension stands as against the sketch: a reference, driving, or driving and arguing with the others
/// there - the one judgement the check lays it by ([`laid_mode`]).
///
/// # Errors
///
/// The refusal of the check of the dimension ([`dimension`]).
pub(in crate::sketch) fn standing(
    view: Checked<'_>,
    add: &AddDimension,
    probe: &dyn TrialProbe,
) -> Result<DimStanding, Refusal> {
    match add.mode {
        DimMode::Driving => dimension_found(view, add, probe).map(|found| found.standing),
        DimMode::Driven => Ok(DimStanding::Reference),
    }
}

/// The misfit a new driving dimension leaves in its sketch at its value ([`super::super::solve::candidate_misfit`]); `None`
/// where it measures nothing, its value or points do not stand, or no solve answered.
pub(in crate::sketch) fn misfit(view: Checked<'_>, add: &AddDimension, probe: &dyn TrialProbe) -> Option<f64> {
    let s = sketch(view, add.sketch).ok()?;
    let measured = add.kind.dimension_kind()?;
    points_there(s, &add.kind).ok()?;
    let value = judged(view.values, &add.value, dimension_spec(measured), DIMENSION_CODE).ok()?;
    let mut given = s.clone();
    let _taken = super::super::rect::give_turn(&mut given, &add.kind);
    let row = solver_row(&given, &add.kind, Some(value))?;
    super::super::solve::candidate_misfit(&given, view.values, row, probe)
}
