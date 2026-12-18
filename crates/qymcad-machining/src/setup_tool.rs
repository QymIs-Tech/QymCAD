//! The tool "Setup": the copies of parts selected before the command are taken at once and their stock stands around
//! them - the box of the parts grown by a margin on the sides and one over the top, each a field at its arrow on a
//! face of the box - with the work zero at a corner or the middle of its top, chosen on the bar, its three axes drawn
//! there. Two arrows and a ring in its middle move and turn it on the table. With nothing selected the tool waits for
//! a click on a copy. Enter makes the setup as one step; Esc lets it go. The one job owned here: the tool, its spec,
//! its command and its contract; what it makes is a request on the Machining's section, read by [`crate::setups`].

use qymcad_cam::{Margins, PartCopyId, Setup, SetupId, SetupLaid, SetupSide, Stock, TablePlace, ZeroAt};
use qymcad_doc::{Axis3, ItemRef, Refusal, ValueInput};
use qymcad_math::{Length, Point3, Unit3};
use qymcad_notice::Notice;
use qymcad_ops::PlacementField;
use qymcad_phrase::key;
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayList, OverlayRole, Space, Stroke};
use qymcad_select::Picked;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, ChoiceKey, CommandRow, Condition, ContextCase, ContextKind,
    Derived, Draft, Drives, Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldSet, FieldSpec,
    FieldValue, Flow, Follow, FrameHooks, GizmoFrame, GizmoMoves, HandleItem, HandleKey, HandleKind, HandlePlace,
    HandleRate, HandleSpec, HitAnswer, IconId, LiveChoice, LiveChoices, Made, ModeCase, ModeChoice, ModeGroup, ModeIs,
    ModeKey, ModeOutcome, MoveGizmo, Naming, Need, OpCode, Outcome, Pick, PressAnswer, PressKey, PreviewKind, Product,
    ProductKind, ProductSet, RefusalKind, Remember, ReopenTarget, Reopens, Reset, SectionOutcome, SectionRequest,
    Shown, SlotFill, SlotKey, SlotPut, SlotSpec, SlotValue, Stand, TakenBy, Takes, TakesBefore, Tool, ToolContract,
    ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WorkbenchId, WrongAim, gizmo_typical, usual,
};
use qymcad_tooling::shown_material;
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::kept::OwnSection;
use crate::kit::{KitAt, KitFrom, KitNow, kit_now, machine_of};
use crate::laid::{CopiesRead, copies_alone, copy_item, hit_meant};
use crate::marks::stock_veil;
use crate::named::{SetupSort, kind_of, put_of, record_of, reopened};
use crate::section::CamStep;
use crate::setups::{
    FROM, MATERIAL, NO_MATERIAL, PARTS, SIDE, TOP, ZERO, asked, picked_copy, place_number, side_code, zero_code,
};
use crate::shelved::{shelved, shelved_key};
use crate::sketch_rows::KINDS;
use crate::table::{Stood, past, stand_of};
use crate::tool_parts::{FirstChoice, field_range, kept};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "setup";
/// The head of its command.
pub(crate) const HEAD: CommandHead =
    CommandHead { code: TOOL, word: key!("cam-setup"), icon: IconId::MachiningSetup, article: "machining/02-setup" };
/// The arrow on the right face of the stock that drives the side margin.
const SIDE_ARROW: &str = "side-arrow";
/// The arrow on the top of the stock that drives the top margin.
const TOP_ARROW: &str = "top-arrow";
/// The length of an axis of the zero drawn while the tool is in hand, as a share of the longest side of the stock: a
/// quarter, read at a glance on a flat stock (the 10 mm high block of the contract gets axes of 11 mm, where a share
/// of its least side gave 2.75 mm, under the width of the edges). At rest the zero is drawn at a size of the screen
/// ([`crate::marks`]).
const AXIS_SHARE: f64 = 0.25;
/// How far in from the back of the top of the stock the arrow of the top margin stands, as a share of its depth: off
/// the middle, where the axis Z of a zero at the middle of the top stands.
const TOP_ARROW_IN: f64 = 0.25;
/// The width of an axis of the zero drawn while the tool is in hand, points.
const AXIS_WIDTH: f64 = 2.0;

