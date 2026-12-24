//! The loops of a copy as the person picked them: a flat face of it - its outer loop, and what stands up inside it - or
//! its edges joined into runs, laid in their plane in the frame of the copy with their exact curves, read off the copy
//! the view shows ([`qymcad_ops::DerivedFacts::drawn_shape`]). The one job owned here: the copies picks lie on, each as
//! drawn, and the loops its faces and edges picked are - for a cut and a drilling alike; the record they become is
//! [`crate::taken`]'s, the whole loop one edge or one wall of a window stands for is [`crate::rim`]'s.

use std::sync::Arc;

use qymcad_cam::{CamRefusal, CamSection, ImportedPart, PartCopyId, PartEntry, SetupSide};
use qymcad_curve2::weld::chains;
use qymcad_curve2::{Closure, Contour, TaggedEdge};
use qymcad_doc::{DocView, ItemRef, NameId, Refusal, TopoKind};
use qymcad_kernel_port::{Drawn, Fineness, SurfaceKind};
use qymcad_math::{Angle, Box2, Frame3, Length, Placement, Plane, Point3, Unit3, tol};
use qymcad_ops::{
    BodyDrawn, DerivedFacts, FaceDrawn, FaceLaidOn, RegionRuns, ShapeDrawn, face_outline, flat_edge_named, line_named,
};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_select::Picked;
use qymcad_tool::{BenchView, SectionCtx, SlotValue, ToolRead};

use crate::copy_index::{CopyIndex, IndexAsk, index_seen};
use crate::kept::OwnSection;
use crate::laid::{copy_of, copy_side, up_in_copy};
use crate::rim::{RimOn, Under, flat_plane};
use crate::section::told;
use crate::taken::{CurvesAsk, OpenRuns, RimlessWalls};

#[cfg(test)]
mod tests;

/// Why picks on copies make no loops, beyond what the CAM's data says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChainSaid {
    /// Nothing is picked, or a thing picked is no face or edge of a copy of a part brought in.
    NotOfCopy,
    /// The faces and edges picked lie on two copies.
    TwoCopies,
    /// More than one face, or a face beside edges: a cut runs round one face or along edges.
    OneFace,
    /// The copy is being drawn: the next frames have it.
    CopyDrawing,
    /// The copy could not be drawn.
    CopyUndrawn,
    /// The face picked is no flat face, or gives no outline.
    FaceNotFlat,
    /// The face picked is one of a free form ([`of_free_form`]) and bounds no flat face.
    FreeForm,
}

impl Said for ChainSaid {
    fn phrase(&self) -> Phrase {
        match self {
            ChainSaid::NotOfCopy => Phrase::new(key!("cam-chain-pick-copy")),
            ChainSaid::TwoCopies => Phrase::new(key!("cam-chain-two-copies")),
            ChainSaid::OneFace => Phrase::new(key!("cam-chain-one-face")),
            ChainSaid::CopyDrawing => Phrase::new(key!("cam-copy-drawing")),
            ChainSaid::CopyUndrawn => Phrase::new(key!("cam-copy-undrawn")),
            ChainSaid::FaceNotFlat => Phrase::new(key!("cam-chain-face-not-flat")),
            ChainSaid::FreeForm => Phrase::new(key!("cam-chain-free-form")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ChainSaid::CopyDrawing => Tone::Info,
            ChainSaid::NotOfCopy
            | ChainSaid::TwoCopies
            | ChainSaid::OneFace
            | ChainSaid::CopyUndrawn
            | ChainSaid::FaceNotFlat
            | ChainSaid::FreeForm => Tone::Refusal,
        }
    }
}

/// WHETHER THE COPY `drawn` IS A FREE FORM: no face of it is known to lie on a plane or on a round surface - a relief
/// or a scan, whose mesh splits into no surfaces, or a body of free surfaces alone. Such a copy has no holes and no
/// flat areas to find, and a refusal says so rather than asks for another pick.
pub(crate) fn of_free_form(drawn: &Drawn) -> bool {
    drawn.faces.surfaces().values().all(|kind| *kind == SurfaceKind::Free)
}

/// What picks are read against: the document, its facts and the section's data.
#[derive(Clone, Copy)]
pub(crate) struct ChainRead<'a> {
    /// The document.
    pub(crate) doc: DocView<'a>,
    /// The facts the copy is drawn from.
    pub(crate) facts: &'a dyn DerivedFacts,
    /// The number of every value of the document: the height of a text of a sketch.
    pub(crate) evaluation: &'a qymcad_doc::Evaluation,
    /// The data of the section.
    pub(crate) section: &'a CamSection,
    /// The section.
    pub(crate) own: &'a OwnSection,
    /// The person's shelf: the cutters of the libraries an operation chooses among.
    pub(crate) shelves: &'a dyn qymcad_tool::ShelfDoor,
    /// The copy of a part about to be, read in place of the one its side file draws: within the step that brings the
    /// part in again ([`crate::carry::carried_in`]); `None` everywhere else.
    pub(crate) fresh: Option<FreshCopy<'a>>,
}

