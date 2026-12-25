//! The splits by a plane: a body split into pieces of one part, and the faces of a body split with the body left
//! whole. The plane is a base plane, a datum plane or a planar face, shifted along its normal.

use qymcad_doc::{
    BodyRef, FeatureCode, FeatureField, FeatureKind, FeaturePlane, SplitBodyFeature, SplitFaceFeature, Value,
};
use qymcad_doc::{Refusal, RefusalCode};
use qymcad_kernel_port::{PieceCount, RefusalReason};
use qymcad_math::{Angle, Plane, Point3};
use qymcad_ops::OffsetBy;
use qymcad_phrase::{Key, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    Aim, BodiesOutcome, ContractPoint, Derived, Drives, FieldCase, FieldKey, FieldSpec, HandleKey, HandleKind,
    HandlePlace, HandleSpec, HitAnswer, IconId, Need, Outcome, Pick, Shown, Skip, SkipWhy, SlotKey, SlotSpec, Takes,
    TakesBefore, ToolRead, ToolSpec, ToolState, Wanted, WorkbenchId, usual,
};

use super::kit::{
    self, BLOCK, Basis, BlockSize, Dressed, Dressing, FieldDraft, Recipe, Size, SlotDraft, SpecBase, WIDER,
};
use super::{SPLIT_BODY, SPLIT_FACE};
use crate::common::{
    PartFault, builtin, flat_plane_hit, offset_from, plane_seen, plane_slot, plane_value, refused, tool_id,
};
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

/// THE PLANE A TOOL CUTS A BODY BY: the slot it is picked into, its shift along its normal and the arrow of the shift.
/// The splits and the recognition of a part of a mesh read it here.
pub(super) struct PlaneCut {
    plane: SlotKey,
    offset: FieldKey,
    arrow: HandleKey,
}

impl PlaneCut {
    pub(super) fn new() -> Result<PlaneCut, PartFault> {
        Ok(PlaneCut {
            plane: SlotKey::new("plane")?,
            offset: FieldKey::new("offset")?,
            arrow: HandleKey::new("offset-arrow")?,
        })
    }

    /// The slot of the plane.
    pub(super) fn slot(&self) -> &SlotKey {
        &self.plane
    }

    /// The field of the shift.
    pub(super) fn field(&self) -> &FieldKey {
        &self.offset
    }

    /// The slot as declared, asking `ask`, shown when `shown` says.
    pub(super) fn slot_spec(&self, ask: Key, shown: Shown) -> SlotSpec {
        SlotSpec {
            readout: builtin(key!("cmd-taken-plane")),
            shown,
            ..plane_slot(self.plane.clone(), ask, TakesBefore::FromSelection)
        }
    }

    /// The field of the shift, stored by a node of `kind`.
    pub(super) fn field_spec(&self, kind: FeatureCode, shown: Shown) -> FieldSpec {
        kit::field(FieldDraft {
            key: self.offset.clone(),
            caption: key!("f-offset"),
            kind,
            field: FeatureField::SplitOffset,
            default: SHIFT,
            at: self.plane.clone(),
            shown,
        })
    }

    /// The arrow of the shift.
    pub(super) fn arrow_spec(&self) -> HandleSpec {
        HandleSpec::of_command(&self.arrow, HandleKind::Arrow, Drives::Field(self.offset.clone()))
    }

    /// The shift typed.
    ///
    /// # Errors
    ///
    /// The field while it waits.
    pub(super) fn shift(&self, inputs: usual::Inputs<'_>) -> Result<Value, Wanted> {
        kit::value(inputs, &self.offset)
    }

