//! The work of every [`Work`] variant: its ask record turned into the calls of the bridge, the shape it makes handed
//! back to the door with the tool it brought (for the intent) and what the naming needs of it. One module per group of
//! variants; the door does everything every operation needs (the cleaning, the intent, the naming, the mesh).
//!
//! Before a work that names faces or edges, the names are asked of the body (`qym_ask_names_held`), so a refusal for
//! names not found carries the names lost and the count held.

mod blend;

pub(crate) use blend::chamfer_legs;
mod copies;
mod faces;
mod profile;
mod solids;

use std::collections::HashMap;

use qymcad_kernel_port::{
    BodyKey, InputBody, LandingNote, NameId, Named, RefusalReason, RoleRecipe, SiteName, Stop, ToolVolume, Work,
};
use qymcad_math::{Length, Relative};

use crate::bridge::{self, Context, Element, Precision, Refused, Shape};
use crate::memo::{KeptUnder, SharedMemo};
use qymcad_threads::ThreadBudget;

/// What one work is done with: the bridge, the held shapes (read, never changed), the source body, the memory of
/// blends, the stop, and the recipe of the names.
pub(crate) struct OpCx<'a> {
    /// The context of the session's calls.
    pub(crate) cx: &'a Context,
    /// The held shapes.
    pub(crate) shapes: &'a HashMap<BodyKey, Shape>,
    /// The source body, when the work reads one.
    pub(crate) source: Option<&'a Shape>,
    /// The factory's memory of blends.
    pub(crate) memo: &'a SharedMemo,
    /// The threads the program's own part of the work is spread over.
    pub(crate) threads: &'a ThreadBudget,
    /// The stop the work listens to.
    pub(crate) stop: &'a dyn Stop,
    /// What the faces are named after.
    pub(crate) roles: &'a RoleRecipe,
    /// What the body is kept under in the memo once the door has cleaned it: set by a blend, or a solid of a mesh,
    /// the memo did not answer and that made a body; `None` for every other work.
    pub(crate) keep_cleaned: Option<KeptUnder>,
}

/// The outcome of `work`, asked of the memo first. A refusal is kept at once; a body is kept by the door once it has
/// cleaned it (`OpCx::keep_cleaned`), so an answer of the memo lands with nothing left to clean.
fn remembered(
    ocx: &mut OpCx<'_>,
    under: KeptUnder,
    work: impl FnOnce() -> Result<Made, Refused>,
) -> Result<Made, Refused> {
    if let Some(found) = ocx.memo.find(ocx.cx, &under) {
        return found;
    }
    let outcome = work();
    // counted where the kernel worked it out, whether or not it is kept after: a stop before the door keeps the body
    // still cost the build
    if !matches!(&outcome, Err(refused) if matches!(refused.reason(), RefusalReason::Stopped)) {
        ocx.memo.count_whole();
    }
    match &outcome {
        Ok(_) => ocx.keep_cleaned = Some(under),
        Err(_) => ocx.memo.keep(ocx.cx, under, &outcome),
    }
    outcome
}

impl<'a> OpCx<'a> {
    /// The source body; a work that reads one and has none is refused (the door checks the source first, so this
    /// is a request the door let through by mistake).
    pub(crate) fn source(&self) -> Result<&'a Shape, Refused> {
        self.source.ok_or_else(|| Refused::of(RefusalReason::NeedsSourceBody, "door/source"))
    }

    /// The held body `key`, named as `input` in a refusal.
    pub(crate) fn held(&self, key: BodyKey, input: InputBody) -> Result<&'a Shape, Refused> {
        let shapes: &'a HashMap<BodyKey, Shape> = self.shapes;
        shapes.get(&key).ok_or_else(|| Refused::of(RefusalReason::BodyNotHeld { input }, "door/held"))
    }
}

/// How large the body was built: at the size asked, or a hair short of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SizeTaken {
    /// At the size asked, by the work or by the exact construction of its limiting case.
    AsAsked,
    /// A hair short: the factor on the size it was built at.
    SteppedBack {
        /// The factor, under one.
        factor: f64,
    },
}

