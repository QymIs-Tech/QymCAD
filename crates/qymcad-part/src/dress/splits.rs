//! The splits by a plane: a body split into pieces of one part, and the faces of a body split with the body left
//! whole. The plane is a base plane, a datum plane or a planar face, shifted along its normal.

use qymcad_doc::{
    BodyRef, FeatureCode, FeatureField, FeatureKind, FeaturePlane, SplitBodyFeature, SplitFaceFeature, Value,
};
use qymcad_doc::{Refusal, RefusalCode};
use qymcad_kernel_port::{PieceCount, RefusalReason};
use qymcad_math::Angle;
use qymcad_math::Point3;
use qymcad_ops::OffsetBy;
use qymcad_phrase::key;
use qymcad_pick::WantKind;
use qymcad_tool::{
    Aim, BodiesOutcome, ContractPoint, Derived, Drives, Editing, FieldCase, FieldKey, HandleKey, HandleKind,
    HandlePlace, HandleSpec, HitAnswer, IconId, Need, Outcome, Pick, Shown, Skip, SkipWhy, SlotKey, Takes, ToolRead,
    ToolSpec, ToolState, Wanted, WorkbenchId, usual,
};

use super::kit::{
    self, BLOCK, Basis, BlockSize, Dressed, Dressing, FieldDraft, Recipe, Size, SlotDraft, SpecBase, WIDER,
};
use super::{SPLIT_BODY, SPLIT_FACE};
use crate::common::{PartFault, flat_plane_hit, offset_from, plane_seen, plane_value, refused, tool_id};
use qymcad_tool::FrameHooks;

/// The shift of the plane on a fresh take: on the plane itself.
const SHIFT: f64 = 0.0;
/// The shift the contracts type: 5 below the top face of the block, along its normal.
const BELOW_TOP: f64 = -5.0;
/// The shift the contracts type into a split reopened: 3 below the top face.
const REOPENED_BELOW_TOP: f64 = -3.0;
/// The pieces a split of a block by one plane leaves, as the kernel counts them.
const TWO_PIECES: u32 = 2;

/// Which split a tool makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Splits {
    /// The body into pieces.
    Body,
    /// The faces of the body.
    Faces,
}

/// A split by a plane.
struct Splitter {
    spec: ToolSpec,
    splits: Splits,
    plane: SlotKey,
    body: SlotKey,
    offset: FieldKey,
    arrow: HandleKey,
}

impl Splitter {
    fn new(bench: &WorkbenchId, splits: Splits) -> Result<Splitter, PartFault> {
        let plane = SlotKey::new("plane")?;
        let body = SlotKey::new("body")?;
        let offset = FieldKey::new("offset")?;
        let base = match splits {
            Splits::Body => SpecBase {
                id: tool_id(bench, SPLIT_BODY)?,
                name: key!("feat-name-split-body"),
                icon: IconId::PartSplitBody,
                help: "part/13-split-body",
                node: FeatureCode::SplitBody,
                by: plane.clone(),
            },
            Splits::Faces => SpecBase {
                id: tool_id(bench, SPLIT_FACE)?,
                name: key!("feat-name-split-face"),
                icon: IconId::PartSplitFace,
                help: "part/14-split-face",
                node: FeatureCode::SplitFace,
                by: plane.clone(),
            },
        };
        let node = base.node;
        let ask = match splits {
            Splits::Body => key!("hint-cut-plane"),
            Splits::Faces => key!("hint-split-face-plane"),
        };
        let mut spec = kit::spec(base)?;
        spec.slots = vec![
            kit::slot(SlotDraft {
                key: plane.clone(),
                ask,
                readout: key!("cmd-taken-plane"),
                kinds: vec![WantKind::Plane, WantKind::Face],
                takes: Takes::One,
                need: Need::Required,
                shown: Shown::Always,
            }),
            kit::slot(SlotDraft {
                key: body.clone(),
                ask: key!("msg-pick-part-first"),
                readout: key!("opt-selected-n"),
                kinds: vec![WantKind::Body],
                takes: Takes::One,
                need: Need::Optional,
                shown: Shown::Always,
            }),
        ];
        spec.fields = vec![kit::field(FieldDraft {
            key: offset.clone(),
            caption: key!("f-offset"),
            kind: node,
            field: FeatureField::SplitOffset,
            default: SHIFT,
            at: plane.clone(),
            shown: Shown::Always,
        })];
        let arrow = HandleKey::new("offset-arrow")?;
        // the released split of a body drew the arrow of its offset, and a split of faces none (`face_arrow_key`)
        if splits == Splits::Body {
            spec.handles = vec![HandleSpec::of_command(&arrow, HandleKind::Arrow, Drives::Field(offset.clone()))];
        }
        Ok(Splitter { spec, splits, plane, body, offset, arrow })
    }

