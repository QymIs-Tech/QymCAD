//! The behaviour of the paste requests ([`PasteOp`]): what the clipboard holds, put into the document.
//!
//! - Components: every clipped subtree put into an assembly through [`qymcad_doc::graft()`] in one step, every carried
//!   record under a fresh id; a copy stands beside its original, clear of other bodies
//!   ([`crate::DerivedFacts::free_place_beside`]), a cut where its original was seen, each taken into the frame of the
//!   assembly it goes into; a cut takes the originals out in the same step by the one delete policy (`crate::remove`).
//! - A sketch: made on its new seat by the sketch family's own create, then every item of the copied sketch put in
//!   under a fresh id, the copied frame read as the new sketch's frame (`sketch`).
//! - A node onto a face: the copied spec moved onto the face and its body, then created by the Part family's own
//!   create, so the paste is judged by the same check as the tool that made the original.
//! - Sketch geometry: the copied points, curves and the constraints among them under fresh ids, shifted from the
//!   base point they were copied at to the click; a cut takes the originals out of their sketch in the same step
//!   (`sketch`).

use qymcad_doc::{
    AnyId, ComponentRec, DocView, Edit, FaceCopyFeature, FeatureKind, Graft, Grafted, HoleFeature, HolePlace, Id,
    IdMap, Name, NameGiven, NodePlace, OffsetSurfaceFeature, OpName, Origin, PushFaceFeature, Refusal, RefusalPlace,
    RemoveFaceFeature, ThickenFeature, ThickenJoin, apart, graft, name_value,
};
use qymcad_math::{Box3, Placement};
use qymcad_phrase::{Arg, Phrase, key};

use crate::land::assembly_target;
use crate::naming::auto_name;
use crate::operation::{refused_first, said};
use crate::remove::{deletion, remove_all};
use crate::seen::seen_world;
use crate::{
    Applied, ApplyCtx, Cascade, CheckCtx, ClipHow, Cost, DerivedFacts, FaceRef, FeatureOp, NewFeature, OpEffect,
    OpIntent, Operation, PasteComponents, PasteFeature, PasteGeometry, PasteOp,
};

mod sketch;

pub(crate) use sketch::pasted_sketch;

impl Operation for PasteOp {
    fn name(&self, _view: &DocView<'_>) -> OpName {
        let phrase = match self {
            PasteOp::Components(paste) => match paste.how {
                ClipHow::Copy => Phrase::new(key!("op-paste-components")),
                ClipHow::Move => Phrase::new(key!("op-move-components")),
            }
            .with("count", Arg::count(paste.grafts.len())),
            PasteOp::SketchNode(_) => Phrase::new(key!("op-paste-sketch")),
            PasteOp::Feature(_) => Phrase::new(key!("op-paste-feature")),
            PasteOp::Geometry(PasteGeometry { clip, how, .. }) => match how {
                ClipHow::Copy => Phrase::new(key!("op-paste-geometry")),
                ClipHow::Move => Phrase::new(key!("op-move-geometry")),
            }
            .with("count", Arg::count(clip.entities.len())),
        };
        OpName::new(phrase)
    }

    fn effect(&self) -> OpEffect {
        match self {
            PasteOp::Components(_) | PasteOp::SketchNode(_) | PasteOp::Feature(_) | PasteOp::Geometry(_) => {
                OpEffect::Topology
            }
        }
    }

    fn cost(&self) -> Cost {
        match self {
            // Components and nodes are built by the kernel.
            PasteOp::Components(_) | PasteOp::Feature(_) => Cost::Heavy,
            // A sketch is solved, nothing is built until a node reads it.
            PasteOp::SketchNode(_) | PasteOp::Geometry(_) => Cost::Light,
        }
    }

    fn intent(&self) -> OpIntent {
        match self {
            PasteOp::Feature(paste) => match create_of(paste) {
                Some(create) => create.intent(),
                None => OpIntent::Structure,
            },
            PasteOp::Geometry(_) => OpIntent::Solves,
            PasteOp::Components(_) | PasteOp::SketchNode(_) => OpIntent::Structure,
        }
    }

    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal> {
        let view = &ctx.view;
        let view = *view;
        match self {
            PasteOp::Components(paste) => components_refusal(view, paste),
            PasteOp::SketchNode(paste) => sketch::sketch_refusal(ctx, paste),
            PasteOp::Feature(paste) => match create_of(paste) {
                Some(create) => create.refusal(ctx),
                None => Some(said(Phrase::new(key!("paste-feature-not-on-face")), RefusalPlace::Whole)),
            },
            PasteOp::Geometry(paste) => sketch::geometry_refusal(view, paste),
        }
    }

    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
        refused_first(self, edit, ctx)?;
        apply_paste(self, edit, ctx)
    }
}

