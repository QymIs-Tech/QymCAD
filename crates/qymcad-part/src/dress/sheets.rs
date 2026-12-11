//! The tools of faces as surfaces: copy faces out, offset them, replace faces by a sheet, span a patch over edges,
//! stitch sheets, trim a sheet by a body.

use std::f64::consts::PI;

use qymcad_doc::{
    Cardinality, FaceCopyFeature, FeatureCode, FeatureField, FeatureKind, ItemRef, OffsetSurfaceFeature, PatchFeature,
    PatchMeeting, Refusal, RefusalCode, RefusalPlace, StitchFeature, SurfaceReplaceFeature, TopoKind, TopoRef,
    TrimFeature,
};
use qymcad_kernel_port::{BodyKind, RefusalReason};
use qymcad_math::{Box3, Point3, tol};
use qymcad_ops::BodyMade;
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_pick::WantKind;
use qymcad_select::Picked;
use qymcad_tool::{
    Aim, BodiesOutcome, ChoiceKey, Condition, ContractPoint, DraftRefusal, FieldCase, FieldKey, HitAnswer, IconId,
    InputRef, ModeCase, ModeIs, ModeKey, ModeOutcome, Need, Outcome, Pick, SequenceCase, SequenceOutcome, SheetOutcome,
    Shown, Skip, SkipWhy, SlotFill, SlotHeld, SlotKey, SlotPut, SlotSpec, SlotValue, SpacePoint, Takes, ToolRead,
    ToolSpec, ToolState, Wanted, WorkbenchId, usual,
};

use super::kit::{self, BLOCK, Basis, Dressed, Dressing, FieldDraft, MANY, Recipe, SlotDraft, SpecBase, WIDER};
use super::{FACE_COPY, OFFSET_SURFACE, PATCH, STITCH, SURFACE_REPLACE, TRIM};
use crate::common::{PartFault, tool_id};
use qymcad_tool::FrameHooks;
use qymcad_tool::kit::builtin;

/// How far an offset surface stands off its faces on a fresh take, mm.
const OFFSET: f64 = 5.0;
/// The widest gap a stitch sews shut on a fresh take, mm.
const STITCH_GAP: f64 = 0.01;
/// The offset the contracts type into an offset surface reopened, mm.
const OFFSET_REOPENED: f64 = 8.0;
/// The gap the contracts type into a stitch reopened: the sheets of the fixture meet edge to edge, so a wider gap
/// sews them the same.
const STITCH_REOPENED: f64 = 0.02;

/// The top face of the block, where the contracts click.
const TOP: Point3 = BLOCK.top();

/// A slot of the tools of this file.
struct Taking {
    key: SlotKey,
    ask: Key,
    readout: Key,
    kinds: Vec<WantKind>,
    takes: Takes,
}

/// A required slot shown always.
fn taking(slot: Taking) -> SlotSpec {
    kit::slot(SlotDraft {
        key: slot.key,
        ask: slot.ask,
        readout: slot.readout,
        kinds: slot.kinds,
        takes: slot.takes,
        need: Need::Required,
        shown: Shown::Always,
    })
}

/// What a tool of faces of one body is, as data.
#[derive(Clone, Copy)]
struct FacesDraft {
    code: &'static str,
    name: Key,
    icon: IconId,
    help: &'static str,
    node: FeatureCode,
    ask: Key,
}

/// The spec of a tool of faces of one body, and its slot.
fn faces_tool(bench: &WorkbenchId, draft: FacesDraft) -> Result<FacesSpec, PartFault> {
    let faces = SlotKey::new("faces")?;
    let mut spec = kit::spec(SpecBase {
        id: tool_id(bench, draft.code)?,
        name: draft.name,
        icon: draft.icon,
        help: draft.help,
        node: draft.node,
        by: faces.clone(),
    })?;
    spec.slots = vec![taking(Taking {
        key: faces.clone(),
        ask: draft.ask,
        readout: key!("cmd-taken-faces"),
        kinds: vec![WantKind::Face],
        takes: MANY,
    })];
    Ok(FacesSpec { spec, faces })
}