/// THE COPY OF A PART AS IT IS ABOUT TO BE: drawn from the body it is taken from ([`DerivedFacts::body_drawn`]), read
/// in
/// place of its side file within the one step that brings the part in again - the new side file is not in the document
/// yet, and its bytes are the bytes of that body under the same names.
#[derive(Clone, Copy)]
pub(crate) struct FreshCopy<'a> {
    /// The part brought in again.
    pub(crate) part: PartCopyId,
    /// Its copy, drawn.
    pub(crate) drawn: &'a Arc<Drawn>,
}

/// The section a chain is read in: its data as held and the door it was read by.
#[derive(Clone, Copy)]
pub(crate) struct SectionHeld<'a> {
    /// The data of the section.
    pub(crate) section: &'a CamSection,
    /// The section.
    pub(crate) own: &'a OwnSection,
}

impl<'a> ChainRead<'a> {
    /// Read against what a tool reads: the document, its facts and its values as the tool in hand sees them.
    pub(crate) fn of_tool(read: &ToolRead<'a>, held: SectionHeld<'a>) -> ChainRead<'a> {
        ChainRead {
            doc: read.doc,
            facts: read.facts,
            evaluation: read.evaluation,
            section: held.section,
            own: held.own,
            shelves: read.shelves,
            fresh: None,
        }
    }

    /// Read against what the workbench sees after a rebuild.
    pub(crate) fn of_bench(view: &BenchView<'a>, held: SectionHeld<'a>) -> ChainRead<'a> {
        ChainRead {
            doc: view.doc,
            facts: view.facts,
            evaluation: view.evaluation,
            section: held.section,
            own: held.own,
            shelves: view.shelves,
            fresh: None,
        }
    }

    /// Read against what an operation of the section is run with.
    pub(crate) fn of_section(ctx: &SectionCtx<'a>, held: SectionHeld<'a>) -> ChainRead<'a> {
        ChainRead {
            doc: ctx.doc,
            facts: ctx.facts,
            evaluation: ctx.evaluation,
            section: held.section,
            own: held.own,
            shelves: ctx.shelves,
            fresh: None,
        }
    }
}

/// Loops of a copy laid in their plane, in the frame of the copy, each curve exact and named after its edge.
pub(crate) struct LaidLoops {
    /// The plane.
    pub(crate) plane: Frame3,
    /// What they were laid from.
    pub(crate) of: LoopsOf,
    /// The loops, and the runs of edges that do not close.
    pub(crate) loops: Vec<Contour<NameId>>,
    /// What a pocket goes round inside them, laid in the plane ([`RimOn::under`], [`RimOn::islands_of`]).
    pub(crate) islands: Vec<Contour<NameId>>,
    /// How far the walls go down from loops taken by their edges or walls ([`RimOn::under`]): as deep as the
    /// window is. `None` for a face picked, cut down to itself.
    pub(crate) walls_down: Option<Length>,
}