/// Writes a paste. Called by [`crate::run`] after the check.
///
/// # Errors
///
/// The refusal of a door the paste writes through: the graft, the sketch family's create, the Part family's create, a
/// store of a sketch.
pub(crate) fn apply_paste(op: &PasteOp, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    match op {
        PasteOp::Components(paste) => paste_components(edit, paste, ctx.facts),
        PasteOp::SketchNode(paste) => sketch::paste_sketch(edit, paste, ctx),
        PasteOp::Feature(paste) => match create_of(paste) {
            Some(create) => create.apply(edit, ctx),
            None => Err(said(Phrase::new(key!("paste-feature-not-on-face")), RefusalPlace::Whole)),
        },
        PasteOp::Geometry(paste) => sketch::paste_geometry(edit, paste),
    }
}

/// Why components may not be pasted: the clipboard holds none, the assembly is gone or is a part, or a cut would be
/// pasted into what it takes out.
fn components_refusal(view: DocView<'_>, paste: &PasteComponents) -> Option<Refusal> {
    if paste.grafts.is_empty() {
        return Some(said(Phrase::new(key!("paste-components-none")), RefusalPlace::Whole));
    }
    if let Some(refusal) = assembly_target(view, paste.into) {
        return Some(refusal);
    }
    let inside = paste.grafts.iter().any(|clip| into_itself(view, paste, clip));
    (paste.how == ClipHow::Move && inside)
        .then(|| said(Phrase::new(key!("paste-cut-into-itself")), RefusalPlace::Record(AnyId::Component(paste.into))))
}

/// Pastes components: every copy grafted in and placed; for a cut, the originals taken out after all of them, in the
/// same step.
fn paste_components(
    edit: &mut Edit<'_>,
    paste: &PasteComponents,
    facts: &dyn DerivedFacts,
) -> Result<Applied, Refusal> {
    let mut applied = Applied::in_place();
    let mut originals = Vec::new();
    let mut placed = Vec::new();
    let mut carried = Vec::new();
    for clip in &paste.grafts {
        let into = beside_itself(edit.view().as_view(), paste, clip);
        let pasted = Pasted { clip, into, how: paste.how, from: paste.from };
        let copy = paste_one(edit, &pasted, facts, &mut placed)?;
        applied.made.push(AnyId::Component(copy.root));
        if paste.how == ClipHow::Move
            && let Some(original) = pasted.original(edit.view().as_view())
        {
            originals.push(AnyId::Component(original.id));
            carried.extend(names_moved(edit.view().as_view(), &copy.moved));
        }
    }
    if !originals.is_empty() {
        let doomed = deletion(edit.view().as_view(), &originals, Cascade::Alone);
        remove_all(edit, &doomed)?;
        applied.removed = doomed.into_iter().collect();
    }
    // one name names one value: the values of a part moved take theirs back once the originals are out
    for NameGiven { name, key } in carried {
        name_value(edit, key, name)?;
    }
    Ok(applied)
}

/// The names given to the values of the records `moved` took to new ids, each on the value of the copy.
fn names_moved(view: DocView<'_>, moved: &IdMap) -> Vec<NameGiven> {
    let given = view.names().given().iter();
    let on_copy = given.map(|one| NameGiven { name: one.name.clone(), key: one.key.moved(moved) });
    on_copy.filter(|one| view.names().key_of(&one.name) != Some(&one.key)).collect()
}

/// Whether the paste goes into the component `clip` copied or into one inside it.
fn into_itself(view: DocView<'_>, paste: &PasteComponents, clip: &Graft) -> bool {
    paste.from == Origin::ThisDocument && view.components().ancestry(paste.into).contains(&clip.root())
}

/// THE ASSEMBLY A COPY GOES INTO: the one the paste names, unless that is the original copied or stands inside it -
/// the copy then goes beside the original, into its parent, as a copy is pasted in pro-CAD programs. Reported
/// behaviour: a sub-assembly copied by Ctrl+C and pasted while still selected went inside itself.
fn beside_itself(view: DocView<'_>, paste: &PasteComponents, clip: &Graft) -> Id<ComponentRec> {
    let parent = view.component(clip.root()).and_then(|component| component.parent);
    match parent {
        Some(parent) if paste.how == ClipHow::Copy && into_itself(view, paste, clip) => parent,
        Some(_) | None => paste.into,
    }
}

/// One component of a paste: its subtree, the assembly it goes into, copied or cut, and the document it was read from.
#[derive(Clone, Copy)]
struct Pasted<'p> {
    clip: &'p Graft,
    into: Id<ComponentRec>,
    how: ClipHow,
    from: Origin,
}

impl Pasted<'_> {
    /// The component it was read from, where `view` is of its document and still holds it.
    fn original<'v>(&self, view: DocView<'v>) -> Option<&'v ComponentRec> {
        match self.from {
            Origin::ThisDocument => view.component(self.clip.root()),
            Origin::OtherDocument => None,
        }
    }
}