/// The spec of a tool of faces and its slot.
struct FacesSpec {
    spec: ToolSpec,
    faces: SlotKey,
}

/// Face copy: faces of a body copied out as a sheet of their own; the body stays whole.
struct FaceCopy {
    base: FacesSpec,
}

impl Recipe for FaceCopy {
    fn spec(&self) -> &ToolSpec {
        &self.base.spec
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let faces = kit::on_body(inputs, &self.base.faces, TopoKind::Face, read)?;
        Ok(FeatureKind::FaceCopy(FaceCopyFeature { source: faces.source, faces: TopoRef::picks(faces.picks) }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::FaceCopy(copy) = kind else { return };
        crate::common::put_ref(state, &self.base.faces, copy.source, &copy.faces, TopoKind::Face);
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        kit::fill_on_one_body(&self.base.spec, state, pick)
    }
}

/// Offset surface: faces copied out as a sheet moved along their normals; zero is a copy in place, below it goes in.
struct OffsetSurface {
    base: FacesSpec,
    distance: FieldKey,
}

impl Recipe for OffsetSurface {
    fn spec(&self) -> &ToolSpec {
        &self.base.spec
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let faces = kit::on_body(inputs, &self.base.faces, TopoKind::Face, read)?;
        Ok(FeatureKind::OffsetSurface(OffsetSurfaceFeature {
            source: faces.source,
            faces: TopoRef::picks(faces.picks),
            offset: kit::value(inputs, &self.distance)?,
        }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::OffsetSurface(offset) = kind else { return };
        crate::common::put_ref(state, &self.base.faces, offset.source, &offset.faces, TopoKind::Face);
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        kit::fill_on_one_body(&self.base.spec, state, pick)
    }
}

/// Replace face: faces of a body, then the sheet put in their place. A pick on another body than the faces picked is
/// the sheet.
struct SurfaceReplace {
    spec: ToolSpec,
    faces: SlotKey,
    surface: SlotKey,
}

impl SurfaceReplace {
    fn new(bench: &WorkbenchId) -> Result<SurfaceReplace, PartFault> {
        let faces = SlotKey::new("faces")?;
        let surface = SlotKey::new("surface")?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, SURFACE_REPLACE)?,
            name: key!("feat-name-surface-replace"),
            icon: IconId::PartSurfaceReplace,
            help: "part/21-surface-replace",
            node: FeatureCode::SurfaceReplace,
            by: faces.clone(),
        })?;
        spec.slots = vec![
            taking(Taking {
                key: faces.clone(),
                ask: key!("hint-surface-replace"),
                readout: key!("cmd-taken-faces"),
                kinds: vec![WantKind::Face],
                takes: MANY,
            }),
            // the surface is asked once a face is taken, a sheet lying on the face taken before the face: the
            // released replacement put the sheets first under the pointer then (`sheets_come_first`), and its two
            // clicks on the top of the block took the top face and the sheet copied from it
            SlotSpec {
                shown: Shown::When(Condition::Filled(faces.clone())),
                ..taking(Taking {
                    key: surface.clone(),
                    ask: key!("hint-surface-replace-pick"),
                    readout: key!("cmd-taken-sheets"),
                    kinds: vec![WantKind::Body, WantKind::SheetFirst],
                    takes: Takes::One,
                })
            },
        ];
        Ok(SurfaceReplace { spec, faces, surface })
    }
}

impl Recipe for SurfaceReplace {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let faces = kit::on_body(inputs, &self.faces, TopoKind::Face, read)?;
        Ok(FeatureKind::SurfaceReplace(SurfaceReplaceFeature {
            source: faces.source,
            faces: TopoRef::picks(faces.picks),
            surface: kit::body_in(inputs, &self.surface)?,
        }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::SurfaceReplace(replace) = kind else { return };
        crate::common::put_ref(state, &self.faces, replace.source, &replace.faces, TopoKind::Face);
        crate::common::put_body(state, &self.surface, replace.surface);
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        let held = state.values(&self.faces).iter().find_map(SlotValue::element_body);
        if let Some(body) = kit::pick_body(pick)
            && held.is_some_and(|faces| faces != body)
        {
            let value = SlotValue::Item(Picked::whole(ItemRef::Body(body)));
            return HitAnswer::Fill(SlotPut { slot: self.surface.clone(), value });
        }
        kit::fill_on_one_body(&self.spec, state, pick)
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for SurfaceReplace {
    /// A sheet that leaves edges of the opening free is refused in the released words (`apply_surface_replace_cmd`:
    /// `sheet_closes`, `error-surface-does-not-close` with the count of the free edges).
    fn restate(&self, refusal: &Refusal) -> Option<Refusal> {
        let RefusalCode::Kernel(kernel) = &refusal.cause else { return None };
        let RefusalReason::SurfaceDoesNotClose { free } = kernel.reason else { return None };
        let phrase = Phrase::new(key!("error-surface-does-not-close")).with("n", Arg::count(free));
        Some(Refusal::said(phrase, refusal.at.clone()))
    }
}

/// Patch: a surface spanned over a chain of edges closing a boundary, meeting the faces beside them in position or
/// tangent.
struct Patch {
    spec: ToolSpec,
    edges: SlotKey,
    meeting: ModeKey,
    touching: ChoiceKey,
    tangent: ChoiceKey,
}

impl Patch {
    fn new(bench: &WorkbenchId) -> Result<Patch, PartFault> {
        let edges = SlotKey::new("edges")?;
        let meeting = ModeKey::new("meeting")?;
        let touching = ChoiceKey::new("touching")?;
        let tangent = ChoiceKey::new("tangent")?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, PATCH)?,
            name: key!("feat-name-patch"),
            icon: IconId::PartPatch,
            help: "part/22-patch",
            node: FeatureCode::Patch,
            by: edges.clone(),
        })?;
        spec.modes = vec![kit::modes(
            &meeting,
            &touching,
            vec![
                kit::choice(&touching, builtin(key!("cmd-patch-flat"))),
                kit::choice(&tangent, builtin(key!("cmd-patch-tangent"))),
            ],
        )];
        spec.slots = vec![taking(Taking {
            key: edges.clone(),
            ask: key!("hint-patch"),
            readout: key!("cmd-taken-edges"),
            // a face clicked stands for its edges (the patch of an opening by the face around it), a pick the
            // released patch did not offer; a node laid so reopens with the face
            kinds: vec![WantKind::Edge, WantKind::Face],
            takes: MANY,
        })];
        Ok(Patch { spec, edges, meeting, touching, tangent })
    }
}

impl Recipe for Patch {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// Edges picked that do not close a boundary are refused in the released words (`patch_boundary`,
    /// `msg-patch-needs-edges`): a ring closes on itself, and every end of an open edge meets exactly one other end.
    /// An edge picked past the loop leaves an end that meets nothing, and no surface spans it. Faces picked, or an edge
    /// not built yet, are left to the operation.
    fn check(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Option<DraftRefusal> {
        let held = inputs.items(&self.edges);
        let source = held.iter().find_map(SlotValue::element_body)?;
        if !kit::picks_of(held, TopoKind::Face, source, read).is_empty() {
            return None;
        }
        let picks = kit::picks_of(held, TopoKind::Edge, source, read);
        let mut ends = Vec::new();
        for pick in picks {
            let edge = read.facts.edge_facts(source, &TopoRef::one(pick))?.edge;
            if edge.start.distance(edge.end) > tol::WELD.mm {
                ends.extend([edge.start, edge.end]);
            }
        }
        let meets = |at: Point3| ends.iter().filter(|other| other.distance(at) <= tol::WELD.mm).count();
        if ends.iter().all(|end| meets(*end) == 2) {
            return None;
        }
        let refusal = crate::common::refused(key!("msg-patch-needs-edges"), RefusalPlace::Whole);
        Some(DraftRefusal { refusal, at: InputRef::Slot(self.edges.clone()) })
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let edges = kit::edges_or_faces(inputs, &self.edges, read)?;
        let meeting = if kit::chosen(inputs, &self.meeting, &self.tangent) {
            PatchMeeting::Tangent
        } else {
            PatchMeeting::Touching
        };
        Ok(FeatureKind::Patch(PatchFeature {
            source: edges.source,
            edges: TopoRef { query: edges.query, expect: Cardinality::AtLeastOne },
            meeting,
        }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::Patch(patch) = kind else { return };
        kit::put_edges_or_faces(state, &self.edges, patch.source, &patch.edges.query);
        let choice = match patch.meeting {
            PatchMeeting::Touching => &self.touching,
            PatchMeeting::Tangent => &self.tangent,
        };
        kit::set_mode(state, &self.meeting, choice);
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        kit::fill_on_one_body(&self.spec, state, pick)
    }
}

/// Stitch: sheets clicked in turn (a click again takes one out) sewn into one surface, a solid when they close.
struct Stitch {
    spec: ToolSpec,
    sheets: SlotKey,
    gap: FieldKey,
}

impl Stitch {
    fn new(bench: &WorkbenchId) -> Result<Stitch, PartFault> {
        let sheets = SlotKey::new("sheets")?;
        let gap = FieldKey::new("tolerance")?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, STITCH)?,
            name: key!("feat-name-stitch"),
            icon: IconId::PartStitch,
            help: "part/23-stitch",
            node: FeatureCode::Stitch,
            by: sheets.clone(),
        })?;
        spec.slots = vec![taking(Taking {
            key: sheets.clone(),
            ask: key!("hint-stitch"),
            readout: key!("cmd-taken-sheets"),
            // a sheet lying on a face of the part is taken before the face, as the released stitch took it
            kinds: vec![WantKind::Body, WantKind::SheetFirst],
            takes: MANY,
        })];
        spec.fields = vec![kit::field(FieldDraft {
            key: gap.clone(),
            caption: key!("f-stitch-tol"),
            kind: FeatureCode::Stitch,
            field: FeatureField::StitchTolerance,
            default: STITCH_GAP,
            at: sheets.clone(),
            shown: Shown::Always,
        })];
        Ok(Stitch { spec, sheets, gap })
    }
}

impl Recipe for Stitch {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// It works on sheets: taken in a part with no body too, as the released one opened.
    fn without_body(&self) -> Option<Key> {
        None
    }

