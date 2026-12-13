//! The chain of a cut as the person picked it on a copy: a flat face of a copy (its outer loop, its holes the islands)
//! or edges of a copy that close into one loop, laid in their plane in the frame of the copy with their exact curves,
//! read off the copy the view shows ([`qymcad_ops::DerivedFacts::drawn_shape`]). The one job owned here: the picks of a
//! cut read into the [`ChainTaken`] and the [`IslandTaken`] the record keeps - for the preview of the tool and for the
//! operation alike.

use std::sync::Arc;

use qymcad_cam::{CamRefusal, CamSection, ChainEdge, ChainTaken, ImportedPart, IslandTaken, PartCopyId, copy_name};
use qymcad_curve2::TaggedEdge;
use qymcad_curve2::weld::chains;
use qymcad_doc::{DocView, ItemRef, NameId, Refusal, TopoKind};
use qymcad_kernel_port::Drawn;
use qymcad_math::{Angle, Frame3, Placement, Plane, Unit3, tol};
use qymcad_ops::{BodyDrawn, DerivedFacts, FaceDrawn, FaceLaidOn, ShapeDrawn, face_outline, flat_edge_named};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_select::Picked;
use qymcad_tool::{SectionCode, SectionCtx, SlotValue, ToolRead};

use crate::laid::copy_of;
use crate::section::told;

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
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ChainSaid::CopyDrawing => Tone::Info,
            ChainSaid::NotOfCopy
            | ChainSaid::TwoCopies
            | ChainSaid::OneFace
            | ChainSaid::CopyUndrawn
            | ChainSaid::FaceNotFlat => Tone::Refusal,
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
    /// The code of the section.
    pub(crate) code: &'a SectionCode,
    /// The person's shelf: the cutters of the libraries an operation chooses among.
    pub(crate) shelves: &'a dyn qymcad_tool::ShelfDoor,
}

/// The section a chain is read in: its data as held and its code.
#[derive(Clone, Copy)]
pub(crate) struct SectionHeld<'a> {
    /// The data of the section.
    pub(crate) section: &'a CamSection,
    /// The code of the section.
    pub(crate) code: &'a SectionCode,
}

impl<'a> ChainRead<'a> {
    /// Read against what a tool reads: the document, its facts and its values as the tool in hand sees them.
    pub(crate) fn of_tool(read: &ToolRead<'a>, held: SectionHeld<'a>) -> ChainRead<'a> {
        ChainRead {
            doc: read.doc,
            facts: read.facts,
            evaluation: read.evaluation,
            section: held.section,
            code: held.code,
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
            code: held.code,
            shelves: ctx.shelves,
        }
    }
}

/// A chain picked and the islands inside it: what a contour runs along (the chain alone) and a pocket clears.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RegionTaken {
    /// The chain: the outer loop of the face, or the loop of the edges.
    pub(crate) outline: ChainTaken,
    /// The holes of the face, in the plane of the chain; none for edges.
    pub(crate) islands: Vec<IslandTaken>,
}

/// THE CHAIN `picks` MAKE AND ITS ISLANDS: one flat face of a copy - its outer loop, its holes the islands - or edges
/// of one copy closing into one loop, laid in their plane in the frame of the copy, each curve exact and named after
/// its edge. The plane of edges is the level of the setup's table carried into the copy, through the first point of
/// the first edge.
///
/// # Errors
///
/// A pick of no copy or of two, more than one face, the copy not drawn yet, a face not flat, edges standing off one
/// level or not closing into one loop.
pub(crate) fn region_of(picks: &[SlotValue], read: ChainRead<'_>) -> Result<RegionTaken, Refusal> {
    region_picked(picked_copy(picks, read)?)
}

/// The region the faces and the edges picked on one copy make ([`region_of`]).
fn region_picked(copy: PickedCopy<'_>) -> Result<RegionTaken, Refusal> {
    let PickedCopy { picked, imported, drawn } = copy;
    // a copy picked whole is no chain
    if picked.faces.is_empty() && picked.edges.is_empty() {
        return Err(told(&ChainSaid::NotOfCopy));
    }
    let body = BodyDrawn { built: &drawn.built, lines: &drawn.lines };
    // one face alone, or edges alone
    let laid = if picked.faces.is_empty() {
        edges_chain(body, &picked.edges, imported.placed)?
    } else {
        let [face] = picked.faces.as_slice() else { return Err(told(&ChainSaid::OneFace)) };
        if !picked.edges.is_empty() {
            return Err(told(&ChainSaid::OneFace));
        }
        face_chain(body, *face, imported.placed)?
    };
    let outline = ChainTaken { part: picked.part, imports: imported.imports, plane: laid.plane, edges: laid.edges };
    Ok(RegionTaken { outline, islands: laid.islands })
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
/// contour of several parts; each the chain of [`region_of`], its islands left out.
///
/// # Errors
///
/// A pick of no copy; the refusal of [`region_of`] for the picks of a copy.
pub(crate) fn chains_of(picks: &[SlotValue], read: ChainRead<'_>) -> Result<Vec<ChainTaken>, Refusal> {
    copies_picked(picks, read.code)?
        .into_iter()
        .map(|picked| region_picked(drawn_copy(picked, read)?).map(|region| region.outline))
        .collect()
}

/// THE COPY `picks` LIE ON, as the view draws it: the one reading of picks on a copy, for a cut and a drilling alike.
///
/// # Errors
///
/// A pick of no copy or of two, the copy not drawn yet or not drawn at all.
pub(crate) fn picked_copy<'a>(picks: &[SlotValue], read: ChainRead<'a>) -> Result<PickedCopy<'a>, Refusal> {
    drawn_copy(copy_picked(picks, read.code)?, read)
}

