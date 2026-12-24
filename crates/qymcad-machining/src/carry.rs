//! THE OPERATIONS OF A PART CARRIED ONTO ITS NEXT COPY: what an operation was picked on of an earlier copy - a flat
//! face, edges, the walls of holes - looked for on the copy the part holds now by the resolver of the CAD
//! ([`qymcad_rebuild::name_on`]), each pick seen where the record of the operation says it stood; what is found is
//! picked again and the operation taken again from it ([`crate::taken::taken_again`]), what is not stays on the old
//! copy and its row says what is gone. The one job owned here: the picks of a record carried by name and by place, and
//! the step that brings a part in again carrying every operation it can.

use qymcad_cam::{
    Applied, CamOp, CamRefusal, CopyPick, CurvesFrom, CurvesTaken, HolesFrom, HolesTaken, Lay, LayAsk, OperationEntry,
    OperationId, PartCopyId, PartEntry, RecordOp, ShapeSource, TouchFace,
};
use qymcad_curve2::Curve;
use qymcad_doc::{NameId, Picked, PlaceHint, Refusal};
use qymcad_kernel_port::Drawn;
use qymcad_math::{Angle, Frame3, Rotation3, Vec3};
use qymcad_ops::{DerivedFacts, ShapeDrawn};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_rebuild::{ShapeNames, name_on};
use qymcad_tool::SectionCtx;

use crate::chain::{ChainRead, FreshCopy, SectionHeld, copy_drawn};
use crate::kept::OwnSection;
use crate::section::told;

/// WHAT OF A RECORD IS GONE from the copy its part holds now: how many of the things it was picked on are found
/// nowhere, of how many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CarryLost {
    /// The things found nowhere.
    pub(crate) lost: u32,
    /// The things it was picked on.
    pub(crate) all: u32,
}

impl CarryLost {
    /// What is gone of both.
    pub(crate) fn and(self, other: CarryLost) -> CarryLost {
        CarryLost { lost: self.lost.saturating_add(other.lost), all: self.all.saturating_add(other.all) }
    }
}

impl Said for CarryLost {
    fn phrase(&self) -> Phrase {
        Phrase::new(key!("cam-carry-lost")).with("lost", Arg::count(self.lost)).with("all", Arg::count(self.all))
    }

    fn tone(&self) -> Tone {
        Tone::Warning
    }
}

/// The names of the copy `drawn`, read in the table of names of the document.
pub(crate) fn names_of<'a>(drawn: &'a Drawn, facts: &'a dyn DerivedFacts) -> ShapeNames<'a> {
    ShapeNames { built: &drawn.built, lines: &drawn.lines, kinds: &drawn.faces, names: facts.names() }
}

/// The names a record was picked on, carried onto a copy: every one found, or what is gone.
fn carried(picks: &[Picked], shape: ShapeNames<'_>) -> Result<Vec<NameId>, CarryLost> {
    let mut now = Vec::with_capacity(picks.len());
    let mut lost = 0_u32;
    for pick in picks {
        match name_on(*pick, shape).now(pick.name) {
            // two picks carried onto one name are one pick: an edge split back into one is picked once
            Some(name) if !now.contains(&name) => now.push(name),
            Some(_) => {}
            None => lost = lost.saturating_add(1),
        }
    }
    if lost == 0 { Ok(now) } else { Err(CarryLost { lost, all: qymcad_value::count32(picks.len()) }) }
}

/// THE PICK OF A COPY `curves` WERE TAKEN BY, carried onto `shape`: a face by its name and where it lay, edges each by
/// its name and the middle of the curve it is in the record, the wall the outline of the part was asked by by its name
/// alone - the outline stands nowhere on it; `None` for curves of a sketch, which lie on no copy.
/// Within it, [`CarryLost`] when one of them is found nowhere.
pub(crate) fn copy_pick_carried(curves: &CurvesTaken, shape: ShapeNames<'_>) -> Option<Result<CopyPick, CarryLost>> {
    let CurvesFrom::Copy(copy) = &curves.from else { return None };
    let one = |pick: Picked| {
        carried(&[pick], shape).and_then(|now| now.first().copied().ok_or(CarryLost { lost: 1, all: 1 }))
    };
    Some(match &copy.picked {
        CopyPick::Face(face) => one(Picked { name: *face, seen: face_seen(curves) }).map(CopyPick::Face),
        CopyPick::Outline(wall) => one(Picked { name: *wall, seen: None }).map(CopyPick::Outline),
        CopyPick::Edges(edges) => carried(&edges_seen(edges, curves), shape).map(CopyPick::Edges),
    })
}