    /// Two sheets at least, or the tool waits for the next one, as the released stitch waited (`stitch_parts.len() >= 2`):
    /// one sheet taken was refused at once ("needs two sheets") while the person was still picking.
    fn build(&self, inputs: usual::Inputs<'_>, _read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let sheets: Vec<_> = inputs.items(&self.sheets).iter().filter_map(SlotValue::body).collect();
        if sheets.len() < 2 {
            return Err(Wanted::Slot(self.sheets.clone()));
        }
        Ok(FeatureKind::Stitch(StitchFeature { sheets, tolerance: kit::value(inputs, &self.gap)? }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::Stitch(stitch) = kind else { return };
        for sheet in &stitch.sheets {
            crate::common::put_body(state, &self.sheets, *sheet);
        }
    }

    /// A body that is no sheet - a solid, a bare mesh - is refused in words: stitching joins surfaces. A body not built
    /// yet is taken, and the operation's check judges it.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let made = kit::pick_body(pick).and_then(|body| read.facts.body_facts(body)).map(|facts| facts.made);
        if made.is_some_and(|made| made != BodyMade::Exact(BodyKind::Sheet)) {
            return HitAnswer::Refuse(crate::common::refused(key!("msg-stitch-only-sheets"), RefusalPlace::Whole));
        }
        usual::fill_by_wants(&self.spec, state, pick)
    }
}

/// Trim surface: the sheet clicked where its piece is kept, then the body that cuts it.
struct Trim {
    spec: ToolSpec,
    sheet: SlotKey,
    cutter: SlotKey,
}

impl Trim {
    fn new(bench: &WorkbenchId) -> Result<Trim, PartFault> {
        let sheet = SlotKey::new("sheet")?;
        let cutter = SlotKey::new("tool")?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, TRIM)?,
            name: key!("feat-name-trim"),
            icon: IconId::PartTrimSurface,
            help: "part/24-trim",
            node: FeatureCode::Trim,
            by: sheet.clone(),
        })?;
        let mut sheet_slot = taking(Taking {
            key: sheet.clone(),
            ask: key!("hint-trim"),
            readout: key!("cmd-taken-sheets"),
            // the sheet lying on a face of the part is taken before the face, as the released trim's first click took it
            kinds: vec![WantKind::Face, WantKind::SheetFirst],
            takes: Takes::One,
        });
        sheet_slot.before = qymcad_tool::TakesBefore::Never;
        spec.slots = vec![
            sheet_slot,
            taking(Taking {
                key: cutter.clone(),
                ask: key!("hint-trim-tool"),
                readout: key!("opt-selected-n"),
                // sheets stay first under the pointer while the tool is picked, so the sheet held lying on a face of
                // the part is what a click on it takes, as the released trim put sheets first throughout
                // (`sheets_come_first`); the slot stays open to the pointer once the tool is held, the hook keeping
                // one tool (`hit`)
                kinds: vec![WantKind::Body, WantKind::SheetFirst],
                takes: MANY,
            }),
        ];
        Ok(Trim { spec, sheet, cutter })
    }
}