    /// The plane the slot holds - a face with the place it stood at - and the body of the face when it is a face.
    fn split_plane(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<SplitPlane, Wanted> {
        let wanted = || Wanted::Slot(self.plane.clone());
        let value = inputs.items(&self.plane).first().ok_or_else(wanted)?;
        let plane = plane_seen(value, read).ok_or_else(wanted)?;
        let body = match plane {
            FeaturePlane::Face(_) => Some(kit::element_body(value).ok_or_else(wanted)?),
            FeaturePlane::World(_) | FeaturePlane::Datum(_) => None,
        };
        Ok(SplitPlane { plane, body })
    }
}

/// The body and the plane a split node stands on.
struct Seat<'a> {
    source: BodyRef,
    plane: &'a FeaturePlane,
}

/// The plane of a split, and the body of its face when it is a face.
struct SplitPlane {
    plane: FeaturePlane,
    body: Option<BodyRef>,
}

impl Recipe for Splitter {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// The body is the one picked, else the body of the face the plane is taken from. The count of pieces is the
    /// operation's to fill from its trial of the split, so the request leaves it at its default; a split being edited
    /// keeps the pieces deleted from it.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let plane = self.split_plane(inputs, read)?;
        let source = match kit::body_in(inputs, &self.body) {
            Ok(body) => body,
            Err(wanted) => plane.body.ok_or(wanted)?,
        };
        let offset: Value = kit::value(inputs, &self.offset)?;
        if self.splits == Splits::Faces {
            return Ok(FeatureKind::SplitFace(SplitFaceFeature { source, plane: plane.plane, offset }));
        }
        let mut split =
            SplitBodyFeature { source, plane: plane.plane, offset, pieces: PieceCount::default(), dropped: Vec::new() };
        if let Editing::Node(node) = inputs.editing()
            && let Some(node) = read.doc.node(node)
            && let FeatureKind::SplitBody(was) = &node.kind
        {
            split.dropped.clone_from(&was.dropped);
        }
        Ok(FeatureKind::SplitBody(split))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let seat = if let FeatureKind::SplitBody(split) = kind {
            Seat { source: split.source, plane: &split.plane }
        } else if let FeatureKind::SplitFace(split) = kind {
            Seat { source: split.source, plane: &split.plane }
        } else {
            return;
        };
        let source = seat.source;
        if let Some(value) = plane_value(seat.plane, || Some(source)) {
            crate::common::put(state, &self.plane, value);
        }
        crate::common::put_body(state, &self.body, source);
    }

    /// A face that is not flat gives no plane to split by: it is refused in words at the click.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        flat_plane_hit(kit::fill_on_one_body(&self.spec, state, pick), &self.plane, read)
    }

    /// The arrow of the offset of a split of a body, as the released command drew it (`cmd_arrow_ref`: the origin and
    /// the normal of the plane chosen): at the plane laid off its base by the offset, pointing the way a larger
    /// offset moves it - the face's outward normal, the positive axis across a base plane. None before a plane is
    /// held, and none for a split of faces.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        if self.splits != Splits::Body {
            return Derived::default();
        }
        let Some(from) = state.values(&self.plane).first().and_then(|value| offset_from(value, read)) else {
            return Derived::default();
        };
        let offset = usual::field_number(state, &self.offset, read).unwrap_or(0.0);
        let by = OffsetBy { offset, tilt_x: Angle::ZERO, tilt_y: Angle::ZERO, turn: Angle::ZERO };
        let laid = qymcad_ops::offset_plane(from, by);
        let place = HandlePlace {
            item: qymcad_tool::HandleItem::Whole,
            rate: qymcad_tool::HandleRate::AsDragged,
            handle: self.arrow.clone(),
            at: laid.frame.origin,
            dir: laid.away,
        };
        Derived { handles: vec![place], ..Derived::default() }
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Splitter {
    /// A plane crossing no face of the body is refused in the words of the released command, not the kernel's: the
    /// split of a body said "This plane does not cut the body" (`apply_split_cmd`), the split of faces "This plane does
    /// not divide the faces" (`apply_split_face_cmd`).
    fn restate(&self, refusal: &Refusal) -> Option<Refusal> {
        let RefusalCode::Kernel(kernel) = &refusal.cause else { return None };
        let words = match self.splits {
            Splits::Body => key!("msg-plane-cuts-nothing"),
            Splits::Faces => key!("msg-plane-splits-nothing"),
        };
        (kernel.reason == RefusalReason::PlaneCrossesNoFace).then(|| refused(words, refusal.at.clone()))
    }
}