/// THE FACE `touched` A TOOL IS TOUCHED OFF ON, carried onto `shape`: by its name and where it stood.
///
/// # Errors
///
/// [`CarryLost`] when it is found nowhere.
fn touch_carried(touched: TouchFace, shape: ShapeNames<'_>) -> Result<NameId, CarryLost> {
    let seen = PlaceHint { at: touched.plane.origin, way: Some(touched.plane.normal) };
    let now = carried(&[Picked { name: touched.face, seen: Some(seen) }], shape)?;
    now.first().copied().ok_or(CarryLost { lost: 1, all: 1 })
}

/// THE FACE `touched` A TOOL IS TOUCHED OFF ON, AS THE COPY OF ITS PART STANDS NOW: as it is on the copy held, carried
/// onto it from an earlier one.
///
/// # Errors
///
/// The part gone, its copy not drawn; [`CarryLost`] for a face found nowhere on it.
pub(crate) fn face_now(read: ChainRead<'_>, touched: TouchFace) -> Result<NameId, Refusal> {
    let gone = || told(&CamRefusal::NoSuchPart { part: touched.part });
    let part = read.section.part(touched.part).ok_or_else(gone)?;
    if !touched.taken().of_other_copy(part) {
        return Ok(touched.face);
    }
    let drawn = copy_drawn(PartEntry { id: touched.part, part }, read).map_err(|said| told(&said))?;
    touch_carried(touched, names_of(&drawn, read.facts)).map_err(|lost| told(&lost))
}

/// THE WALLS OF THE HOLES `holes` WERE TAKEN BY, carried onto `shape`, each seen at the middle of its hole's axis: a
/// round face is found again by a point on its axis, so a hole made deeper or shallower still holds it.
///
/// # Errors
///
/// [`CarryLost`] when one of them is found nowhere.
fn walls_carried(holes: &HolesTaken, shape: ShapeNames<'_>) -> Result<Vec<NameId>, CarryLost> {
    let picks: Vec<Picked> = holes
        .holes
        .iter()
        .flat_map(|hole| {
            let at = hole.top + hole.down.get() * (hole.depth.mm / 2.0);
            hole.faces.iter().map(move |face| Picked { name: *face, seen: Some(PlaceHint { at, way: None }) })
        })
        .collect();
    carried(&picks, shape)
}

/// THE WALLS `holes` WERE TAKEN BY, AS THE COPY OF THEIR PART STANDS NOW: as they are on the copy held, carried onto it
/// from an earlier one.
///
/// # Errors
///
/// The part gone, its copy not drawn; [`CarryLost`] for a wall found nowhere on it.
pub(crate) fn walls_now(read: ChainRead<'_>, holes: &HolesTaken) -> Result<Vec<NameId>, Refusal> {
    let all = || holes.holes.iter().flat_map(|hole| hole.faces.iter().copied()).collect();
    let part = read.section.part(holes.part).ok_or_else(|| told(&CamRefusal::NoSuchPart { part: holes.part }))?;
    let HolesFrom::Copy { imports } = holes.from else { return Ok(all()) };
    if imports == part.imports {
        return Ok(all());
    }
    let drawn = copy_drawn(PartEntry { id: holes.part, part }, read).map_err(|said| told(&said))?;
    walls_carried(holes, names_of(&drawn, read.facts)).map_err(|lost| told(&lost))
}

/// Where a face picked stood: on the first curve of its outline, facing along the normal of the plane the record lays
/// its curves in. `None` for a record of no curve.
fn face_seen(curves: &CurvesTaken) -> Option<PlaceHint> {
    let first = curves.runs.first()?.curves.first()?;
    Some(PlaceHint { at: curves.plane.lift(middle(first)?.at), way: Some(curves.plane.normal()) })
}

/// Every edge of `edges` with where it stood: the middle of the curve it is, the curves of the record standing in the
/// order of the edges (the edges of the loops are named in the order their curves run, the islands after them).
fn edges_seen(edges: &[NameId], curves: &CurvesTaken) -> Vec<Picked> {
    let mut laid = curves.runs.iter().flat_map(|run| run.curves.iter());
    edges
        .iter()
        .map(|edge| Picked { name: *edge, seen: laid.next().and_then(|curve| edge_seen(curve, curves.plane)) })
        .collect()
}

/// The middle of a curve of a record and its way there, lifted from its plane.
fn edge_seen(curve: &Curve, plane: Frame3) -> Option<PlaceHint> {
    let mid = middle(curve)?;
    let way = plane.x.get() * mid.way.get().x + plane.y.get() * mid.way.get().y;
    Some(PlaceHint { at: plane.lift(mid.at), way: way.unit() })
}

/// A point of a curve in its plane and the way the curve runs there.
struct OnCurve {
    at: qymcad_math::Point2,
    way: qymcad_math::Unit2,
}