impl Recipe for Trim {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// It works on sheets: taken in a part with no body too, as the released one opened.
    fn without_body(&self) -> Option<Key> {
        None
    }

    fn build(&self, inputs: usual::Inputs<'_>, _read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let kept = inputs.items(&self.sheet).iter().find_map(|value| match value {
            SlotValue::Space(point) => point.on.map(|on| SheetKept { at: point.at, on }),
            SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Sheet(_) => None,
        });
        let kept = kept.ok_or_else(|| Wanted::Slot(self.sheet.clone()))?;
        let sheet = SlotValue::Item(kept.on).body().ok_or_else(|| Wanted::Slot(self.sheet.clone()))?;
        Ok(FeatureKind::Trim(TrimFeature { sheet, tool: kit::body_in(inputs, &self.cutter)?, keep: kept.at }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::Trim(trim) = kind else { return };
        let on = Picked::whole(ItemRef::Body(trim.sheet));
        crate::common::put(
            state,
            &self.sheet,
            SlotValue::Space(SpacePoint { at: trim.keep, on: Some(on), frame: None }),
        );
        crate::common::put_body(state, &self.cutter, trim.tool);
    }

    /// As the released trim took its clicks (`click_on_body`): a sheet clicked while none is held is the sheet, held
    /// with the point clicked on it (the piece kept is the one nearest it); the sheet held clicked again lets it go,
    /// the tool kept, to start afresh; any other body clicked - a solid before the sheet too - is the tool that cuts,
    /// and the tool clicked again is let go. A body not built yet is taken as a sheet while none is held.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let Some(body) = kit::pick_body(pick) else { return usual::fill_by_wants(&self.spec, state, pick) };
        let kept = state.values(&self.sheet).iter().find_map(SlotValue::element_body);
        let made = read.facts.body_facts(body).map(|facts| facts.made);
        let sheet = made.is_none_or(|made| made == BodyMade::Exact(BodyKind::Sheet));
        if kept.is_none()
            && sheet
            && let qymcad_pick::Hit::Face { item: _, face, at } = pick.on
        {
            let value = SlotValue::Space(SpacePoint { at, on: Some(Picked::element(face)), frame: None });
            return HitAnswer::Fill(SlotPut { slot: self.sheet.clone(), value });
        }
        if kept == Some(body) {
            let mut next = state.clone();
            next.slots.remove(&self.sheet);
            return HitAnswer::Replace(Box::new(next));
        }
        let tool = SlotValue::Item(Picked::whole(ItemRef::Body(body)));
        let again = state.values(&self.cutter).contains(&tool);
        let mut next = state.clone();
        next.slots.insert(self.cutter.clone(), SlotFill::of(if again { Vec::new() } else { vec![tool] }));
        HitAnswer::Replace(Box::new(next))
    }
}