/// What a work made, before the door cleans, judges and names it.
pub(crate) struct Made {
    /// The shape.
    pub(crate) shape: Shape,
    /// The tool the work brought, measured before it met the body.
    pub(crate) tool: ToolVolume,
    /// The size it was built at.
    pub(crate) size: SizeTaken,
    /// The width under which a face of the result is a crack the door takes out.
    pub(crate) sliver: Length,
    /// What the person is told in yellow besides a step back.
    pub(crate) notes: Vec<LandingNote>,
    /// The edges of a blend in the order the bridge was asked them; empty for every other work.
    pub(crate) blend_edges: Vec<NameId>,
    /// The names of the hole sites; empty for every other work.
    pub(crate) sites: Vec<SiteName>,
    /// The factor a brought-in body came at; 1.0 for every other.
    pub(crate) scale: f64,
}

/// The width under which a face of any result is a crack: 1e-5 mm, a rounding as wide as its wall leaves one, and the
/// next blend beside it breaks on it.
pub(crate) const CRACK: Length = Length::mm(1e-5);

impl Made {
    /// What a plain work made: a shape, no tool, at its size.
    pub(crate) fn plain(shape: Shape) -> Made {
        Made {
            shape,
            tool: ToolVolume::NoTool,
            size: SizeTaken::AsAsked,
            sliver: CRACK,
            notes: Vec::new(),
            blend_edges: Vec::new(),
            sites: Vec::new(),
            scale: 1.0,
        }
    }

    /// What a work that brings a tool made.
    pub(crate) fn with_tool(shape: Shape, tool: ToolVolume) -> Made {
        Made { tool, ..Made::plain(shape) }
    }

    /// The note a step back gives, when the body was built short.
    pub(crate) fn step_note(&self) -> Option<LandingNote> {
        match self.size {
            SizeTaken::AsAsked => None,
            SizeTaken::SteppedBack { factor } => Some(LandingNote::SteppedBack { by: Relative::of(1.0 - factor) }),
        }
    }
}

/// The volume of a tool, measured exactly before it meets the body: what the threshold of the intent scales with.
pub(crate) fn tool_volume(cx: &Context, tool: &Shape) -> Result<ToolVolume, Refused> {
    Ok(ToolVolume::Of(bridge::volume(cx, tool, Precision::Exact)?))
}

/// The work of `work`.
pub(crate) fn run(ocx: &mut OpCx<'_>, work: &Work) -> Result<Made, Refused> {
    match work {
        Work::Prism(ask) => profile::prism(ocx, ask),
        Work::Revolve(ask) => profile::revolve(ocx, ask),
        Work::Sweep(ask) => profile::sweep(ocx, ask),
        Work::Loft(ask) => profile::loft(ocx, ask),
        Work::Primitive(ask) => profile::primitive(ocx, ask),
        Work::Fillet(ask) => blend::fillet(ocx, ask),
        Work::Chamfer(ask) => blend::chamfer(ocx, ask),
        Work::Hole(ask) => solids::hole(ocx, ask),
        Work::Helical(ask) => solids::helical(ocx, ask),
        Work::Shell(ask) => solids::shell(ocx, ask),
        Work::Thicken(ask) => solids::thicken(ocx, ask),
        Work::Draft(ask) => faces::draft(ocx, ask),
        Work::PushFace(ask) => faces::push_face(ocx, ask),
        Work::RemoveFaces(ask) => faces::remove_faces(ocx, ask),
        Work::SplitFaces(ask) => faces::split_faces(ocx, ask),
        Work::Trim(ask) => faces::trim(ocx, ask),
        Work::CopyFaces(ask) => faces::copy_faces(ocx, ask),
        Work::OffsetFaces(ask) => faces::offset_faces(ocx, ask),
        Work::Patch(ask) => faces::patch(ocx, ask),
        Work::ReplaceFaces(ask) => faces::replace_faces(ocx, ask),
        Work::Stitch(ask) => faces::stitch(ocx, ask),
        Work::SplitBody(ask) => copies::split_body(ocx, ask),
        Work::Pattern(ask) => copies::pattern(ocx, ask),
        Work::FeaturePattern(ask) => copies::feature_pattern(ocx, ask),
        Work::Mirror(ask) => copies::mirror(ocx, ask),
        Work::Move(ask) => copies::moved(ocx, ask),
        Work::Boolean(ask) => copies::boolean(ocx, ask),
        Work::TakeSolid(ask) => copies::take_solid(ocx, *ask),
        Work::FromMesh(ask) => copies::from_mesh(ocx, ask),
        Work::Recognise(ask) => copies::recognise(ocx, ask),
        Work::LandImport(ask) => copies::land_import(ocx, ask),
    }
}