/// The point of `curve` half way along its parameter, and its tangent there: an edge grown or shortened still runs
/// through it the way it ran.
fn middle(curve: &Curve) -> Option<OnCurve> {
    let span = curve.range();
    let t = f64::midpoint(span.from, span.to);
    Some(OnCurve { at: curve.at(t), way: curve.tangent(t)? })
}

/// What the step that brings a part in again carries its operations with.
#[derive(Clone, Copy)]
pub(crate) struct CarryIn<'a> {
    /// The part brought in again.
    pub(crate) part: PartCopyId,
    /// What stands for it in the CAD now: the body its new copy is the bytes of.
    pub(crate) source: &'a ShapeSource,
    /// What the step is run with.
    pub(crate) ctx: &'a SectionCtx<'a>,
    /// The section.
    pub(crate) own: &'a OwnSection,
}

/// THE PART BROUGHT IN AGAIN WITH ITS OPERATIONS CARRIED, as one step: every operation that lay on its old copy taken
/// again on the new one ([`crate::taken::taken_again`]), the new copy drawn from the body it is the bytes of
/// ([`DerivedFacts::body_drawn`]); one whose picks are not all found, or that is not taken again, stays on the old copy
/// and its row says why ([`lost_of`]): never dropped, never cut on a guess. The step waits until the copy of a bare
/// mesh is drawn ([`qymcad_tool::SectionOp::drawn_of`]). A sheet is drawn of its sketch by a kernel of its own: its
/// operations are taken again by their rows once the copy is drawn.
///
/// # Errors
///
/// The refusal of the section to a change carried ([`Applied::then`]); nothing changes.
pub(crate) fn carried_in(applied: Applied, ask: CarryIn<'_>) -> Result<Applied, CamRefusal> {
    let ShapeSource::Body(body) = ask.source else { return Ok(applied) };
    let ShapeDrawn::Drawn(drawn) = ask.ctx.facts.body_drawn(*body) else { return Ok(applied) };
    let fresh = FreshCopy { part: ask.part, drawn: &drawn };
    let applied = rested(applied, fresh)?;
    let section = applied.section.clone();
    let read = ChainRead {
        fresh: Some(fresh),
        ..ChainRead::of_section(ask.ctx, SectionHeld { section: &section, own: ask.own })
    };
    let stale: Vec<OperationId> = section
        .operations()
        .filter(|entry| entry.op.parts().contains(&ask.part) && section.lies_on_old_copy(entry.op))
        .map(|entry| entry.id)
        .collect();
    let mut step = applied;
    for id in stale {
        let Ok(change) = crate::taken::taken_again(id, read) else { continue };
        step = step.then(&CamOp::Record(RecordOp::ChangeOperation(Box::new(change))))?;
    }
    Ok(step)
}

/// THE COPY `fresh` OF A PART THE PERSON TIPPED OVER, RESTED AND MEASURED BY ITS OWN SHAPE, in the step that brings it
/// in again: the step tips it as far again knowing its outline alone, and a wedge held by the prism of its outline
/// stands over the table. A part not tipped stays as the step left it.
///
/// # Errors
///
/// The refusal of the section ([`Applied::then`]); nothing changes.
fn rested(applied: Applied, fresh: FreshCopy<'_>) -> Result<Applied, CamRefusal> {
    if applied.section.part(fresh.part).is_none_or(|part| part.tipped.is_identity()) {
        return Ok(applied);
    }
    let lay = Lay { by: Vec3::ZERO, turn: Angle::ZERO, tip: Rotation3::IDENTITY };
    let drawn = fresh.drawn.built.mesh().vertices().to_vec();
    applied.then(&CamOp::Lay(LayAsk { part: fresh.part, lay, drawn }))
}

/// WHAT OF THE OPERATION `entry` PICKED ON THE PART OF `copy` IS GONE from the copy it holds now, its names read in
/// `facts`; `None` for one whose picks on that part are all found there (taken again from its menu). A pick on another
/// part is not weighed: its names are of another copy.
pub(crate) fn lost_of(entry: OperationEntry<'_>, copy: FreshCopy<'_>, facts: &dyn DerivedFacts) -> Option<CarryLost> {
    let shape = names_of(copy.drawn, facts);
    let curves = entry.op.kind.curves().into_iter().filter(|curves| curves.part == copy.part);
    let curves = curves.filter_map(|curves| copy_pick_carried(curves, shape).and_then(Result::err));
    let holes = entry.op.kind.holes().filter(|holes| holes.part == copy.part);
    let holes = holes.filter(|holes| matches!(holes.from, HolesFrom::Copy { .. }));
    let walls = holes.and_then(|holes| walls_carried(holes, shape).err());
    let face = entry.op.zero.face().filter(|face| face.part == copy.part);
    let touched = face.and_then(|face| touch_carried(face, shape).err());
    curves.chain(walls).chain(touched).reduce(CarryLost::and)
}