/// The block of `size` cut across `depth` below its top: two pieces, together the block, the larger the deeper one.
fn cut(size: BlockSize, depth: f64) -> Outcome {
    let volume = size.width * size.depth * size.height;
    let upper = size.width * size.depth * depth;
    Outcome::Bodies(BodiesOutcome { count: TWO_PIECES, volume, largest: upper.max(volume - upper) })
}

/// The block of `size` with its four sides each split in two: one body, 6 faces become 10, 12 edges 20.
fn split_sides(size: BlockSize) -> Outcome {
    kit::in_block(Size { volume: size.width * size.depth * size.height, faces: 10, edges: 20 }, size)
}

/// The top face of the block, where the contracts click.
const TOP: Point3 = BLOCK.top();

/// A split and its contract: the plane taken from the top face of the block, 5 below it.
fn split(bench: &WorkbenchId, splits: Splits) -> Result<Dressing, PartFault> {
    let recipe = Splitter::new(bench, splits)?;
    let wide = BlockSize { width: WIDER, ..BLOCK };
    let outcome = |size, below: f64| match splits {
        Splits::Body => cut(size, -below),
        Splits::Faces => split_sides(size),
    };
    let changed = outcome(BLOCK, REOPENED_BELOW_TOP);
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Face(TOP)],
        result: outcome(BLOCK, BELOW_TOP),
        wider: outcome(wide, BELOW_TOP),
        followed: kit::followed(&changed),
        node: match splits {
            Splits::Body => FeatureCode::SplitBody,
            Splits::Faces => FeatureCode::SplitFace,
        },
        undo: key!("f-operation"),
    })?;
    contract.typical =
        vec![FieldCase { field: recipe.offset.clone(), typical: BELOW_TOP, outcome: outcome(BLOCK, BELOW_TOP) }];
    contract.reopened = vec![FieldCase { field: recipe.offset.clone(), typical: REOPENED_BELOW_TOP, outcome: changed }];
    // the top taken at the offset 0 lies on the block and cuts nothing: the released command said so at the click
    // (`take_plane`: "The plane is picked but does not cut the body"), and so does this one until the offset is typed
    contract.skips.push(Skip { point: ContractPoint::Picks, why: SkipWhy::RefusedUntilValue });
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

/// Split body and its contract.
pub(super) fn split_body(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    split(bench, Splits::Body)
}

/// Split face and its contract.
pub(super) fn split_face(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    split(bench, Splits::Faces)
}
