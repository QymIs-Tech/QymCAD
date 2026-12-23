//! The tool "Compare with the CAD": a part brought in, changed in the CAD since, taken in hand. While it is in hand
//! the copy the machining holds shows the faces the body lost in the colour of what is removed, and the faces the body
//! gained and moved are filled where they stand now; the bar says how many faces were gained, lost and moved, the
//! volume and the sides before and after, and how many operations are carried onto the new copy and how many must be
//! picked again. Enter brings the part in again with its operations carried - the very request of the menu of its row
//! ([`crate::plan::part_request`]); Esc leaves all as it was. A part selected before the command is taken at once;
//! with none the tool waits for a click on a copy. The one job owned here: the tool, its spec and its command; the
//! comparison is [`crate::compare::shape_change`].

use std::sync::Arc;

use qymcad_cam::{CamSection, PartCopyId, PartEntry, ShapeSource};
use qymcad_doc::{ItemRef, Refusal};
use qymcad_kernel_port::Drawn;
use qymcad_mesh::Triangle3;
use qymcad_notice::Notice;
use qymcad_ops::ShapeDrawn;
use qymcad_phrase::key;
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_raster::{Cover, OverDepth, Overlay, OverlayList, OverlayRole, Space};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Derived, Draft, DraftRefusal, Ends, Flow, Follow,
    FrameHooks, HitAnswer, IconId, InputRef, Made, Need, OpCode, Pick, PressAnswer, PressKey, PreviewKind, Product,
    ProductKind, Remember, ReopenTarget, Reset, Shown, SlotKey, SlotSpec, Takes, TakesBefore, Tool, ToolContract,
    ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WorkbenchId, usual,
};
use qymcad_tool::{FixtureCase, ModeOutcome, RefusalKind};

use crate::cam_step::CamStep;
use crate::chain::{ChainRead, SectionHeld, copy_drawn};
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::compare::{ChangeSaid, Compared, FaceChange, ShapeChange, shape_change};
use crate::kept::OwnSection;
use crate::laid::{CopiesRead, copies_alone, copy_hit, copy_item};
use crate::section::{MachiningSaid, told};
use crate::setups::picked_copy;
use crate::sketch_rows::KINDS;
use crate::tool_parts::{ChangeOn, ContractOn};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "compare";
/// The head of its command.
pub(crate) const HEAD: CommandHead = CommandHead {
    code: TOOL,
    word: key!("cam-compare"),
    icon: IconId::MachiningCompare,
    article: "machining/01-bring-in",
};
/// The code of the slot of the copy.
const COPY: &str = "copy";

/// The tool.
pub(crate) struct CompareTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    copy: SlotKey,
    section: OwnSection,
}

/// The copy compared, its body now, and the change between them.
struct Pair {
    part: PartCopyId,
    now: Arc<Drawn>,
    change: ShapeChange,
}

impl CompareTool {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot or its operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection) -> Result<CompareTool, KitFault> {
        let copy = SlotKey::new(COPY)?;
        let again = OpCode::new(CamStep::Reimport.code())?;
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![SlotSpec {
                key: copy.clone(),
                ask: builtin(key!("cam-compare-ask")),
                readout: builtin(key!("opt-selected-n")),
                wants: Wants { kinds: vec![WantKind::Body, WantKind::Laid], scope: PickScope::AnyVisible },
                rows: KINDS.to_vec(),
                takes: Takes::One,
                need: Need::Required,
                before: TakesBefore::FromSelection,
                reset: Reset::Offered,
                shown: Shown::Always,
                picks: Shown::Always,
            }],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::PutDown,
            product: ProductKind::Section(again),
            reopens: Vec::new(),
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        Ok(CompareTool { spec, bench: bench.clone(), copy, section: section.clone() })
    }

    /// The part whose copy is picked; `None` while none is.
    fn part(&self, state: &ToolState) -> Option<PartCopyId> {
        state.values(&self.copy).iter().find_map(|value| picked_copy(value, &self.section))
    }

    /// THE PAIR OF THE PART `part`: its copy held against the body that stands for it in the CAD now.
    ///
    /// # Errors
    ///
    /// The words of why there is no pair: a sheet, a body no longer built, a copy not drawn yet.
    fn pair(&self, part: PartCopyId, section: &CamSection, read: &ToolRead<'_>) -> Result<Pair, Notice> {
        let entry = section.part(part).map(|imported| PartEntry { id: part, part: imported });
        let entry = entry.ok_or_else(|| Notice::of(&MachiningSaid::PartAbsent))?;
        let now = crate::import_rows::sources_now(read.doc, read.facts, section).get(&part).copied();
        let body = match now {
            Some(ShapeSource::Body(body)) => body,
            Some(ShapeSource::Sheet(_)) => return Err(Notice::of(&ChangeSaid::Sheet)),
            None => return Err(Notice::of(&MachiningSaid::BodyUnbuilt)),
        };
        let chain = ChainRead::of_tool(read, SectionHeld { section, own: &self.section });
        let was = copy_drawn(entry, chain).map_err(|said| Notice::of(&said))?;
        let now = match read.facts.body_drawn(body) {
            ShapeDrawn::Drawn(drawn) => drawn,
            ShapeDrawn::Waiting => return Err(Notice::of(&crate::chain::ChainSaid::CopyDrawing)),
            ShapeDrawn::Refused(_) | ShapeDrawn::Unfinished => return Err(Notice::of(&MachiningSaid::BodyUnbuilt)),
        };
        let change = shape_change(Compared { was: &was.built, now: &now.built });
        Ok(Pair { part, now, change })
    }

    /// The preview of the pair: the faces lost filled on the copy, those gained and moved where they stand now, and
    /// the words of the bar.
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let Some(part) = self.part(state) else { return Derived::default() };
        let section = match self.section.held_in(read.doc) {
            Ok(section) => section,
            Err(refusal) => return Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        let pair = match self.pair(part, &section, read) {
            Ok(pair) => pair,
            Err(said) => return Derived { says: vec![said], ..Derived::default() },
        };
        let mut derived = Derived::default();
        if pair.change.same() {
            derived.says.push(Notice::of(&ChangeSaid::Same));
            return derived;
        }
        derived.says.push(Notice::of(&ChangeSaid::Faces(&pair.change)));
        derived.says.push(Notice::of(&ChangeSaid::Volume(&pair.change)));
        derived.says.push(Notice::of(&ChangeSaid::Size(&pair.change)));
        derived.says.push(Notice::of(&operations_said(&section, &pair, read)));
        derived.inputs = overlays(&pair, &self.section);
        derived
    }
}