/// What loops of a copy were laid from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoopsOf {
    /// This flat face lying level.
    Face(NameId),
    /// Edges, picked or found round a window by its wall.
    Edges,
    /// The whole part as the spindle sees it, asked by this wall of it ([`outline_loops`]).
    Outline(NameId),
}

/// What the loops of a copy are asked for.
#[derive(Clone, Copy)]
pub(crate) struct LoopsAsk {
    /// What its operation asks: what a face clicked gives, whether its windows are gone round, and whether runs that do
    /// not close are taken as they are - where they are not, an edge alone stands for its loop.
    pub(crate) curves: CurvesAsk,
    /// The side the setup cuts from.
    pub(crate) from: SetupSide,
}

/// THE LOOPS THE FACE OR THE EDGES PICKED ON ONE COPY ARE: one flat face - its outer loop, and with what is inside it
/// asked the holes round which the part stands up - or its edges joined end to end into runs. Where closed loops are
/// asked, edges that close round nothing and walls stand each for the whole loop of the level face they bound: one
/// click on an edge or a wall of a window takes the window. Walls none of which bounds a level face - the round side of
/// a cylinder laid down - give the outline of the part where the operation takes it ([`outline_loops`]). The plane of
/// edges is the level of the setup's table carried into the copy, through the first point of the first edge.
///
/// # Errors
///
/// Nothing picked on the copy but the copy, more than one face, a face not flat, edges standing off one level; a face
/// of a free form that bounds nothing flat ([`ChainSaid::FreeForm`]).
pub(crate) fn copy_loops(copy: &PickedCopy<'_>, ask: LoopsAsk) -> Result<LaidLoops, Refusal> {
    let PickedCopy { picked, imported, drawn, index } = copy;
    // a copy picked whole is no chain
    if picked.faces.is_empty() && picked.edges.is_empty() {
        return Err(told(&ChainSaid::NotOfCopy));
    }
    let body = BodyDrawn { built: &drawn.built, lines: &drawn.lines };
    let placed = imported.placed;
    let on = RimOn { body, index, placed, ask };
    let alone = if picked.edges.is_empty() { picked.faces.as_slice() } else { &[] };
    let curved = of_free_form(drawn) && picked.faces.iter().any(|face| flat_plane(body, *face).is_none());
    let of_form = |refused: Refusal| if curved { told(&ChainSaid::FreeForm) } else { refused };
    match alone {
        [face] if ask.curves.open == OpenRuns::Taken || !on.is_wall(*face) => {
            return face_loops(&on, FacePicked { face: *face, placed }).map_err(of_form);
        }
        [] | [_, ..] => {}
    }
    if ask.curves.open == OpenRuns::Taken {
        let edges = EdgesPicked { names: &picked.edges, placed };
        return if picked.faces.is_empty() { edge_loops(body, edges) } else { Err(told(&ChainSaid::OneFace)) };
    }
    wall_loops(&on, picked).map_err(|refused| match refused {
        WallsRefused::NoRim => of_form(told(&CamRefusal::ChainNotLevel)),
        WallsRefused::Said(said) => *said,
    })
}

/// Why walls and edges picked are no closed loops.
enum WallsRefused {
    /// A wall rises from no level face: it has no loop to cut.
    NoRim,
    /// The refusal of what was picked.
    Said(Box<Refusal>),
}

impl From<Refusal> for WallsRefused {
    fn from(said: Refusal) -> WallsRefused {
        WallsRefused::Said(Box::new(said))
    }
}