/// What a body holds of a list of names: the refusal for names not found, filled with the names lost and the count
/// held. A list that names nothing is refused as naming nothing.
pub(crate) struct Lost {
    /// The names asked that are not on the body.
    pub(crate) lost: Vec<NameId>,
    /// How many named elements of the kind the body holds.
    pub(crate) held: u32,
}

impl Lost {
    /// What `shape` holds of `names` among its `element`s; `what` names the list in a refusal of an empty one.
    pub(crate) fn of(cx: &Context, shape: &Shape, element: Element, names: NamedList<'_>) -> Result<Lost, Refused> {
        if names.names.is_empty() {
            return Err(Refused::of(RefusalReason::NothingNamed { what: names.what }, "door/names"));
        }
        let held = bridge::names_held(cx, shape, element, names.names)?;
        Ok(Lost { lost: held.missing, held: held.held })
    }

    /// Whether every name asked is lost.
    pub(crate) fn all_of(&self, asked: usize) -> bool {
        asked > 0 && self.lost.len() >= asked
    }

    /// The refusal `refused` with the lost names filled in, for the reasons that carry them.
    pub(crate) fn fill(&self, refused: Refused) -> Refused {
        let reason = refused.reason();
        let lost = self.lost.clone();
        if let RefusalReason::EdgesNotFound { held, .. } = reason {
            refused.with_reason(RefusalReason::EdgesNotFound { lost, held })
        } else if let RefusalReason::FacesNotFound { held, .. } = reason {
            refused.with_reason(RefusalReason::FacesNotFound { lost, held })
        } else if let RefusalReason::PathEdgesLost { .. } = reason {
            refused.with_reason(RefusalReason::PathEdgesLost { lost })
        } else {
            refused
        }
    }

    /// The refusal of faces not found, every face asked being lost.
    pub(crate) fn faces_not_found(&self) -> Refused {
        Refused::of(RefusalReason::FacesNotFound { lost: self.lost.clone(), held: self.held }, "door/names")
    }

    /// The refusal of edges not found, every edge asked being lost.
    pub(crate) fn edges_not_found(&self) -> Refused {
        Refused::of(RefusalReason::EdgesNotFound { lost: self.lost.clone(), held: self.held }, "door/names")
    }
}

/// A list of names and what it names, for a refusal of an empty one.
#[derive(Clone, Copy)]
pub(crate) struct NamedList<'a> {
    /// The names.
    pub(crate) names: &'a [NameId],
    /// What they name.
    pub(crate) what: Named,
}

/// Faces of `shape` asked by name, checked: an empty list is refused, a list none of which is on the body is refused
/// with the names lost; the result of `work` has the lost names filled into its refusal.
pub(crate) fn on_faces<T>(
    cx: &Context,
    shape: &Shape,
    faces: &[NameId],
    work: impl FnOnce() -> Result<T, Refused>,
) -> Result<T, Refused> {
    let lost = Lost::of(cx, shape, Element::Face, NamedList { names: faces, what: Named::Faces })?;
    if lost.all_of(faces.len()) {
        return Err(lost.faces_not_found());
    }
    work().map_err(|refused| lost.fill(refused))
}

/// Edges of `shape` asked by name, checked as [`on_faces`] checks faces.
pub(crate) fn on_edges<T>(
    cx: &Context,
    shape: &Shape,
    edges: NamedList<'_>,
    work: impl FnOnce() -> Result<T, Refused>,
) -> Result<T, Refused> {
    let lost = Lost::of(cx, shape, Element::Edge, edges)?;
    if lost.all_of(edges.names.len()) {
        return Err(lost.edges_not_found());
    }
    work().map_err(|refused| lost.fill(refused))
}

/// THE BODY OF ANOTHER PART WHERE ITS PART STANDS IN THE ONE BUILT: the body moved by `carry`, its names kept so a face
/// of it is found by its name - the face a prism meets, the tool of a boolean; `None` for a body of the part built,
/// met where it is.
pub(super) fn carried(ocx: &OpCx<'_>, held: &Shape, carry: qymcad_math::Placement) -> Result<Option<Shape>, Refused> {
    if carry == qymcad_math::Placement::IDENTITY {
        return Ok(None);
    }
    Ok(Some(bridge::moved(ocx.cx, held, carry, bridge::MovedLabels::Kept)?))
}