    /// The plane the slot holds - a face with the place it stood at - and the body of the face when it is a face.
    ///
    /// # Errors
    ///
    /// The slot while it waits.
    pub(super) fn picked(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<SplitPlane, Wanted> {
        let wanted = || Wanted::Slot(self.plane.clone());
        let value = inputs.items(&self.plane).first().ok_or_else(wanted)?;
        let plane = plane_seen(value, read).ok_or_else(wanted)?;
        let body = match plane {
            FeaturePlane::Face(_) => Some(value.element_body().ok_or_else(wanted)?),
            FeaturePlane::World(_) | FeaturePlane::Datum(_) => None,
        };
        Ok(SplitPlane { plane, body })
    }

    /// Where the arrow stands, as the released command drew it (`cmd_arrow_ref`: the origin and the normal of the plane
    /// chosen): at the plane laid off its base by the shift, pointing the way a larger shift moves it - the face's
    /// outward normal, the positive axis across a base plane. `None` before a plane is held.
    pub(super) fn arrow_place(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<HandlePlace> {
        let laid = self.laid(state, read)?;
        Some(HandlePlace {
            item: qymcad_tool::HandleItem::Whole,
            rate: qymcad_tool::HandleRate::AsDragged,
            handle: self.arrow.clone(),
            at: laid.origin,
            dir: laid.normal,
        })
    }

    /// The plane the body is cut by, in the world: the plane chosen laid off its base by the shift, its normal the way
    /// a larger shift moves it. `None` before a plane is held.
    pub(super) fn laid(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<Plane> {
        let from = state.values(&self.plane).first().and_then(|value| offset_from(value, read))?;
        let by = OffsetBy {
            offset: usual::field_number(state, &self.offset, read).unwrap_or(0.0),
            shift: qymcad_math::Vec2::ZERO,
            tilt_x: Angle::ZERO,
            tilt_y: Angle::ZERO,
            turn: Angle::ZERO,
        };
        let laid = qymcad_ops::offset_plane(from, by);
        Some(Plane { origin: laid.frame.origin, normal: laid.away })
    }
}

/// A split by a plane.
struct Splitter {
    spec: ToolSpec,
    splits: Splits,
    cut: PlaneCut,
    body: SlotKey,
}

impl Splitter {
    fn new(bench: &WorkbenchId, splits: Splits) -> Result<Splitter, PartFault> {
        let cut = PlaneCut::new()?;
        let body = SlotKey::new("body")?;
        let base = match splits {
            Splits::Body => SpecBase {
                id: tool_id(bench, SPLIT_BODY)?,
                name: key!("feat-name-split-body"),
                icon: IconId::PartSplitBody,
                help: "part/13-split-body",
                node: FeatureCode::SplitBody,
                by: cut.slot().clone(),
            },
            Splits::Faces => SpecBase {
                id: tool_id(bench, SPLIT_FACE)?,
                name: key!("feat-name-split-face"),
                icon: IconId::PartSplitFace,
                help: "part/14-split-face",
                node: FeatureCode::SplitFace,
                by: cut.slot().clone(),
            },
        };
        let node = base.node;
        let ask = match splits {
            Splits::Body => key!("hint-cut-plane"),
            Splits::Faces => key!("hint-split-face-plane"),
        };
        let mut spec = kit::spec(base)?;
        spec.slots = vec![
            cut.slot_spec(ask, Shown::Always),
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
        spec.fields = vec![cut.field_spec(node, Shown::Always)];
        // the released split of a body drew the arrow of its offset, and a split of faces none (`face_arrow_key`)
        if splits == Splits::Body {
            spec.handles = vec![cut.arrow_spec()];
        }
        Ok(Splitter { spec, splits, cut, body })
    }
}

/// The body and the plane a split node stands on.
struct Seat<'a> {
    source: BodyRef,
    plane: &'a FeaturePlane,
}

/// The plane of a split, and the body of its face when it is a face.
pub(super) struct SplitPlane {
    /// The plane.
    pub(super) plane: FeaturePlane,
    /// The body of its face.
    pub(super) body: Option<BodyRef>,
}

impl Recipe for Splitter {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// The body is the one picked, else the body of the face the plane is taken from. The count of pieces is the
    /// operation's to fill from its trial of the split, so the request leaves it at its default; the pieces deleted
    /// from a split being edited are its node's ([`qymcad_doc::Node::dropped`]) and stay.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let plane = self.cut.picked(inputs, read)?;
        let source = match kit::body_in(inputs, &self.body) {
            Ok(body) => body,
            Err(wanted) => plane.body.ok_or(wanted)?,
        };
        let offset = self.cut.shift(inputs)?;
        if self.splits == Splits::Faces {
            return Ok(FeatureKind::SplitFace(SplitFaceFeature { source, plane: plane.plane, offset }));
        }
        Ok(FeatureKind::SplitBody(SplitBodyFeature {
            source,
            plane: plane.plane,
            offset,
            pieces: PieceCount::default(),
        }))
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
            crate::common::put(state, self.cut.slot(), value);
        }
        crate::common::put_body(state, &self.body, source);
    }

    /// A face that is not flat gives no plane to split by: it is refused in words at the click.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        flat_plane_hit(kit::fill_on_one_body(&self.spec, state, pick), self.cut.slot(), read)
    }

    /// The arrow of the offset of a split of a body ([`PlaneCut::arrow_place`]); none for a split of faces.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        if self.splits != Splits::Body {
            return Derived::default();
        }
        Derived { handles: self.cut.arrow_place(state, read).into_iter().collect(), ..Derived::default() }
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
        vec![FieldCase { field: recipe.cut.offset.clone(), typical: BELOW_TOP, outcome: outcome(BLOCK, BELOW_TOP) }];
    contract.reopened =
        vec![FieldCase { field: recipe.cut.offset.clone(), typical: REOPENED_BELOW_TOP, outcome: changed }];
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