/// THE CLOSED LOOPS THE WALLS AND THE EDGES `picked` LIE IN, each standing for the whole of its loop.
///
/// # Errors
///
/// A face picked that is no wall, a wall with no rim, the refusal of the edges.
fn wall_loops(on: &RimOn<'_>, picked: &CopyPicked) -> Result<LaidLoops, WallsRefused> {
    if !picked.faces.iter().all(|face| on.is_wall(*face)) {
        return Err(told(&ChainSaid::OneFace).into());
    }
    // walls, with edges beside them or alone
    let rims: Vec<Option<NameId>> = picked.faces.iter().map(|wall| on.rim_of_wall(*wall)).collect();
    if let ([wall, ..], []) = (picked.faces.as_slice(), picked.edges.as_slice())
        && on.ask.curves.rimless == RimlessWalls::OutlineOfPart
        && rims.iter().all(Option::is_none)
    {
        return Ok(outline_loops(on, *wall)?);
    }
    let mut edges = picked.edges.clone();
    for rim in rims {
        edges.push(rim.ok_or(WallsRefused::NoRim)?);
    }
    Ok(loops_whole(on, &edges, edge_loops(on.body, EdgesPicked { names: &edges, placed: on.placed }))?)
}

/// THE CLOSED LOOPS `edges` STAND FOR: the runs `laid` of them where every one closes of itself, else the whole loops
/// they lie on ([`RimOn::of_edges`]), with what stands under them ([`RimOn::under`]). An edge picked alone stands for
/// its loop though it closes of itself, round a round window. What bounds no level face stays as laid.
fn loops_whole(on: &RimOn<'_>, edges: &[NameId], laid: Result<LaidLoops, Refusal>) -> Result<LaidLoops, Refusal> {
    let closes = |laid: &LaidLoops| laid.loops.iter().all(|run| run.closure() == Closure::Closed);
    let laid = match laid {
        Ok(laid) if closes(&laid) && edges.len() > 1 => laid,
        laid => match on.of_edges(edges) {
            Some(whole) => edge_loops(on.body, EdgesPicked { names: &whole, placed: on.placed })?,
            None => return laid,
        },
    };
    let Under { down, islands } = on.under(&laid);
    Ok(LaidLoops { walls_down: down, islands, ..laid })
}

/// What was picked on a copy, the part brought in it is the copy of, and the copy as the view draws it.
pub(crate) struct PickedCopy<'a> {
    /// The faces and the edges picked.
    pub(crate) picked: CopyPicked,
    /// The part brought in.
    pub(crate) imported: &'a ImportedPart,
    /// The copy, drawn.
    pub(crate) drawn: Arc<Drawn>,
    /// Its triangles, found by where they stand.
    pub(crate) index: CopyIndex,
}

/// THE COPY `picks` LIE ON, as the view draws it: the one reading of picks on a copy, for a cut and a drilling alike.
///
/// # Errors
///
/// A pick of no copy or of two, the copy not drawn yet or not drawn at all.
pub(crate) fn picked_copy<'a>(picks: &[SlotValue], read: ChainRead<'a>) -> Result<PickedCopy<'a>, Refusal> {
    drawn_copy(copy_picked(picks, read.own)?, read)
}

/// THE COPY `picks` ASK A FACING DOWN TO THE TOP OF: the copy picked whole, or faces of one copy and no edge, none of
/// them lying level on the table - the side of a cylinder laid down, an end of it standing up, a slope. `None` for
/// anything else - an edge, a level face, picks on no copy or on several, a copy not drawn yet: those are read as a
/// facing down to the face picked, and refused there in its words.
pub(crate) fn top_faced(picks: &[SlotValue], read: ChainRead<'_>) -> Option<PartCopyId> {
    let PickedCopy { picked, imported, drawn, .. } = picked_copy(picks, read).ok()?;
    let level = |face: &NameId| {
        let face = FaceDrawn { built: &drawn.built, lines: &drawn.lines, face: *face };
        crate::rim::level_frame(face, imported.placed).is_some()
    };
    (picked.edges.is_empty() && !picked.faces.iter().any(level)).then_some(picked.part)
}