/// The tool.
pub(crate) struct SetupTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    parts: SlotKey,
    side: FieldKey,
    top: FieldKey,
    zero: ModeKey,
    from: ModeKey,
    material: ModeKey,
    side_arrow: HandleKey,
    top_arrow: HandleKey,
    /// Where the stock lies on the table: two arrows and a ring with their fields.
    gizmo: MoveGizmo,
    add: OpCode,
    change: OpCode,
    zeros: Vec<ZeroChoice>,
    section: OwnSection,
}

/// A place of the zero and the key of its choice on the bar.
struct ZeroChoice {
    at: ZeroAt,
    key: ChoiceKey,
}

impl SetupTool {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields, mode, handles or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection) -> Result<SetupTool, KitFault> {
        let parts = SlotKey::new(PARTS)?;
        let side = FieldKey::new(SIDE)?;
        let top = FieldKey::new(TOP)?;
        let zero = ModeKey::new(ZERO)?;
        let gizmo = MoveGizmo::in_plane()?;
        let from = ModeKey::new(FROM)?;
        let material = ModeKey::new(MATERIAL)?;
        let side_arrow = HandleKey::new(SIDE_ARROW)?;
        let top_arrow = HandleKey::new(TOP_ARROW)?;
        let add = OpCode::new(CamStep::AddSetup.code())?;
        let change = OpCode::new(CamStep::ChangeSetup.code())?;
        let zeros = ZeroAt::ALL
            .into_iter()
            .map(|at| Ok(ZeroChoice { at, key: ChoiceKey::new(zero_code(at))? }))
            .collect::<Result<Vec<ZeroChoice>, KitFault>>()?;
        let margin = |key: &FieldKey, caption, default: FieldDefault, handle: &HandleKey| FieldSpec {
            key: key.clone(),
            caption: builtin(caption),
            value: FieldValue::Own(margin_spec()),
            default,
            anchor: FieldAnchor::AtHandle(handle.clone()),
            naming: Naming::Plain,
            shown: Shown::When(Condition::Filled(parts.clone())),
        };
        let zero_group = zero_group(&zero)?;
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: vec![
                // the spec holds none, the take lists every material of the shelf after it
                NO_MATERIAL_CHOICE.group(&material, key!("cam-setup-material"))?,
                from_group(&from)?,
                zero_group,
            ],
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![parts_slot(&parts)],
            fields: [
                // the margin of the last setup comes back on the next
                margin(
                    &side,
                    key!("cam-setup-side"),
                    FieldDefault::Kept { first: Margins::DEFAULT.side().mm },
                    &side_arrow,
                ),
                // offered by what is picked ([`SetupTool::top_offered`])
                margin(&top, key!("cam-setup-top"), FieldDefault::Derived, &top_arrow),
            ]
            .into_iter()
            .chain(gizmo.fields(&on_table(&parts)))
            .collect(),
            handles: [
                HandleSpec::of_command(&side_arrow, HandleKind::Arrow, Drives::Field(side.clone())),
                HandleSpec::of_command(&top_arrow, HandleKind::Arrow, Drives::Field(top.clone())),
            ]
            .into_iter()
            .chain(gizmo.handles())
            .collect(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(add.clone()),
                ProductKind::Section(change.clone()),
            ])?),
            // a setup reopened by a double click on its row of the plan
            reopens: vec![Reopens::AddOn(kind_of::<SetupId>(SetupSort::Setup))],
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let section = section.clone();
        Ok(SetupTool {
            spec,
            bench: bench.clone(),
            parts,
            side,
            top,
            zero,
            from,
            material,
            side_arrow,
            top_arrow,
            gizmo,
            add,
            change,
            zeros,
            section,
        })
    }

    /// THE REQUEST THE TOOL HOLDS NOW: the copies picked, the two margins as the numbers the fields read (a formula of
    /// the document's names worked out here, as the section reads no names), the zero chosen. What Enter asks, and
    /// what the preview reads the setup from, by the one reading of the section ([`crate::setups::asked`]).
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let picks: Vec<SlotPut> =
            state.values(&self.parts).iter().map(|value| SlotPut { slot: self.parts.clone(), value: *value }).collect();
        if picks.is_empty() {
            return Draft::Waiting(Wanted::Slot(self.parts.clone()));
        }
        let mut values = Vec::new();
        let placed = self.gizmo.numbers().iter().map(|one| &one.field);
        for field in [&self.side, &self.top].into_iter().chain(placed) {
            let offered = || (*field == self.top && state.untouched(field)).then(|| self.top_offered(state, read).mm);
            let Some(number) = usual::field_number(state, field, read).or_else(offered) else {
                return Draft::Waiting(Wanted::Field(field.clone()));
            };
            values.push(FieldSet { field: field.clone(), input: ValueInput::Literal(number) });
        }
        let own = [&self.material, &self.from, &self.zero].into_iter().filter_map(|group| state.chosen(group));
        let choices = own.chain(self.first_machine(read)).collect();
        // reopened on a setup, it changes that setup, named in its slot; else it makes one
        let mut picks = picks;
        let op = match reopened::<SetupId>(state.editing).and_then(put_of) {
            Some(named) => {
                picks.push(named);
                self.change.clone()
            }
            None => self.add.clone(),
        };
        Draft::Ready(Product::Section(SectionRequest {
            bench: self.bench.clone(),
            op,
            choices,
            switches: Vec::new(),
            values,
            words: Vec::new(),
            picks,
        }))
    }

    /// THE MACHINE THE PROJECT TAKES WITH ITS FIRST SETUP, as the choices of the request: the one the person chose
    /// last, while none is chosen for the project; nothing after.
    fn first_machine(&self, read: &ToolRead<'_>) -> Vec<ModeIs> {
        let Ok(section) = self.section.held_in(read.doc) else { return Vec::new() };
        match kit_now(&section, KitFrom::of_read(read, &self.section), read.settings) {
            Some(KitNow::Remembered(picked)) => picked.choices(),
            Some(KitNow::Held(_)) | None => Vec::new(),
        }
    }

    /// THE MARGIN OVER THE TOP OFFERED: none over sheets alone, whose stock is the sheet bought, as thick as the part;
    /// over anything else the one of the last setup of the section that holds a body, or the first margin.
    fn top_offered(&self, state: &ToolState, read: &ToolRead<'_>) -> Length {
        let Ok(section) = self.section.held_in(read.doc) else { return Margins::DEFAULT.top() };
        let is_sheet = |part: &PartCopyId| section.part(*part).is_some_and(|part| part.source.shape.sheet().is_some());
        let picked = state.values(&self.parts).iter().filter_map(|value| picked_copy(value, &self.section));
        let picked: Vec<PartCopyId> = picked.collect();
        if !picked.is_empty() && picked.iter().all(is_sheet) {
            return Length::mm(0.0);
        }
        let with_body = section.setups().filter(|entry| !entry.setup.parts.iter().all(is_sheet));
        with_body.last().map_or(Margins::DEFAULT.top(), |entry| {
            let Stock::AroundParts(margins) = entry.setup.stock;
            margins.top()
        })
    }

    /// THE SETUP THE TOOL HOLDS NOW, measured against the section: what the preview draws and where the arrows stand.
    /// `None` while the request waits, or the setup it asks is refused or does not measure.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<DraftedSetup> {
        let Draft::Ready(Product::Section(request)) = self.drafted_request(state, read) else { return None };
        let was = self.was(state, read);
        let setup = asked(&request, &self.section, &was).ok()?;
        let section = self.section.held_in(read.doc).ok()?;
        let laid = section.measured(&setup).ok()?;
        let from = KitFrom::of_read(read, &self.section);
        let own = reopened::<SetupId>(state.editing).map(|named| named.id).filter(|_| was.kit.is_some());
        let machine = match own {
            Some(setup) => machine_of(&section, KitAt { setup, from }),
            None => kit_now(&section, from, read.settings).and_then(|kit| kit.machine(from)),
        };
        let stand = stand_of(Stood { laid: Some(laid), section: &section, machine: machine.as_ref() });
        let says = machine.map(|machine| past(laid, &machine)).unwrap_or_default();
        Some(DraftedSetup { laid, stand, says })
    }
}

