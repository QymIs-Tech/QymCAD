//! The chain of a cut as the person picked it on a copy: a flat face of a copy (its outer loop, the islands what stands
//! up inside it) or edges of a copy that close into one loop, laid in their plane in the frame of the copy with their
//! exact curves, read off the copy the view shows ([`qymcad_ops::DerivedFacts::drawn_shape`]). The one job owned here:
//! the picks of a cut read into the [`ChainTaken`] and the [`IslandTaken`] the record keeps - for the preview of the
//! tool and for the operation alike.

use std::sync::Arc;

use qymcad_cam::{
    CamRefusal, CamSection, ChainEdge, ChainTaken, ImportedPart, IslandTaken, PartCopyId, PartEntry, SetupSide,
};
use qymcad_curve2::weld::chains;
use qymcad_curve2::{Contour, TaggedEdge};
use qymcad_doc::{DocView, ItemRef, NameId, Refusal, TopoKind};
use qymcad_kernel_port::Drawn;
use qymcad_math::{Angle, Box2, Frame3, Placement, Plane, Point3, Unit3, tol};
use qymcad_ops::{BodyDrawn, DerivedFacts, FaceDrawn, FaceLaidOn, ShapeDrawn, face_outline, flat_edge_named};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_select::Picked;
use qymcad_tool::{SectionCtx, SlotValue, ToolRead};

use crate::kept::OwnSection;
use crate::laid::{copy_of, copy_side, up_in_copy};
use crate::section::told;
use crate::swept::PartUnder;

/// Why the picks of a contour make no chain, beyond what the CAM's data says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChainSaid {
    /// Nothing is picked, or a thing picked is no face or edge of a copy of a part brought in.
    NotOfCopy,
    /// The faces and edges picked lie on two copies.
    TwoCopies,
    /// More than one face, or a face beside edges: a contour runs round one face or one loop of edges.
    OneFace,
    /// The copy is being drawn: the next frames have it.
    CopyDrawing,
    /// The copy could not be drawn.
    CopyUndrawn,
    /// The face picked is no flat face, or gives no outline.
    FaceNotFlat,
    /// The edges of a contour close into more loops than one on a part.
    SeveralLoops,
    /// The loops of the edges of a pocket stand apart, or one island inside another.
    LoopsOfNoPocket,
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
            ChainSaid::SeveralLoops => Phrase::new(key!("cam-chain-several-loops")),
            ChainSaid::LoopsOfNoPocket => Phrase::new(key!("cam-chain-loops-of-no-pocket")),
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
            | ChainSaid::SeveralLoops
            | ChainSaid::LoopsOfNoPocket => Tone::Refusal,
        }
    }
}

/// What the chain is read against: the document, its facts and the section's data.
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
        }
    }
}

/// A chain picked and the islands inside it: what a contour runs along (the chain alone) and a pocket clears.
#[derive(Clone, Debug)]
pub(crate) struct RegionTaken {
    /// The chain: the outer loop of the face, or the loop of the edges.
    pub(crate) outline: ChainTaken,
    /// What stands up inside it, in the plane of the chain: the holes of the face whose walls go up, the loops of edges
    /// inside the outer one.
    pub(crate) islands: Vec<IslandTaken>,
    /// The part it lies on.
    pub(crate) part: PartUnder,
}

/// THE CHAIN `picks` MAKE AND ITS ISLANDS: one flat face of a copy - its outer loop, the islands its holes round which
/// the part stands up - or edges of one copy closing into one loop and loops inside it, its islands, laid in their
/// plane in the frame of the copy, each curve exact and named after its edge. The plane of edges is the level of the
/// setup's table carried into the copy, through the first point of the first edge.
///
/// # Errors
///
/// A pick of no copy or of two, more than one face, the copy not drawn yet, a face not flat, edges standing off one
/// level or not closing, loops standing apart or one island inside another.
pub(crate) fn region_of(picks: &[SlotValue], read: ChainRead<'_>) -> Result<RegionTaken, Refusal> {
    region_picked(picked_copy(picks, read)?, LoopsFor::Pocket)
}

/// The region the faces and the edges picked on one copy make ([`region_of`]).
fn region_picked(copy: PickedCopy<'_>, loops: LoopsFor) -> Result<RegionTaken, Refusal> {
    let PickedCopy { picked, imported, drawn } = copy;
    // a copy picked whole is no chain
    if picked.faces.is_empty() && picked.edges.is_empty() {
        return Err(told(&ChainSaid::NotOfCopy));
    }
    let body = BodyDrawn { built: &drawn.built, lines: &drawn.lines };
    // one face alone, or edges alone
    let laid = if picked.faces.is_empty() {
        edges_chain(body, EdgesPicked { names: &picked.edges, placed: imported.placed }, loops)?
    } else {
        let [face] = picked.faces.as_slice() else { return Err(told(&ChainSaid::OneFace)) };
        if !picked.edges.is_empty() {
            return Err(told(&ChainSaid::OneFace));
        }
        let on = FacePicked { face: *face, placed: imported.placed };
        face_chain(body, on, loops)?
    };
    let outline = ChainTaken { part: picked.part, imports: imported.imports, plane: laid.plane, edges: laid.edges };
    Ok(RegionTaken {
        outline,
        islands: laid.islands,
        part: PartUnder { drawn, plane: laid.plane, placed: imported.placed },
    })
}