/// The copy of `picked` as the view draws it.
///
/// # Errors
///
/// The part is gone, its copy not drawn yet or not drawn at all.
pub(crate) fn drawn_copy(picked: CopyPicked, read: ChainRead<'_>) -> Result<PickedCopy<'_>, Refusal> {
    let imported = read.section.part(picked.part).ok_or_else(|| told(&ChainSaid::NotOfCopy))?;
    let entry = PartEntry { id: picked.part, part: imported };
    let CopyIndexed { drawn, index } = copy_indexed(entry, read).map_err(|said| told(&said))?;
    Ok(PickedCopy { picked, imported, drawn, index })
}

/// A copy as the view draws it, with its triangles found by where they stand.
pub(crate) struct CopyIndexed {
    /// The copy, drawn.
    pub(crate) drawn: Arc<Drawn>,
    /// Its triangles.
    pub(crate) index: CopyIndex,
}

/// The copy of the part `entry` as the view draws it ([`copy_indexed`]).
///
/// # Errors
///
/// Those of [`copy_indexed`].
pub(crate) fn copy_drawn(entry: PartEntry<'_>, read: ChainRead<'_>) -> Result<Arc<Drawn>, ChainSaid> {
    copy_indexed(entry, read).map(|copy| copy.drawn)
}

/// The copy of the part `entry` as the view draws it, and its triangles to be asked by where they stand.
///
/// # Errors
///
/// [`ChainSaid::CopyDrawing`] while it is being drawn or indexed, [`ChainSaid::CopyUndrawn`] where it could not be
/// drawn.
pub(crate) fn copy_indexed(entry: PartEntry<'_>, read: ChainRead<'_>) -> Result<CopyIndexed, ChainSaid> {
    if let Some(fresh) = read.fresh.filter(|fresh| fresh.part == entry.id) {
        return Ok(CopyIndexed { drawn: Arc::clone(fresh.drawn), index: CopyIndex::walked(fresh.drawn) });
    }
    let side = read.doc.section(read.own.code()).and_then(|held| copy_side(held, entry));
    let side = side.ok_or(ChainSaid::CopyUndrawn)?;
    match read.facts.drawn_shape(side, Fineness::View) {
        ShapeDrawn::Drawn(drawn) => {
            let ask = IndexAsk { part: entry.id, digest: side.digest(), drawn: &drawn };
            let index = index_seen(ask, read.facts).ok_or(ChainSaid::CopyDrawing)?;
            Ok(CopyIndexed { drawn, index })
        }
        ShapeDrawn::Waiting => Err(ChainSaid::CopyDrawing),
        ShapeDrawn::Refused(_) | ShapeDrawn::Unfinished => Err(ChainSaid::CopyUndrawn),
    }
}

/// The faces and the edges picked, of one copy.
pub(crate) struct CopyPicked {
    /// The part brought in whose copy they lie on.
    pub(crate) part: PartCopyId,
    /// The faces picked.
    pub(crate) faces: Vec<NameId>,
    /// The edges picked.
    pub(crate) edges: Vec<NameId>,
}

/// The copy `picks` lie on and their faces and edges: one copy.
fn copy_picked(picks: &[SlotValue], own: &OwnSection) -> Result<CopyPicked, Refusal> {
    let mut copies = copies_picked(picks, own)?.into_iter();
    let first = copies.next().ok_or_else(|| told(&ChainSaid::NotOfCopy))?;
    if copies.next().is_some() {
        return Err(told(&ChainSaid::TwoCopies));
    }
    Ok(first)
}

/// THE COPIES `picks` LIE ON, each with the faces and the edges picked on it, in the order the copies were first
/// picked: the one reading of picks on copies, for a contour of several parts and a cut of one alike.
///
/// # Errors
///
/// A pick of no copy, or of a vertex.
pub(crate) fn copies_picked(picks: &[SlotValue], own: &OwnSection) -> Result<Vec<CopyPicked>, Refusal> {
    let mut copies: Vec<CopyPicked> = Vec::new();
    for value in picks {
        let SlotValue::Item(Picked { item: ItemRef::Laid(laid), sub }) = value else {
            return Err(told(&ChainSaid::NotOfCopy));
        };
        let part = copy_of(*laid, own).ok_or_else(|| told(&ChainSaid::NotOfCopy))?;
        if !copies.iter().any(|copy| copy.part == part) {
            copies.push(CopyPicked { part, faces: Vec::new(), edges: Vec::new() });
        }
        // a copy picked whole names no face and no edge of it
        let Some(sub) = sub else { continue };
        let Some(copy) = copies.iter_mut().find(|copy| copy.part == part) else { continue };
        match sub.kind() {
            TopoKind::Face => copy.faces.push(sub.name()),
            TopoKind::Edge => copy.edges.push(sub.name()),
            TopoKind::Vertex => return Err(told(&ChainSaid::NotOfCopy)),
        }
    }
    Ok(copies)
}

/// Whether a plane of normal `normal` in the frame of a copy placed by `placed` lies level on the table.
pub(crate) fn level(placed: Placement, normal: Unit3) -> bool {
    placed.rotation.apply_unit(normal).get().z.abs() >= 1.0 - tol::SAME_WAY
}

/// The face picked on a copy, and where the copy stands.
#[derive(Clone, Copy)]
struct FacePicked {
    face: NameId,
    placed: Placement,
}

/// The outer loop of the flat face picked of the copy, in the face's plane; with what is inside it asked, the holes
/// round which the part stands up ([`stands_up`]) too, and those going down into the part where they are gone round.
fn face_loops(on: &RimOn<'_>, picked: FacePicked) -> Result<LaidLoops, Refusal> {
    let FacePicked { face, placed } = picked;
    let body = on.body;
    let plane = flat_plane(body, face).ok_or_else(|| told(&ChainSaid::FaceNotFlat))?;
    if !level(placed, plane.normal) {
        return Err(told(&CamRefusal::ChainNotLevel));
    }
    let frame = Frame3::from_normal(plane, Angle::ZERO);
    let laid = FaceLaidOn { frame, carry: Placement::IDENTITY };
    let drawn = FaceDrawn { built: body.built, lines: body.lines, face };
    let outline = face_outline(&drawn, laid).ok_or_else(|| told(&ChainSaid::FaceNotFlat))?;
    let islands = match on.ask.curves.region {
        RegionRuns::Outline => Vec::new(),
        RegionRuns::WithInside => on.islands_of(face, frame),
    };
    Ok(LaidLoops { plane: frame, of: LoopsOf::Face(face), loops: vec![outline.outer], islands, walls_down: None })
}

/// THE OUTLINE OF THE PART AS THE SPINDLE SEES IT, asked by `wall`: the convex line round every corner of the copy as
/// it is drawn, closed by straight sides, at the highest of them - the rectangle of a cylinder laid on its side. A
/// hollow of the outline is closed over, so a cut round it goes nowhere into the part, and a round end of it stands
/// inside the true one by as much as the copy strays ([`Drawn::strays`]). Its walls go down to the lowest corner where
/// the outline alone is asked, so a contour cuts round the whole part; a pocket inside it goes down by the depth typed.
///
/// # Errors
///
/// A copy of no corners, or one seen as a line.
fn outline_loops(on: &RimOn<'_>, wall: NameId) -> Result<LaidLoops, Refusal> {
    let up = up_in_copy(on.placed, on.ask.from);
    let end = |way: Unit3| on.index.corner_along(way.get()).ok_or_else(|| told(&ChainSaid::CopyUndrawn));
    let height = |corner: Point3| corner.to_vec().dot(up.get());
    let top = end(up)?;
    let lowest = height(end(up.reversed())?);
    let frame = Frame3::from_normal(Plane { origin: top, normal: up }, Angle::ZERO);
    let ring = on.index.outline_in(frame);
    let sides = crate::flats::polygon(&ring).ok_or_else(|| told(&CamRefusal::ChainNotLevel))?.curves;
    let laid = sides.into_iter().map(|curve| TaggedEdge { curve, tag: wall }).collect();
    let down = match on.ask.curves.region {
        RegionRuns::Outline => Some(Length::mm(height(top) - lowest)),
        RegionRuns::WithInside => None,
    };
    let loops = chains(laid, tol::WELD).contours;
    Ok(LaidLoops { plane: frame, of: LoopsOf::Outline(wall), loops, islands: Vec::new(), walls_down: down })
}

/// A hole of a flat face: the face, its plane and the loop of the hole.
#[derive(Clone, Copy)]
pub(crate) struct FaceHole<'a> {
    /// The face.
    pub(crate) face: NameId,
    /// A plane along it the loop is laid in.
    pub(crate) frame: Frame3,
    /// The level the part stands up over, looking up.
    pub(crate) over: Plane,
    /// The loop of the hole.
    pub(crate) hole: &'a Contour<NameId>,
}

