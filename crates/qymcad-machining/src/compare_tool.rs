//! The tool "Compare with the CAD": a part brought in, changed in the CAD since, taken in hand. While it is in hand the
//! copy the machining holds shows the faces the body lost and those that moved, and the body as the CAD holds it now
//! stands whole beside the copy, lying as the copy lies, the faces it gained and moved in their colours; the bar says
//! how many faces were gained, lost and moved, the volume and the sides before and after, and how many operations are
//! carried onto the new copy and how many must be picked again. Enter brings the part in again with its operations
//! carried - the very request of the menu of its row ([`crate::plan::part_request`]); Esc leaves all as it was. A part
//! selected before the command is taken at once; with none the tool waits for a click on a copy. The one job owned
//! here: the tool, its spec and its command; the comparison is [`crate::compare::shape_change`].

use std::sync::Arc;

use qymcad_cam::{CamSection, PartCopyId, PartEntry, ShapeSource};
use qymcad_doc::{ItemRef, LaidRef, Refusal};
use qymcad_kernel_port::Drawn;
use qymcad_math::{Box3, Placement, Vec3};
use qymcad_notice::Notice;
use qymcad_ops::ShapeDrawn;
use qymcad_phrase::key;
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_raster::{Cover, Overlay, OverlayList, OverlayRole};
use qymcad_scene::{LaidBody, LaidLook};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Derived, Draft, DraftRefusal, Ends, Flow, Follow,
    FrameHooks, HitAnswer, IconId, InputRef, LaidStands, Made, Need, OpCode, Pick, PressAnswer, PressKey, PreviewKind,
    Product, ProductKind, Remember, ReopenTarget, Reset, Shown, SlotKey, SlotSpec, Takes, TakesBefore, Tool,
    ToolContract, ToolLaid, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WorkbenchId, usual,
};
use qymcad_tool::{ContractPoint, FixtureCase, ModeOutcome, RefusalKind, Skip, SkipWhy};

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
/// The tag the body now is laid under: it is no part of the section, so it takes a tag of its own beside the section's.
const NOW: &str = "machining-compared";
/// How far beside what stands on the table the body now stands, as a share of its longer side on the table: far enough
/// to be told from the stock at a glance, near enough to be seen with it.
const BESIDE_SHARE: f64 = 0.3;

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

    /// The preview of the pair: the faces lost and moved filled on the copy, the body now laid beside it, and the
    /// words of the bar.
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
        let now = body_now(&pair, &section);
        derived.inputs = overlays(&pair, &self.section);
        derived.lays = now.map(|now| ToolLaid { bodies: vec![now], stands: LaidStands::Beside, of: None });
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

/// The item the body now of the part `part` is laid as.
fn now_item(part: PartCopyId) -> LaidRef {
    LaidRef::new(NOW, part.raw())
}

/// THE BODY NOW LAID BESIDE THE COPY: lying as the copy lies, its bottom level with the bottom of the copy, and carried
/// along X of the table past everything that stands on it ([`crate::table::on_table`]) - along the table and not along
/// an axis of the part, which points up for a part laid on its side. `None` where one of them has no box.
fn body_now(pair: &Pair, section: &CamSection) -> Option<LaidBody> {
    let copy = section.part(pair.part)?;
    let on = crate::table::on_table(section, pair.part);
    let to_table = copy.placed.then(on.frame.inverse());
    let Box3::Spanned(taken) = on.taken else { return None };
    let Box3::Spanned(was) = pair.change.was.extent.placed(to_table) else { return None };
    let Box3::Spanned(now) = pair.change.now.extent.placed(to_table) else { return None };
    let size = now.max - now.min;
    let gap = BESIDE_SHARE * size.x.max(size.y);
    let aside = Placement::shift(Vec3 { x: taken.max.x + gap - now.min.x, y: 0.0, z: was.min.z - now.min.z });
    Some(LaidBody {
        item: now_item(pair.part),
        built: Arc::clone(&pair.now.built),
        kinds: pair.now.faces.clone(),
        lines: Arc::clone(&pair.now.lines),
        vertices: Arc::default(),
        world: to_table.then(aside).then(on.frame),
        look: LaidLook::Against { of: copy.source.component },
    })
}

/// THE FILLS OF THE PAIR: on the copy the faces the body lost in the colour of what is removed and those that moved in
/// the colour of a change, where they stood; on the body now those it gained in the colour of what is added and those
/// that moved, where they stand.
fn overlays(pair: &Pair, own: &OwnSection) -> OverlayList {
    let copy = ItemRef::Laid(copy_item(own, pair.part));
    let now = ItemRef::Laid(now_item(pair.part));
    let fill = |item: ItemRef, change: FaceChange, role: OverlayRole| {
        let faces: Vec<_> = pair.change.named(change).collect();
        (!faces.is_empty()).then_some(Overlay::Faces { item, faces, role, cover: Cover::Tinted })
    };
    let fills = [
        fill(copy, FaceChange::Removed, OverlayRole::Remove),
        fill(copy, FaceChange::Moved, OverlayRole::Modify),
        fill(now, FaceChange::Added, OverlayRole::Add),
        fill(now, FaceChange::Moved, OverlayRole::Modify),
    ];
    fills.into_iter().flatten().fold(OverlayList::default(), OverlayList::with)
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
        // the body now is laid beside the copy and the view frames both
        let skips = vec![Skip { point: ContractPoint::BarStays, why: SkipWhy::FramesWhatItLays }];
        Ok(ToolContract { fixtures: vec![same], skips, ..crate::tool_parts::changing_contract(&self.spec, change)? })
    }
}