/// What was picked on a copy, the part brought in it is the copy of, and the copy as the view draws it.
pub(crate) struct PickedCopy<'a> {
    /// The faces and the edges picked.
    pub(crate) picked: CopyPicked,
    /// The part brought in.
    pub(crate) imported: &'a ImportedPart,
    /// The copy, drawn.
    pub(crate) drawn: Arc<Drawn>,
}

/// THE CHAINS `picks` MAKE, one to every copy they lie on, in the order the copies were first picked - the chains of a
/// contour of several parts; each the region of [`region_of`], its islands left out.
///
/// # Errors
///
/// A pick of no copy; the refusal of [`region_of`] for the picks of a copy.
pub(crate) fn chains_of(picks: &[SlotValue], read: ChainRead<'_>) -> Result<Vec<RegionTaken>, Refusal> {
    copies_picked(picks, read.own)?
        .into_iter()
        .map(|picked| region_picked(drawn_copy(picked, read)?, LoopsFor::Contour))
        .collect()
}

/// THE COPY `picks` LIE ON, as the view draws it: the one reading of picks on a copy, for a cut and a drilling alike.
///
/// # Errors
///
/// A pick of no copy or of two, the copy not drawn yet or not drawn at all.
pub(crate) fn picked_copy<'a>(picks: &[SlotValue], read: ChainRead<'a>) -> Result<PickedCopy<'a>, Refusal> {
    drawn_copy(copy_picked(picks, read.own)?, read)
}