/// WHETHER THE PART STANDS UP INSIDE A HOLE OF A FACE - a boss, which a pocket on the face goes round - rather than
/// only goes down into it - a drilled hole, a window, which it passes over: a face beyond an edge of the hole reaches
/// above the level, that of the face, or any corner of the part above it stands inside the hole - a boss within a
/// groove, whose wall goes down from the edge. `index` holds the triangles of `body`: those over the hole alone are
/// tried.
pub(crate) fn stands_up(body: BodyDrawn<'_>, index: &CopyIndex, at: FaceHole<'_>) -> bool {
    let is_above = |corner: Point3| at.over.depth(corner) > tol::HELD.mm;
    let beyond = |edge: NameId| {
        line_named(body.lines, edge).into_iter().flat_map(|line| line.faces.iter()).filter(|face| **face != at.face)
    };
    let walls_up = |edge: NameId| beyond(edge).any(|face| body.built.face_corners(face).any(is_above));
    if at.hole.edges().iter().any(|edge| walls_up(edge.tag)) {
        return true;
    }
    // the box of the hole first: the loop is laid anew for every corner weighed against it
    let bounds = at.hole.bounds();
    let over_hole = |span: &qymcad_math::Span3| {
        let corners = span.corners();
        corners.iter().any(|corner| is_above(*corner))
            && bounds.meets(Box2::of_points(corners.map(|corner| at.frame.project(corner))))
    };
    let stands_in = |corner: Point3| {
        let seen = at.frame.project(corner);
        is_above(corner) && bounds.meets(Box2::of_points([seen])) && at.hole.contains(seen)
    };
    index.any_near(&over_hole, &|triangle| triangle.corners.into_iter().any(stands_in))
}