/// How many operations on the part are carried onto its copy now and how many must be picked again
/// ([`crate::carry::lost_of`], the reading the step of Enter does).
fn operations_said(section: &CamSection, pair: &Pair, read: &ToolRead<'_>) -> ChangeSaid<'static> {
    let on_part = section.operations().filter(|entry| entry.op.parts().contains(&pair.part));
    let copy = crate::chain::FreshCopy { part: pair.part, drawn: &pair.now };
    let lost: Vec<bool> = on_part.map(|entry| crate::carry::lost_of(entry, copy, read.facts).is_some()).collect();
    let lost_count = lost.iter().filter(|lost| **lost).count();
    ChangeSaid::Operations { carried: lost.len().saturating_sub(lost_count), lost: lost_count }
}

/// The fills of the pair: the faces the body lost over the copy in the colour of what is removed; those it gained in
/// the colour of what is added and those moved in the colour of a change, where they stand now - in the frame of the
/// copy, which is the frame of the body.
fn overlays(pair: &Pair, own: &OwnSection) -> OverlayList {
    let item = ItemRef::Laid(copy_item(own, pair.part));
    let removed: Vec<_> = pair.change.named(FaceChange::Removed).collect();
    let mut overlays = OverlayList::default();
    if !removed.is_empty() {
        overlays =
            overlays.with(Overlay::Faces { item, faces: removed, role: OverlayRole::Remove, cover: Cover::Tinted });
    }
    let fill = |change: FaceChange, role: OverlayRole| {
        let triangles: Vec<Triangle3> = pair
            .change
            .named(change)
            .flat_map(|name| pair.now.built.face_triangles(&name).collect::<Vec<_>>())
            .collect();
        (!triangles.is_empty()).then(|| Overlay::Triangles {
            space: Space::Item(item),
            triangles: Arc::from(triangles),
            role,
            cover: Cover::Trial,
            depth: OverDepth::OnTop,
        })
    };
    let fills =
        fill(FaceChange::Added, OverlayRole::Add).into_iter().chain(fill(FaceChange::Moved, OverlayRole::Modify));
    overlays = fills.fold(overlays, OverlayList::with);
    overlays
}

impl Tool for CompareTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// The copy selected before the command is taken at once; a sketch of a part is the copy of its part.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::start_from_selection(&self.spec, start);
        copies_alone(&mut state, &self.copy, CopiesRead { doc: read.doc, own: &self.section });
        Ok(state)
    }

    /// A click on a copy, or on what is drawn on one, takes that copy; anything else is refused in words.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        copy_hit(&self.spec, state, pick, CopiesRead { doc: read.doc, own: &self.section })
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The live preview: the copy against its body now, coloured and told.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        self.preview(state, read)
    }

    /// The part brought in again with its operations carried; refused when nothing of it changed.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let Some(part) = self.part(state) else { return Draft::Waiting(Wanted::Slot(self.copy.clone())) };
        let refused = |refusal| Draft::Refused(DraftRefusal { refusal, at: InputRef::Whole });
        let section = match self.section.held_in(read.doc) {
            Ok(section) => section,
            Err(refusal) => return refused(refusal),
        };
        if self.pair(part, &section, read).is_ok_and(|pair| pair.change.same()) {
            return refused(told(&ChangeSaid::Same));
        }
        match crate::plan::part_asked(&section, &self.bench, CamStep::Reimport, part) {
            Some(request) => Draft::Ready(Product::Section(request)),
            None => refused(told(&MachiningSaid::PartAbsent)),
        }
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The part brought in again, the tool is put down.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Err(target.gone())
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for CompareTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::said(qymcad_phrase::Phrase::new(key!("cam-compare-ask")), qymcad_doc::RefusalPlace::Whole))
    }
}

impl crate::command::Offered for CompareTool {
    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-compare-hint"), group: CamGroup::Prepare })
    }

    /// THE CONTRACT of the tool: on the block made taller in the CAD after it was brought in, the copy clicked and
    /// Enter brings the part in again - its copy put in place of the old in the side file, one step named "Bring in
    /// again"; on the block the CAD did not change, Enter is refused as the same.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let top = || vec![Aim::Face(qymcad_tool::kit::BLOCK.top())];
        let on = ContractOn { fixture: "changed-block-on-setup", picks: top() };
        let change = ChangeOn { on, records: 2, undo: CamStep::Reimport.name() };
        // the part the CAD did not change is refused as the same, nothing brought in
        let same = FixtureCase {
            fixture: qymcad_tool::kit::fixture("block-on-setup")?,
            picks: top(),
            outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("cam-compare-same")))),
            mode: None,
            setup: qymcad_tool::FixtureSetup::default(),
        };
        Ok(ToolContract { fixtures: vec![same], ..crate::tool_parts::changing_contract(&self.spec, change)? })
    }
}