/// The point a trim keeps, and the sheet it lies on.
struct SheetKept {
    at: Point3,
    on: Picked,
}

/// The block and a sheet beside it: what face copy, stitch and replace face leave of the fixtures.
fn block_and_sheet(width: f64) -> Outcome {
    let volume = width * BLOCK.depth * BLOCK.height;
    Outcome::Bodies(BodiesOutcome { count: 2, volume, largest: volume })
}

/// The top of a block of `width` by 30, lifted by `offset`.
#[derive(Clone, Copy, Debug)]
struct Lifted {
    width: f64,
    offset: f64,
}

/// The top of the block, lifted.
fn top_lifted(top: Lifted) -> Outcome {
    let Lifted { width, offset } = top;
    let z = BLOCK.height + offset;
    let bounds = Box3::of_points([Point3 { x: 0.0, y: 0.0, z }, Point3 { x: width, y: BLOCK.depth, z }]);
    Outcome::Sheet(SheetOutcome { area: width * BLOCK.depth, bounds })
}

/// The block of `width` with its hole of 20 across right through, and a disc of surface over the hole: the disc holds
/// no volume.
fn patched(width: f64) -> Outcome {
    let volume = width * BLOCK.depth * BLOCK.height - PI * 100.0 * BLOCK.height;
    Outcome::Bodies(BodiesOutcome { count: 2, volume, largest: volume })
}