/// The copy of `picked` as the view draws it.
fn drawn_copy(picked: CopyPicked, read: ChainRead<'_>) -> Result<PickedCopy<'_>, Refusal> {
    let imported = read.section.part(picked.part).ok_or_else(|| told(&ChainSaid::NotOfCopy))?;
    let name = copy_name(picked.part, imported.imports).ok_or_else(|| told(&ChainSaid::NotOfCopy))?;
    let side = read.doc.section(read.code.code()).and_then(|held| held.side(&name));
    let drawn = match side.map(|side| read.facts.drawn_shape(side)) {
        Some(ShapeDrawn::Drawn(drawn)) => drawn,
        Some(ShapeDrawn::Waiting) => return Err(told(&ChainSaid::CopyDrawing)),
        Some(ShapeDrawn::Refused(_) | ShapeDrawn::Unfinished) | None => return Err(told(&ChainSaid::CopyUndrawn)),
    };
    Ok(PickedCopy { picked, imported, drawn })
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
fn copy_picked(picks: &[SlotValue], code: &SectionCode) -> Result<CopyPicked, Refusal> {
    let mut copies = copies_picked(picks, code)?.into_iter();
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
fn copies_picked(picks: &[SlotValue], code: &SectionCode) -> Result<Vec<CopyPicked>, Refusal> {
    let mut copies: Vec<CopyPicked> = Vec::new();
    for value in picks {
        let SlotValue::Item(Picked { item: ItemRef::Laid(laid), sub }) = value else {
            return Err(told(&ChainSaid::NotOfCopy));
        };
        let part = copy_of(*laid, code).ok_or_else(|| told(&ChainSaid::NotOfCopy))?;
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
fn chain_edges(contour: &qymcad_curve2::Contour<NameId>) -> Vec<ChainEdge> {
    contour.edges().iter().map(|edge| ChainEdge { name: edge.tag, curve: edge.curve.clone() }).collect()
}

/// Whether a plane of normal `normal` in the frame of a copy placed by `placed` lies level on the table.
fn level(placed: Placement, normal: Unit3) -> bool {
    placed.rotation.apply_unit(normal).get().z.abs() >= 1.0 - tol::SAME_WAY
}

/// The outer loop of the flat face `face` of the copy, in the face's plane, its holes the islands.
fn face_chain(body: BodyDrawn<'_>, face: NameId, placed: Placement) -> Result<LaidChain, Refusal> {
    let plane = body.built.face_plane(&face).ok_or_else(|| told(&ChainSaid::FaceNotFlat))?;
    if !level(placed, plane.normal) {
        return Err(told(&CamRefusal::ChainNotLevel));
    }
    let frame = Frame3::from_normal(plane, Angle::ZERO);
    let on = FaceLaidOn { frame, carry: Placement::IDENTITY };
    let drawn = FaceDrawn { built: body.built, lines: body.lines, face };
    let region = face_outline(&drawn, on).ok_or_else(|| told(&ChainSaid::FaceNotFlat))?;
    let islands = region.holes.iter().map(|hole| IslandTaken { edges: chain_edges(hole) }).collect();
    Ok(LaidChain { plane: frame, edges: chain_edges(&region.outer), islands })
}

/// The edges `names` of the copy joined into one loop, on the level of the table through the first point of the first.
fn edges_chain(body: BodyDrawn<'_>, names: &[NameId], placed: Placement) -> Result<LaidChain, Refusal> {
    let up = placed.rotation.inverse().apply_unit(Unit3::Z);
    let line_of = |name: &NameId| body.lines.iter().find(|line| line.name == *name);
    let first = names.first().and_then(line_of).and_then(|line| line.points.first().copied());
    let origin = first.ok_or_else(|| told(&ChainSaid::CopyUndrawn))?;
    let frame = Frame3::from_normal(Plane { origin, normal: up }, Angle::ZERO);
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
    let [closed] = found.contours.as_slice() else { return Err(told(&CamRefusal::ChainNotClosed)) };
    if !found.left.is_empty() {
        return Err(told(&CamRefusal::ChainNotClosed));
    }
    Ok(LaidChain { plane: frame, edges: chain_edges(closed), islands: Vec::new() })
}