/// The setup the tool holds, not made yet.
struct DraftedSetup {
    /// Where its stock, its zero and its axes stand.
    laid: SetupLaid,
    /// How its parts stand on the table of the machine worked with.
    stand: Stand,
    /// What of it goes past that table or the travels of the machine.
    says: Vec<Notice>,
}

/// No material, first in the group "Material".
const NO_MATERIAL_CHOICE: FirstChoice = FirstChoice { code: NO_MATERIAL, word: key!("cam-setup-material-none") };

/// Where the arrow of the top margin stands in the axes of the setup: on the face of the stock toward the spindle, over
/// its middle across, a quarter of its depth in from its back.
fn top_arrow_at(laid: SetupLaid) -> Point3 {
    let block = laid.block;
    Point3 { y: block.max.y - (block.max.y - block.min.y) * TOP_ARROW_IN, z: block.max.z, ..block.centre() }
}

/// THE GROUP OF THE SIDE the parts are cut from on the bar: their top, as they stood in the CAD, first; their bottom,
/// turned over - the second setup of a part cut from both sides.
fn from_group(from: &ModeKey) -> Result<ModeGroup, KitFault> {
    let choices = SetupSide::ALL
        .into_iter()
        .map(|side| {
            let word = match side {
                SetupSide::Top => key!("cam-setup-from-top"),
                SetupSide::Bottom => key!("cam-setup-from-bottom"),
            };
            Ok(ModeChoice { key: ChoiceKey::new(side_code(side))?, word: builtin(word), icon: None, hint: None })
        })
        .collect::<Result<Vec<ModeChoice>, KitFault>>()?;
    let default = ChoiceKey::new(side_code(SetupSide::Top))?;
    Ok(ModeGroup { caption: Some(builtin(key!("cam-setup-from"))), ..ModeGroup::plain(from.clone(), choices, default) })
}