/// The block with the boss 10 across and 10 tall on its top, and the trimmed sheet beside it.
fn bossed(width: f64) -> Outcome {
    let volume = width * BLOCK.depth * BLOCK.height + PI * 25.0 * 10.0;
    Outcome::Bodies(BodiesOutcome { count: 2, volume, largest: volume })
}

/// Face copy and its contract: the top of the block copied out, the block whole beside the sheet.
pub(super) fn face_copy(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let base = faces_tool(
        bench,
        FacesDraft {
            code: FACE_COPY,
            name: key!("feat-name-face-copy"),
            icon: IconId::PartFaceCopy,
            help: "part/20-face-copy",
            node: FeatureCode::FaceCopy,
            ask: key!("hint-face-copy"),
        },
    )?;
    let contract = kit::contract(Basis {
        tool: base.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Face(TOP)],
        result: block_and_sheet(BLOCK.width),
        wider: block_and_sheet(WIDER),
        followed: kit::followed(&block_and_sheet(BLOCK.width)),
        node: FeatureCode::FaceCopy,
        undo: key!("f-face-copy"),
    })?;
    Ok(Dressing { tool: Dressed::tool(FaceCopy { base }), contract })
}

/// Offset surface and its contract: the top of the block copied out 5 above it.
pub(super) fn offset_surface(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let mut base = faces_tool(
        bench,
        FacesDraft {
            code: OFFSET_SURFACE,
            name: key!("feat-name-offset-surface"),
            icon: IconId::PartOffsetSurface,
            help: "part/27-offset-surface",
            node: FeatureCode::OffsetSurface,
            ask: key!("msg-offset-surface"),
        },
    )?;
    let distance = FieldKey::new("distance")?;
    base.spec.fields = vec![kit::field(FieldDraft {
        key: distance.clone(),
        caption: key!("f-distance"),
        kind: FeatureCode::OffsetSurface,
        field: FeatureField::OffsetDistance,
        default: OFFSET,
        at: base.faces.clone(),
        shown: Shown::Always,
    })];
    let mut contract = kit::contract(Basis {
        tool: base.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Face(TOP)],
        result: top_lifted(Lifted { width: BLOCK.width, offset: OFFSET }),
        wider: top_lifted(Lifted { width: WIDER, offset: OFFSET }),
        followed: kit::followed(&top_lifted(Lifted { width: BLOCK.width, offset: OFFSET_REOPENED })),
        node: FeatureCode::OffsetSurface,
        undo: key!("feat-name-offset-surface"),
    })?;
    contract.typical = vec![FieldCase {
        field: distance.clone(),
        typical: OFFSET,
        outcome: top_lifted(Lifted { width: BLOCK.width, offset: OFFSET }),
    }];
    contract.reopened = vec![FieldCase {
        field: distance.clone(),
        typical: OFFSET_REOPENED,
        outcome: top_lifted(Lifted { width: BLOCK.width, offset: OFFSET_REOPENED }),
    }];
    Ok(Dressing { tool: Dressed::tool(OffsetSurface { base, distance }), contract })
}