/// Grafts one component of a paste in, placed and named, and answers the copy. `placed` holds the world boxes of the
/// copies of the same paste placed before it, and takes this copy's box.
fn paste_one(
    edit: &mut Edit<'_>,
    pasted: &Pasted<'_>,
    facts: &dyn DerivedFacts,
    placed: &mut Vec<Box3>,
) -> Result<Grafted, Refusal> {
    let placement = pasted_place(edit.view().as_view(), facts, pasted, placed)?;
    let renamed = renamed(edit.view().as_view(), pasted);
    let copy = graft(edit, pasted.clip.clone(), pasted.into, pasted.from)?;
    if let Some(placement) = placement {
        edit.components().set_placement(copy.root, placement)?;
    }
    if let Some(name) = renamed {
        edit.components().set_name(copy.root, name)?;
    }
    Ok(copy)
}

/// The name a pasted copy takes where a component of the document goes by the one it was copied with - its original, or
/// one of its own in another document (a second "Part 1" would be told apart in the tree by nothing): a copy of a
/// component with a made name gets a made name of its own, by the one numbering rule; one with a typed name the typed
/// name numbered, "Housing (2)", as the released program named a copy; a cut keeps the name of what it moves. The copies of one paste are numbered one after another: each is named
/// against the draft that holds the copies before it.
fn renamed(view: DocView<'_>, pasted: &Pasted<'_>) -> Option<Name> {
    let name = pasted.clip.root_name()?;
    match (name, pasted.how) {
        (Name::Auto(made), ClipHow::Copy) => {
            let met = view.components().store().iter().any(|component| component.name == *name);
            met.then(|| auto_name(view, made.kind))
        }
        (Name::Given(text), ClipHow::Copy) => Some(Name::Given(apart::apart(text, &mut apart::taken(view)))),
        (Name::Auto(_) | Name::Given(_), ClipHow::Move) => None,
    }
}

/// Where a pasted top component stands in the assembly it goes into: a copy beside its original, clear of other
/// bodies and of the copies of the same paste placed before it (`placed`, which takes the copy's own box), a cut where
/// its original is seen; `None` when the original is no longer in the document, and the copy keeps the place the
/// clipboard read. Reported behaviour: two copies of one part pasted at once stood in one spot.
///
/// # Errors
///
/// The chain of parents of the original or of the target loops.
fn pasted_place(
    view: DocView<'_>,
    facts: &dyn DerivedFacts,
    pasted: &Pasted<'_>,
    placed: &mut Vec<Box3>,
) -> Result<Option<Placement>, Refusal> {
    let Some(original) = pasted.original(view).map(|component| component.id) else { return Ok(None) };
    let world = |id: Id<ComponentRec>| seen_world(view, facts, AnyId::Component(id));
    let was = world(original)?;
    let stands = match pasted.how {
        ClipHow::Copy => {
            let beside = facts.free_place_beside(original, placed);
            if let Some(own) = facts.part_box(original) {
                placed.push(own.placed(beside));
            }
            was.then(beside)
        }
        ClipHow::Move => was,
    };
    let frame = world(pasted.into)?;
    Ok(Some(stands.then(frame.inverse())))
}

/// The create of the node a pasted spec becomes on the face, when its kind stands on a face: a hole on a face, a face
/// pushed, a face thickened, faces removed, copied or offset. Its body becomes the face's body; the faces it read
/// become the one face.
fn create_of(paste: &PasteFeature) -> Option<FeatureOp> {
    let spec = onto_face(&paste.spec, &paste.onto)?;
    Some(FeatureOp::Create(Box::new(NewFeature { spec, part: paste.part, place: NodePlace::AtBar })))
}

/// The spec moved onto `onto`, for the kinds that stand on faces.
fn onto_face(spec: &FeatureKind, onto: &FaceRef) -> Option<FeatureKind> {
    let body = onto.body;
    let face = || onto.face.clone();
    let moved = match spec {
        FeatureKind::Hole(hole) => match &hole.place {
            HolePlace::Face { shift, .. } => FeatureKind::Hole(HoleFeature {
                source: body,
                place: HolePlace::Face { face: face(), shift: shift.clone() },
                ..hole.clone()
            }),
            HolePlace::SketchPoints { .. } => return None,
        },
        FeatureKind::PushFace(push) => {
            FeatureKind::PushFace(PushFaceFeature { source: body, face: face(), distance: push.distance.clone() })
        }
        FeatureKind::Thicken(thicken) => FeatureKind::Thicken(ThickenFeature {
            source: body,
            face: face(),
            thickness: thicken.thickness.clone(),
            join: match thicken.join {
                ThickenJoin::Alone => ThickenJoin::Alone,
                ThickenJoin::Into(_) => ThickenJoin::Into(body),
            },
        }),
        FeatureKind::RemoveFace(_) => FeatureKind::RemoveFace(RemoveFaceFeature { source: body, faces: face() }),
        FeatureKind::FaceCopy(_) => FeatureKind::FaceCopy(FaceCopyFeature { source: body, faces: face() }),
        FeatureKind::OffsetSurface(offset) => FeatureKind::OffsetSurface(OffsetSurfaceFeature {
            source: body,
            faces: face(),
            offset: offset.offset.clone(),
        }),
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => return None,
    };
    Some(moved)
}