/// The edges picked on a copy, and where the copy stands.
#[derive(Clone, Copy)]
struct EdgesPicked<'a> {
    names: &'a [NameId],
    placed: Placement,
}

/// The edges `names` of the copy joined into runs on the level of the table through the first point of the first.
fn edge_loops(body: BodyDrawn<'_>, picked: EdgesPicked<'_>) -> Result<LaidLoops, Refusal> {
    let EdgesPicked { names, placed } = picked;
    let line_of = |name: &NameId| line_named(body.lines, *name);
    let first = names.first().and_then(line_of).and_then(|line| line.points.first().copied());
    let origin = first.ok_or_else(|| told(&ChainSaid::CopyUndrawn))?;
    let frame = Frame3::from_normal(Plane { origin, normal: up_in_copy(placed, SetupSide::Top) }, Angle::ZERO);
    let on = FaceLaidOn { frame, carry: Placement::IDENTITY };
    let mut laid = Vec::new();
    for name in names {
        let line = line_of(name).ok_or_else(|| told(&ChainSaid::CopyUndrawn))?;
        if line.points.iter().any(|p| frame.depth(*p).abs() > tol::HELD.mm) {
            return Err(told(&CamRefusal::ChainNotLevel));
        }
        let curve = flat_edge_named(body, *name, on).ok_or_else(|| told(&CamRefusal::ChainNotLevel))?;
        laid.push(TaggedEdge { curve, tag: *name });
    }
    let found = chains(laid, tol::WELD);
    if !found.left.is_empty() {
        return Err(told(&CamRefusal::ChainNotClosed));
    }
    Ok(LaidLoops { plane: frame, of: LoopsOf::Edges, loops: found.contours, islands: Vec::new(), walls_down: None })
}