/// The group of the place of the zero on the bar: every place, the front left corner of the top first.
fn zero_group(zero: &ModeKey) -> Result<ModeGroup, KitFault> {
    let choices = ZeroAt::ALL
        .into_iter()
        .map(|place| {
            let key = ChoiceKey::new(zero_code(place))?;
            Ok(ModeChoice { key, word: builtin(zero_word(place)), icon: None, hint: None })
        })
        .collect::<Result<Vec<ModeChoice>, KitFault>>()?;
    let default = ChoiceKey::new(zero_code(ZeroAt::DEFAULT))?;
    Ok(ModeGroup { caption: Some(builtin(key!("cam-setup-zero"))), ..ModeGroup::plain(zero.clone(), choices, default) })
}

/// The slot of the copies of the parts: a copy laid on the table is picked whole, as a body is; what was selected
/// before the command is taken at once.
fn parts_slot(parts: &SlotKey) -> SlotSpec {
    SlotSpec {
        key: parts.clone(),
        ask: builtin(key!("cam-setup-ask")),
        readout: builtin(key!("opt-selected-n")),
        wants: Wants { kinds: vec![WantKind::Body, WantKind::Laid], scope: PickScope::AnyVisible },
        rows: KINDS.to_vec(),
        takes: Takes::Many { max: None },
        need: Need::Required,
        before: TakesBefore::FromSelection,
        reset: Reset::Offered,
        shown: Shown::Always,
        picks: Shown::Always,
    }
}