/// The copy of `picked` as the view draws it.
fn drawn_copy(picked: CopyPicked, read: ChainRead<'_>) -> Result<PickedCopy<'_>, Refusal> {
    let imported = read.section.part(picked.part).ok_or_else(|| told(&ChainSaid::NotOfCopy))?;
    let drawn = copy_drawn(PartEntry { id: picked.part, part: imported }, read).map_err(|said| told(&said))?;
    Ok(PickedCopy { picked, imported, drawn })
}

/// The copy of the part `entry` as the view draws it.
///
/// # Errors
///
/// [`ChainSaid::CopyDrawing`] while it is being drawn, [`ChainSaid::CopyUndrawn`] where it could not be.
pub(crate) fn copy_drawn(entry: PartEntry<'_>, read: ChainRead<'_>) -> Result<Arc<Drawn>, ChainSaid> {
    let side = read.doc.section(read.own.code()).and_then(|held| copy_side(held, entry));
    match side.map(|side| read.facts.drawn_shape(side)) {
        Some(ShapeDrawn::Drawn(drawn)) => Ok(drawn),
        Some(ShapeDrawn::Waiting) => Err(ChainSaid::CopyDrawing),
        Some(ShapeDrawn::Refused(_) | ShapeDrawn::Unfinished) | None => Err(ChainSaid::CopyUndrawn),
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
fn copies_picked(picks: &[SlotValue], own: &OwnSection) -> Result<Vec<CopyPicked>, Refusal> {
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

/// A chain laid in its plane, in the frame of the copy, and the islands inside it.
struct LaidChain {
    plane: Frame3,
    edges: Vec<ChainEdge>,
    islands: Vec<IslandTaken>,
}

/// The edges of a contour as a chain keeps them: each its curve and the name of its edge.
fn chain_edges(contour: &Contour<NameId>) -> Vec<ChainEdge> {
    contour.edges().iter().map(|edge| ChainEdge { name: edge.tag, curve: edge.curve.clone() }).collect()
}

/// Whether a plane of normal `normal` in the frame of a copy placed by `placed` lies level on the table.
fn level(placed: Placement, normal: Unit3) -> bool {
    placed.rotation.apply_unit(normal).get().z.abs() >= 1.0 - tol::SAME_WAY
}

/// The face picked on a copy, and where the copy stands.
#[derive(Clone, Copy)]
struct FacePicked {
    face: NameId,
    placed: Placement,
}

/// The outer loop of the flat face picked of the copy, in the face's plane; for a pocket the holes round which the part
/// stands up ([`stands_up`]) its islands, a hole going down into the part passed over.
fn face_chain(body: BodyDrawn<'_>, picked: FacePicked, loops: LoopsFor) -> Result<LaidChain, Refusal> {
    let FacePicked { face, placed } = picked;
    let plane = body.built.face_plane(&face).ok_or_else(|| told(&ChainSaid::FaceNotFlat))?;
    if !level(placed, plane.normal) {
        return Err(told(&CamRefusal::ChainNotLevel));
    }
    let frame = Frame3::from_normal(plane, Angle::ZERO);
    let on = FaceLaidOn { frame, carry: Placement::IDENTITY };
    let drawn = FaceDrawn { built: body.built, lines: body.lines, face };
    let region = face_outline(&drawn, on).ok_or_else(|| told(&ChainSaid::FaceNotFlat))?;
    let up = region.holes.iter().filter(|hole| stands_up(body, FaceHole { face, frame, hole }));
    let islands = match loops {
        LoopsFor::Contour => Vec::new(),
        LoopsFor::Pocket => up.map(|hole| IslandTaken { edges: chain_edges(hole) }).collect(),
    };
    Ok(LaidChain { plane: frame, edges: chain_edges(&region.outer), islands })
}

/// A hole of a flat face: the face, its plane and the loop of the hole.
#[derive(Clone, Copy)]
struct FaceHole<'a> {
    face: NameId,
    frame: Frame3,
    hole: &'a Contour<NameId>,
}

/// WHETHER THE PART STANDS UP INSIDE A HOLE OF A FACE - a boss, which a pocket on the face goes round - rather than
/// only goes down into it - a drilled hole, a window, which it passes over: a face beyond an edge of the hole reaches
/// above the plane of the face, or any corner of the part above it stands inside the hole - a boss within a groove,
/// whose wall goes down from the edge.
fn stands_up(body: BodyDrawn<'_>, at: FaceHole<'_>) -> bool {
    let is_above = |corner: Point3| at.frame.depth(corner) > tol::HELD.mm;
    let beyond = |edge: NameId| {
        let line = body.lines.iter().find(|line| line.name == edge);
        line.into_iter().flat_map(|line| line.faces.iter()).filter(|face| **face != at.face)
    };
    let walls_up = |edge: NameId| beyond(edge).any(|face| body.built.face_corners(face).any(is_above));
    if at.hole.edges().iter().any(|edge| walls_up(edge.tag)) {
        return true;
    }
    let mut corners = body.built.mesh().placed_triangles().flat_map(|triangle| triangle.corners);
    // the box of the hole first: the loop is laid anew for every corner weighed against it
    let bounds = at.hole.bounds();
    corners.any(|corner| {
        let seen = at.frame.project(corner);
        is_above(corner) && bounds.meets(Box2::of_points([seen])) && at.hole.contains(seen)
    })
}

/// The edges picked on a copy, and where the copy stands.
#[derive(Clone, Copy)]
struct EdgesPicked<'a> {
    names: &'a [NameId],
    placed: Placement,
}

/// What the loops of edges picked are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoopsFor {
    /// One loop, which a contour runs along.
    Contour,
    /// An outline and the islands inside it, which a pocket clears between.
    Pocket,
}

/// Loops of edges told apart: the outer one and the islands inside it.
struct LoopsNested {
    outer: Contour<NameId>,
    islands: Vec<Contour<NameId>>,
}

/// THE LOOPS TOLD APART for what they are picked for: one loop the outline of either; several, for a pocket, the
/// largest round all the others, its islands, none of them inside another ([`Contour::smallest_holder`]).
///
/// # Errors
///
/// No loop; several for a contour; loops of a pocket standing apart, or one island inside another.
fn nested(mut loops: Vec<Contour<NameId>>, wanted: LoopsFor) -> Result<LoopsNested, Refusal> {
    let size = |one: &Contour<NameId>| one.signed_area().abs();
    let largest = loops.iter().enumerate().max_by(|a, b| size(a.1).total_cmp(&size(b.1))).map(|(at, _)| at);
    let outer = loops.remove(largest.ok_or_else(|| told(&CamRefusal::ChainNotClosed))?);
    match wanted {
        LoopsFor::Contour if !loops.is_empty() => return Err(told(&ChainSaid::SeveralLoops)),
        LoopsFor::Contour | LoopsFor::Pocket => {}
    }
    // smallest first: whatever holds an island and is larger stands after it
    loops.sort_by(|a, b| size(a).total_cmp(&size(b)));
    let lone = |at: usize, island: &Contour<NameId>| {
        outer.holds_whole(island) && loops.get(at + 1..).is_none_or(|larger| island.smallest_holder(larger).is_none())
    };
    if loops.iter().enumerate().all(|(at, island)| lone(at, island)) {
        Ok(LoopsNested { outer, islands: loops })
    } else {
        Err(told(&ChainSaid::LoopsOfNoPocket))
    }
}

/// The edges `names` of the copy joined into one loop and loops inside it, the islands, on the level of the table
/// through the first point of the first.
fn edges_chain(body: BodyDrawn<'_>, picked: EdgesPicked<'_>, loops: LoopsFor) -> Result<LaidChain, Refusal> {
    let EdgesPicked { names, placed } = picked;
    let line_of = |name: &NameId| body.lines.iter().find(|line| line.name == *name);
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
    let LoopsNested { outer, islands } = nested(found.contours, loops)?;
    let islands = islands.iter().map(|inner| IslandTaken { edges: chain_edges(inner) }).collect();
    Ok(LaidChain { plane: frame, edges: chain_edges(&outer), islands })
}