/// Replace face and its contract: the top face of the block and the sheet copied from it; the face takes its own
/// shape back, the sheet handed back is used up and the other stays. Its two picks are one place (the second click on
/// the top takes the sheet lying on it), so the letting go of a face is run as a sequence of its own on the right side
/// of the block, which no sheet covers: the top and the side taken, the side clicked again, one face held.
pub(super) fn surface_replace(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = SurfaceReplace::new(bench)?;
    let side = Aim::Face(Point3 { x: BLOCK.width, y: BLOCK.depth / 2.0, z: BLOCK.height / 2.0 });
    let let_go = SequenceCase {
        fixture: None,
        mode: None,
        clicks: vec![Aim::Face(TOP), side.clone(), side],
        outcome: SequenceOutcome::Holds(vec![SlotHeld { slot: recipe.faces.clone(), count: 1 }]),
        switch: None,
    };
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block-and-two-sheets",
        picks: vec![Aim::Face(TOP), Aim::Face(TOP)],
        result: block_and_sheet(BLOCK.width),
        wider: block_and_sheet(WIDER),
        followed: kit::followed(&block_and_sheet(BLOCK.width)),
        node: FeatureCode::SurfaceReplace,
        undo: key!("f-surface-replace"),
    })?;
    contract.sequences.push(let_go);
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

/// Patch and its contract: a disc spanned over the top rim of the hole; on a flat rim both meetings give the same.
pub(super) fn patch(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Patch::new(bench)?;
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block-with-hole",
        picks: vec![Aim::Edge(Point3 { x: 30.0, y: 15.0, z: 10.0 })],
        result: patched(BLOCK.width),
        wider: patched(WIDER),
        followed: kit::followed(&patched(BLOCK.width)),
        node: FeatureCode::Patch,
        undo: key!("f-patch"),
    })?;
    contract.modes = [&recipe.touching, &recipe.tangent]
        .into_iter()
        .map(|choice| ModeCase {
            mode: ModeIs { group: recipe.meeting.clone(), choice: choice.clone() },
            outcome: ModeOutcome::Builds(patched(BLOCK.width)),
        })
        .collect();
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

/// Stitch and its contract: the two sheets of the fixture sewn into one along the edge they meet at.
pub(super) fn stitch(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Stitch::new(bench)?;
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block-and-two-sheets",
        picks: vec![Aim::Face(TOP), Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })],
        result: block_and_sheet(BLOCK.width),
        wider: block_and_sheet(WIDER),
        followed: kit::followed(&block_and_sheet(BLOCK.width)),
        node: FeatureCode::Stitch,
        undo: key!("f-operation"),
    })?;
    contract.typical =
        vec![FieldCase { field: recipe.gap.clone(), typical: STITCH_GAP, outcome: block_and_sheet(BLOCK.width) }];
    contract.reopened =
        vec![FieldCase { field: recipe.gap.clone(), typical: STITCH_REOPENED, outcome: block_and_sheet(BLOCK.width) }];
    // the sheets meet edge to edge: every gap typed sews them the same
    contract.skips.push(Skip { point: ContractPoint::Preview, why: SkipWhy::TolerancesOnly });
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

/// Trim surface and its contract: the sheet over the top clicked off the boss, then the boss; the disc under the boss
/// is cut out of the sheet.
pub(super) fn trim(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Trim::new(bench)?;
    let contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block-sheet-and-boss",
        picks: vec![Aim::Face(Point3 { x: 5.0, y: 5.0, z: 10.0 }), Aim::Face(Point3 { x: 20.0, y: 15.0, z: 20.0 })],
        result: bossed(BLOCK.width),
        wider: bossed(WIDER),
        followed: kit::followed(&bossed(BLOCK.width)),
        node: FeatureCode::Trim,
        undo: key!("f-operation"),
    })?;
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}