impl SetupTool {
    /// THE MATERIALS OF THE SHELF after none; the one the setup reopened keeps listed by its name when no library holds
    /// it any more.
    fn materials(&self, state: &ToolState, read: &ToolRead<'_>) -> LiveChoices {
        let listed = shelved::<qymcad_toolpath::MaterialRecord>(read.shelves)
            .into_iter()
            .filter_map(|material| material.choice());
        let chosen = state.choice(&self.material).map(|key| {
            let kept = self.was(state, read).material.filter(|kept| shelved_key(&kept.from).as_ref() == Some(key));
            kept.map_or_else(
                || LiveChoice::coded(key),
                |kept| LiveChoice { key: key.clone(), name: shown_material(&kept.record, &kept.from.key) },
            )
        });
        LiveChoices::keeping(
            self.material.clone(),
            NO_MATERIAL_CHOICE.live().into_iter().chain(listed).collect(),
            chosen,
        )
    }

    /// The material of `setup` chosen in `state`.
    fn material_chosen(&self, state: &mut ToolState, setup: &Setup) {
        let kept = setup.material.as_ref().and_then(|material| shelved_key(&material.from));
        if let Some(chosen) = kept.or_else(|| ChoiceKey::new(NO_MATERIAL).ok()) {
            state.modes.insert(self.material.clone(), chosen);
        }
    }

    /// The setup the tool changes: the one it reopened, as the section holds it; a fresh one while it makes one.
    fn was(&self, state: &ToolState, read: &ToolRead<'_>) -> Setup {
        let reopened = reopened::<SetupId>(state.editing).map(|named| named.id);
        let held = self.section.held_in(read.doc).ok();
        reopened.and_then(|id| held.as_ref()?.setup(id).cloned()).unwrap_or_else(|| Setup::of(Vec::new()))
    }
}

/// What the gizmo of the place on the table moves: numbers from the middle of the table, zero for a fresh setup.
fn on_table(parts: &SlotKey) -> GizmoMoves {
    GizmoMoves {
        value: |number| FieldValue::Own(place_spec(number)),
        naming: Naming::Plain,
        shown: Shown::When(Condition::Filled(parts.clone())),
        default: FieldDefault::Number(0.0),
    }
}

/// The spec of a number of the place on the table: a length to [`TablePlace::MOST`] either way, an angle to a whole
/// turn either way.
fn place_spec(number: PlacementField) -> ValueSpec {
    let most = match number {
        PlacementField::Shift(_) => TablePlace::MOST.mm,
        PlacementField::Turn(_) => 360.0,
    };
    ValueSpec { range: field_range(-most..=most), ..qymcad_ops::placement_spec(number) }
}

/// The spec of a margin: a length from 0 (the stock is the box of the parts) to [`Margins::MOST`].
fn margin_spec() -> ValueSpec {
    let range = field_range(0.0..=Margins::MOST.mm);
    ValueSpec { quantity: Quantity::Length, range, number: NumberKind::Real, zero: ZeroRule::Takes }
}

/// The word of a place of the zero on the bar.
fn zero_word(zero: ZeroAt) -> qymcad_phrase::Key {
    match zero {
        ZeroAt::TopCorner(qymcad_cam::TopCorner::FrontLeft) => key!("cam-zero-front-left"),
        ZeroAt::TopCorner(qymcad_cam::TopCorner::FrontRight) => key!("cam-zero-front-right"),
        ZeroAt::TopCorner(qymcad_cam::TopCorner::BackLeft) => key!("cam-zero-back-left"),
        ZeroAt::TopCorner(qymcad_cam::TopCorner::BackRight) => key!("cam-zero-back-right"),
        ZeroAt::TopCentre => key!("cam-zero-top-centre"),
    }
}

/// The three axes of the zero at `laid.zero`, each `length` long along its axis of the setup, in the colour of the
/// axis, over everything.
fn axes_in_world(laid: SetupLaid, length: f64) -> Vec<Overlay> {
    let stroke = Stroke { width: AXIS_WIDTH, dash: Dash::Solid, depth: OverDepth::OnTop };
    Axis3::ALL
        .into_iter()
        .map(|axis| {
            let tip = laid.zero + laid.frame.rotation.apply_unit(axis.unit()).get() * length;
            Overlay::Lines {
                space: Space::World,
                points: vec![laid.zero, tip],
                role: OverlayRole::of_axis(axis),
                stroke,
            }
        })
        .collect()
}

impl Tool for SetupTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: the copies of it.
    /// A face or an edge of a copy selected before stands for the whole copy, each copy once: two faces of one copy
    /// set up one part.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::start_from_selection(&self.spec, start);
        // a fresh setup is cut from the material of the active one: over the choice the tool kept, which the spec's one
        // built-in choice could not hold past the first anyway
        let last = self.section.held_in(read.doc).ok();
        if let Some(last) = last.as_ref().and_then(|held| held.active_setup()) {
            self.material_chosen(&mut state, last.setup);
        }
        copies_alone(&mut state, &self.parts, CopiesRead { doc: read.doc, own: &self.section });
        let mut copies: Vec<SlotValue> = Vec::new();
        for value in state.values(&self.parts) {
            let whole = match *value {
                SlotValue::Item(picked) if matches!(picked.item, ItemRef::Laid(_)) => {
                    SlotValue::Item(Picked::whole(picked.item))
                }
                SlotValue::Item(_)
                | SlotValue::Plane(_)
                | SlotValue::Axis(_)
                | SlotValue::Space(_)
                | SlotValue::Sheet(_) => *value,
            };
            if !copies.contains(&whole) {
                copies.push(whole);
            }
        }
        if !copies.is_empty() {
            state.slots.insert(self.parts.clone(), SlotFill::of(copies));
        }
        Ok(state)
    }

    /// A copy of a part brought in goes into the slot, a sketch as the copy of its part; anything else laid there (the
    /// table) is refused at the click.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        hit_meant(answer, CopiesRead { doc: read.doc, own: &self.section })
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The live preview: the stock a veil over the copies with its edges, the three axes of the zero; the two arrows
    /// whose fields are the margins, on the right face and on the top of the stock; the arrows and the ring that move
    /// and turn it on the table, in its middle.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let choices = vec![self.materials(state, read)];
        let offered = ValueInput::Literal(self.top_offered(state, read).mm);
        let defaults = vec![FieldSet { field: self.top.clone(), input: offered }];
        let Some(DraftedSetup { laid, stand, says }) = self.drafted(state, read) else {
            return Derived { choices, defaults, ..Derived::default() };
        };
        let SetupLaid { block, frame, .. } = laid;
        let longest = (block.max.x - block.min.x).max(block.max.y - block.min.y).max(block.max.z - block.min.z);
        let inputs = stock_veil(laid)
            .into_iter()
            .chain(axes_in_world(laid, longest * AXIS_SHARE))
            .fold(OverlayList::default(), OverlayList::with);
        let middle = block.centre();
        let mut handles = vec![
            HandlePlace {
                handle: self.side_arrow.clone(),
                at: frame.point(Point3 { x: block.max.x, ..middle }),
                dir: frame.rotation.apply_unit(Unit3::X),
                rate: HandleRate::AsDragged,
                item: HandleItem::Whole,
            },
            HandlePlace {
                handle: self.top_arrow.clone(),
                // on the face toward the spindle, a quarter of the depth in from its back: clear of the axis Z of a
                // zero at its middle
                at: frame.point(top_arrow_at(laid)),
                dir: frame.rotation.apply_unit(Unit3::Z),
                rate: HandleRate::AsDragged,
                item: HandleItem::Whole,
            },
        ];
        // where the stock lies on the table, moved and turned by its middle along the axes of the machine
        handles.extend(self.gizmo.placed(GizmoFrame { at: frame.point(middle), axes: frame.rotation }));
        Derived { inputs, handles, choices, defaults, says, stand: Some(stand), ..Derived::default() }
    }

    /// The setup held, made as one request on the section; the section's own check judges it.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        self.drafted_request(state, read)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The setup made, the tool is put down: one setup of these parts is what was asked.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON A SETUP, a row of the plan double-clicked: its copies in the slot, its margins in their fields, its
    /// zero chosen; Enter changes it as one step.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = self.section.held_in(read.doc)?;
        let setup =
            record_of::<SetupId>(item).and_then(|named| section.setup(named.id)).ok_or_else(|| target.gone())?;
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        let copies = setup
            .parts
            .iter()
            .map(|part| SlotValue::Item(Picked::whole(ItemRef::Laid(copy_item(&self.section, *part)))));
        state.slots.insert(self.parts.clone(), SlotFill::of(copies.collect()));
        let Stock::AroundParts(margins) = setup.stock;
        state.fields.insert(self.side.clone(), kept(margins.side().mm));
        state.fields.insert(self.top.clone(), kept(margins.top().mm));
        if let Some(chosen) = self.zeros.iter().find(|choice| choice.at == setup.zero) {
            state.modes.insert(self.zero.clone(), chosen.key.clone());
        }
        if let Ok(chosen) = ChoiceKey::new(side_code(setup.side)) {
            state.modes.insert(self.from.clone(), chosen);
        }
        for one in self.gizmo.numbers() {
            state.fields.insert(one.field.clone(), kept(place_number(setup.place, one.number)));
        }
        self.material_chosen(&mut state, setup);
        Ok(state)
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for SetupTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::said(qymcad_phrase::Phrase::new(key!("cam-setup-missed")), qymcad_doc::RefusalPlace::Whole))
    }
}

/// A point of empty space over the table of the block brought in, inside the view the Machining frames on the table
/// (the view of the CAD's [`qymcad_tool::kit::NOWHERE`] lies past its top): 20 mm over the middle of the block. Seen
/// from the eye of the view, up over the front right, the line of sight through it runs down past the back of the block
/// (at y = 35 where it reaches the top of the block, past the 30 of the block and the 32 of its stock) and past the back
/// of the table (at y = 45 where it reaches the top of the table, past its 36): it meets nothing.
pub(crate) const ABOVE_THE_TABLE: Point3 = Point3 { x: 20.0, y: 15.0, z: 30.0 };
/// A margin the contract types: 5 mm, a stock sawn wider than the offered 2 mm.
const TYPICAL_MARGIN: Length = Length::mm(5.0);

impl SetupTool {}

impl crate::command::Offered for SetupTool {
    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-setup-hint"), group: CamGroup::Prepare })
    }

    /// THE CONTRACT of the tool: on the block brought into the Machining, a click on its copy makes a setup of it - one
    /// record more in the section, no side file more, one step named "Make setup"; a click on nothing is a miss.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 2 });
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("block-in-machining")?,
            fixtures: Vec::new(),
            picks: vec![Aim::Face(qymcad_tool::kit::BLOCK.top())],
            wrong: vec![WrongAim { aim: Aim::Space(ABOVE_THE_TABLE), refused: RefusalKind::Missed }],
            // a margin or a place typed makes the setup as those offered do: one setup more
            typical: [&self.side, &self.top]
                .into_iter()
                .map(|field| FieldCase { field: field.clone(), typical: TYPICAL_MARGIN.mm, outcome: made.clone() })
                .chain(self.gizmo.numbers().iter().map(|one| FieldCase {
                    field: one.field.clone(),
                    typical: gizmo_typical(one.number),
                    outcome: made.clone(),
                }))
                .collect(),
            items: Vec::new(),
            sequences: Vec::new(),
            reopened: Vec::new(),
            words: Vec::new(),
            // every place of the zero makes the setup
            modes: ZeroAt::ALL
                .into_iter()
                .map(|place| {
                    let chosen = ModeIs { group: self.zero.clone(), choice: ChoiceKey::new(zero_code(place))? };
                    Ok(ModeCase { mode: chosen, outcome: ModeOutcome::Builds(made.clone()) })
                })
                // the parts turned over make the setup too, cut from their bottom
                .chain(std::iter::once(Ok(ModeCase {
                    mode: ModeIs { group: self.from.clone(), choice: ChoiceKey::new(side_code(SetupSide::Bottom))? },
                    outcome: ModeOutcome::Builds(made.clone()),
                })))
                .collect::<Result<Vec<ModeCase>, KitFault>>()?,
            switches: Vec::new(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(key!("cam-step-setup-add"))),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made) }],
            curves: Vec::new(),
            budget: crate::tool_parts::CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
