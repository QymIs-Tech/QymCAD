//! The tool "Clamp": a strap, a jaw of a vise, a block, a bolt or the copy of a body put by the stock of a setup, so
//! every path of the setup is checked against it. It opens on the active setup with a strap over the right edge of the
//! stock; the bar chooses the kind and the setup, the box holds the sizes, and a click on the stock or the table puts
//! the clamp there - two arrows and a ring move and turn it. The clamp stands in the view before Enter; Enter puts it
//! as one step, Esc lets it go; a double click on its row reopens it. The one job owned here: the tool, its spec, its
//! command and its contract; what it makes is a request on the Machining's section, read by [`crate::fixtures`].

use qymcad_cam::{Fixture, FixtureId, FixtureShape, SetupLaid};
use qymcad_doc::{Axis3, Refusal, ValueInput};
use qymcad_math::Point3;
use qymcad_ops::PlacementField;
use qymcad_phrase::{Notice, key};
use qymcad_pick::{PlaceKind, WantKind};
use qymcad_raster::OverlayList;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Condition, ContextCase, ContextKind, Derived, Draft,
    Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldOrigin, FieldSet, FieldSpec, FieldValue, Flow,
    Follow, GizmoFrame, GizmoMoves, HitAnswer, IconId, Made, ModeCase, ModeIs, ModeKey, ModeOutcome, MoveGizmo, Naming,
    OpCode, Outcome, Pick, PointerPlace, PressAnswer, PressKey, PreviewKind, Product, ProductKind, ProductSet,
    RefusalKind, Remember, ReopenTarget, Reopens, SectionOutcome, SectionRequest, Shown, SlotKey, SlotPut, SlotSpec,
    TakenBy, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WorkbenchId, WrongAim,
    gizmo_typical, usual,
};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::fixtures::{BODY, BOLT, BOLT_HEIGHT, FixtureKind, FixtureSaid, HEIGHT, KIND, LENGTH, WIDTH};
use crate::kept::OwnSection;
use crate::marks::fixture_veil;
use crate::named::{FixtureSort, kind_of, put_of, record_of, reopened};
use crate::op_setup::SetupChoice;
use crate::section::{CamStep, told};
use crate::setup_stock::{Offer, group_of, one_slot};
use crate::tool_parts::{field_range, kept};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "fixture";
/// The head of its command.
pub(crate) const HEAD: CommandHead = CommandHead {
    code: TOOL,
    word: key!("cam-fixture"),
    icon: IconId::MachiningFixture,
    article: "machining/18-fixtures",
};
/// The largest size a field of a clamp takes, mm: that of [`qymcad_cam::Fixture::kept_refused`].
const MOST_SIZE: f64 = 2_000.0;
/// The farthest a clamp is put from the middle of the stock, mm: the longest table ([`qymcad_cam::TablePlace::MOST`]).
const MOST_OFF: f64 = 10_000.0;

/// A field of the sizes of a clamp: its code, its caption and the kinds it is shown for.
struct SizeField {
    code: &'static str,
    caption: qymcad_phrase::Key,
    kinds: &'static [FixtureKind],
    /// The value the contract types into it: a strap of 30 mm each way over the edge of the block, its bolt 10 mm
    /// across standing 20 mm over the bar.
    typical: f64,
}

/// The fields of the sizes, in the order of the box.
const SIZES: [SizeField; 5] = [
    SizeField {
        code: LENGTH,
        caption: key!("cam-fixture-length"),
        kinds: &[FixtureKind::Strap, FixtureKind::ViseJaw, FixtureKind::Block],
        typical: 30.0,
    },
    SizeField {
        code: WIDTH,
        caption: key!("cam-fixture-width"),
        kinds: &[FixtureKind::Strap, FixtureKind::ViseJaw, FixtureKind::Block],
        typical: 30.0,
    },
    SizeField {
        code: HEIGHT,
        caption: key!("cam-fixture-height"),
        kinds: &[FixtureKind::Strap, FixtureKind::ViseJaw, FixtureKind::Block],
        typical: 30.0,
    },
    SizeField {
        code: BOLT,
        caption: key!("cam-fixture-diameter"),
        kinds: &[FixtureKind::Strap, FixtureKind::Bolt],
        typical: 10.0,
    },
    SizeField {
        code: BOLT_HEIGHT,
        caption: key!("cam-fixture-bolt-height"),
        kinds: &[FixtureKind::Strap, FixtureKind::Bolt],
        typical: 20.0,
    },
];

/// The words of the row of the setup of the fixture of the contract in the plan.
const SETUP_ROW: &str = "Setup 1";

/// The tool.
pub(crate) struct FixtureTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    setup: SetupChoice,
    kind: ModeKey,
    body: SlotKey,
    sizes: Vec<FieldKey>,
    gizmo: MoveGizmo,
    add: OpCode,
    change: OpCode,
    section: OwnSection,
}

impl FixtureTool {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its fields, groups, slot or operations is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection) -> Result<FixtureTool, KitFault> {
        let setup = SetupChoice::new()?;
        let kind = ModeKey::new(KIND)?;
        let body = SlotKey::new(BODY)?;
        let gizmo = MoveGizmo::in_plane()?;
        let add = OpCode::new(CamStep::AddFixture.code())?;
        let change = OpCode::new(CamStep::ChangeFixture.code())?;
        let kinds: Vec<Offer> =
            FixtureKind::ALL.into_iter().map(|one| Offer { code: one.code(), word: one.word() }).collect();
        let size_spec = ValueSpec {
            quantity: Quantity::Length,
            range: field_range(0.0..=MOST_SIZE),
            number: NumberKind::Real,
            zero: ZeroRule::Refused,
        };
        let mut fields = Vec::new();
        let mut sizes = Vec::new();
        for size in &SIZES {
            let key = FieldKey::new(size.code)?;
            let shown = size.kinds.iter().map(|one| one.chosen()).collect::<Result<Vec<Condition>, KitFault>>()?;
            fields.push(FieldSpec {
                key: key.clone(),
                caption: builtin(size.caption),
                value: FieldValue::Own(size_spec),
                default: FieldDefault::Derived,
                anchor: FieldAnchor::InBox,
                naming: Naming::Plain,
                shown: Shown::When(Condition::Any(shown)),
            });
            sizes.push(key);
        }
        fields.extend(gizmo.fields(&GizmoMoves {
            value: |number| FieldValue::Own(place_spec(number)),
            naming: Naming::Plain,
            shown: Shown::Always,
            default: FieldDefault::Derived,
        }));
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: vec![group_of(KIND, key!("cam-fixture-kind"), &kinds)?, setup.spec()?],
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![body_slot()?, place_slot()?],
            fields,
            handles: gizmo.handles(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(add.clone()),
                ProductKind::Section(change.clone()),
            ])?),
            reopens: vec![Reopens::AddOn(kind_of::<FixtureId>(FixtureSort::Fixture))],
            remembers: Remember::Nothing,
            box_place: BoxPlace::ViewCorner,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let section = section.clone();
        Ok(FixtureTool { spec, bench: bench.clone(), setup, kind, body, sizes, gizmo, add, change, section })
    }

    /// THE REQUEST THE TOOL HOLDS NOW: the kind and the setup chosen, the sizes and the place typed, the copy picked
    /// for
    /// a body. What Enter asks and what the preview reads the clamp from, by the one reading ([`crate::fixtures`]).
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> SectionRequest {
        let placed = self.gizmo.numbers().iter().map(|one| &one.field);
        let values = self
            .sizes
            .iter()
            .chain(placed)
            // a size or a place the tool derived stays the tool's: a kind chosen after stands where and as large as
            // that kind first stands, not where the strap derived before it stood
            .filter(|field| !state.untouched(field))
            .filter_map(|field| {
                let number = usual::field_number(state, field, read)?;
                Some(FieldSet { field: field.clone(), input: ValueInput::Literal(number) })
            })
            .collect();
        let mut picks: Vec<SlotPut> =
            state.values(&self.body).iter().map(|value| SlotPut { slot: self.body.clone(), value: *value }).collect();
        let named = reopened::<FixtureId>(state.editing).and_then(put_of);
        let op = if named.is_some() { self.change.clone() } else { self.add.clone() };
        picks.extend(named);
        let choices = state.chosen(&self.kind).into_iter().chain(self.setup.asked(state)).collect();
        SectionRequest { choices, values, picks, ..SectionRequest::of(&self.bench, &op) }
    }

    /// THE CLAMP THE TOOL HOLDS NOW and the stock of its setup: what the preview draws; `None` while it asks for more.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<DraftedFixture, Refusal> {
        let section = self.section.held_in(read.doc)?;
        let fixture = crate::fixtures::asked(&self.drafted_request(state, read), &section, &self.section)?;
        let setup = section.setup(fixture.setup).ok_or_else(|| told(&FixtureSaid::NoSetup))?;
        let laid = section.measured(setup).map_err(|refusal| told(&refusal))?;
        Ok(DraftedFixture { fixture, laid })
    }

    /// The numbers the fields offer while they are not typed: the sizes of the clamp held and where it stands.
    fn defaults(&self, drafted: &DraftedFixture) -> Vec<FieldSet> {
        let DraftedFixture { fixture, .. } = *drafted;
        let set = |field: &FieldKey, number: f64| FieldSet { field: field.clone(), input: ValueInput::Literal(number) };
        let mut defaults: Vec<FieldSet> = self
            .sizes
            .iter()
            .filter_map(|field| size_of(fixture.shape, field.as_str()).map(|number| set(field, number)))
            .collect();
        defaults.extend(self.gizmo.numbers().iter().map(|one| set(&one.field, place_number(fixture, one.number))));
        defaults
    }

    /// `state` with the place of the clamp at the point `at` of the world, the clamp drafted standing by the stock
    /// `laid`: its middle there, seen from above.
    fn put_at(&self, state: &ToolState, at: Point3, laid: SetupLaid) -> ToolState {
        let local = laid.frame.inverse().point(at);
        let middle = laid.block.centre();
        let mut next = state.clone();
        let mut put = |axis: Axis3, number: f64| {
            if let Some(field) = self.gizmo.field(PlacementField::Shift(axis)) {
                let entry = qymcad_tool::FieldEntry::of_input(&ValueInput::Literal(number), FieldOrigin::Typed);
                next.fields.insert(field.clone(), entry);
            }
        };
        put(Axis3::X, local.x - middle.x);
        put(Axis3::Y, local.y - middle.y);
        next
    }
}

/// The clamp the tool holds and the stock of its setup.
#[derive(Clone, Copy)]
struct DraftedFixture {
    fixture: Fixture,
    laid: SetupLaid,
}

/// The size of `shape` the field `code` holds; `None` for a field the shape has not.
fn size_of(shape: FixtureShape, code: &str) -> Option<f64> {
    let block = match shape {
        FixtureShape::Strap(strap) => Some(strap.bar),
        FixtureShape::ViseJaw(size) | FixtureShape::Block(size) => Some(size),
        FixtureShape::Bolt(_) | FixtureShape::Copy(_) => None,
    };
    let bolt = match shape {
        FixtureShape::Strap(strap) => Some(strap.bolt),
        FixtureShape::Bolt(bolt) => Some(bolt),
        FixtureShape::ViseJaw(_) | FixtureShape::Block(_) | FixtureShape::Copy(_) => None,
    };
    match code {
        LENGTH => block.map(|size| size.length.mm),
        WIDTH => block.map(|size| size.width.mm),
        HEIGHT => block.map(|size| size.height.mm),
        BOLT => bolt.map(|size| size.diameter.mm),
        BOLT_HEIGHT => bolt.map(|size| size.height.mm),
        _ => None,
    }
}

/// The number `which` of the place of `fixture`, as its field shows it: from the middle of the stock, mm, or the turn,
/// deg.
fn place_number(fixture: Fixture, which: PlacementField) -> f64 {
    match which {
        PlacementField::Shift(Axis3::X) => fixture.at.x.mm,
        PlacementField::Shift(Axis3::Y) => fixture.at.y.mm,
        PlacementField::Shift(Axis3::Z) | PlacementField::Turn(Axis3::X | Axis3::Y) => 0.0,
        PlacementField::Turn(Axis3::Z) => fixture.at.turn.to_degrees(),
    }
}

/// The spec of a number of the place of a clamp: a length to the longest table either way, an angle to a whole turn
/// either way.
fn place_spec(number: PlacementField) -> ValueSpec {
    let most = match number {
        PlacementField::Shift(_) => MOST_OFF,
        PlacementField::Turn(_) => 360.0,
    };
    let quantity = match number {
        PlacementField::Shift(_) => Quantity::Length,
        PlacementField::Turn(_) => Quantity::Angle,
    };
    ValueSpec { quantity, range: field_range(-most..=most), number: NumberKind::Real, zero: ZeroRule::Takes }
}

/// The code of the slot of the place a click puts the clamp at.
const PLACE: &str = "fixture-place";

/// The slot of the copy of a body that is the clamp, shown while a body is chosen.
fn body_slot() -> Result<SlotSpec, KitFault> {
    one_slot(BODY, key!("cam-fixture-ask-body"), vec![WantKind::Body, WantKind::Laid], FixtureKind::Body.chosen()?)
}

/// THE SLOT OF THE PLACE the clamp stands at, taking clicks while the slot of the body does not: a click on the stock,
/// a part or the table lands on the surface under it ([`WantKind::Place`]). The table is never picked as a thing, so
/// the place is the only way a click on it reaches the tool; the slot holds nothing, the click moves the clamp.
fn place_slot() -> Result<SlotSpec, KitFault> {
    let body = SlotKey::new(BODY)?;
    let body_asked = Condition::All(vec![FixtureKind::Body.chosen()?, Condition::Empty(body)]);
    let wants = vec![WantKind::Place(PlaceKind::Space)];
    one_slot(PLACE, key!("cam-fixture-ask-place"), wants, Condition::Not(Box::new(body_asked)))
}

impl Tool for FixtureTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// Opens on the active setup with a strap; with no setup made the tool is not taken, and says what to do first.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let section = self.section.held_in(read.doc)?;
        if section.setups().next().is_none() {
            return Err(told(&FixtureSaid::NoSetup));
        }
        Ok(usual::start_from_selection(&self.spec, start))
    }

    /// A click on a copy fills the slot of the body while it is asked; any other click on the stock, the table or a
    /// part puts the clamp there.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let takes_body = self.spec.slots.iter().any(|slot| slot.key == self.body && slot.takes_clicks(state));
        if takes_body {
            return usual::fill_by_wants(&self.spec, state, pick);
        }
        let PointerPlace::Space(at) = pick.at else { return HitAnswer::Pass };
        match self.drafted(state, read) {
            Ok(drafted) => HitAnswer::Replace(Box::new(self.put_at(state, at, drafted.laid))),
            Err(refusal) => HitAnswer::Refuse(refusal),
        }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The clamp drawn where it stands, its sizes and its place offered, the gizmo on its middle.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let section = match self.section.held_in(read.doc) {
            Ok(section) => section,
            Err(refusal) => return Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        let choices = vec![self.setup.live(&section, state)];
        let derived = match self.drafted(state, read) {
            Ok(drafted) => {
                let DraftedFixture { fixture, laid } = drafted;
                let inputs = fixture_veil(fixture, laid).into_iter().fold(OverlayList::default(), OverlayList::with);
                let middle = fixture.frame(laid).then(laid.frame);
                let handles = self.gizmo.placed(GizmoFrame { at: middle.point(Point3::ORIGIN), axes: middle.rotation });
                Derived { inputs, handles, choices, defaults: self.defaults(&drafted), ..Derived::default() }
            }
            Err(refusal) => Derived { choices, says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        self.setup.stood(derived, state, read, &self.section)
    }

    /// The clamp held, made as one request on the section; reopened on a clamp, it changes that clamp.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let chosen = state.chosen(&self.kind);
        let body = chosen.is_some_and(|is| is.choice.as_str() == FixtureKind::Body.code());
        let named = reopened::<FixtureId>(state.editing).is_some();
        if body && state.values(&self.body).is_empty() && !named {
            return Draft::Waiting(Wanted::Slot(self.body.clone()));
        }
        Draft::Ready(Product::Section(self.drafted_request(state, read)))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The clamp put or changed, the tool is put down.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON A CLAMP, its row of the plan double-clicked: its kind chosen, its sizes and its place in their
    /// fields, its setup chosen; Enter changes it as one step.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = self.section.held_in(read.doc)?;
        let fixture =
            record_of::<FixtureId>(item).and_then(|named| section.fixture(named.id)).ok_or_else(|| target.gone())?;
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        if let Ok(choice) = qymcad_tool::ChoiceKey::new(FixtureKind::of(fixture.shape).code()) {
            state.modes.insert(self.kind.clone(), choice);
        }
        let setup = section.setup(fixture.setup).ok_or_else(|| target.gone())?;
        let laid = section.measured(setup).map_err(|refusal| told(&refusal))?;
        let drafted = DraftedFixture { fixture: *fixture, laid };
        for set in self.defaults(&drafted) {
            if let ValueInput::Literal(number) = set.input {
                state.fields.insert(set.field, kept(number));
            }
        }
        Ok(self.setup.put(state, fixture.setup))
    }
}

impl crate::command::Offered for FixtureTool {
    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-fixture-hint"), group: CamGroup::Prepare })
    }

    /// THE CONTRACT of the tool: over the block on its setup, Enter puts a strap over the edge of its stock - one
    /// record more in the section, no side file more, one step named "Add clamp"; a jaw, a block and a bolt each put
    /// beside it, and a size or a place typed, do the same; a body chosen asks for its copy; a click on the row of
    /// the setup is passed over.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 3 });
        let modes = [FixtureKind::Strap, FixtureKind::ViseJaw, FixtureKind::Block, FixtureKind::Bolt]
            .into_iter()
            .map(|one| {
                let chosen = ModeIs { group: self.kind.clone(), choice: qymcad_tool::ChoiceKey::new(one.code())? };
                Ok(ModeCase { mode: chosen, outcome: ModeOutcome::Builds(made.clone()) })
            })
            .chain(std::iter::once(Ok(ModeCase {
                // a body chosen asks for its copy: Enter with none picked says so
                mode: ModeIs {
                    group: self.kind.clone(),
                    choice: qymcad_tool::ChoiceKey::new(FixtureKind::Body.code())?,
                },
                outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("cam-fixture-ask-body")))),
            })))
            .collect::<Result<Vec<ModeCase>, KitFault>>()?;
        let typical = self
            .sizes
            .iter()
            .filter_map(|field| {
                let typical = SIZES.iter().find(|one| one.code == field.as_str())?.typical;
                Some(FieldCase { field: field.clone(), typical, outcome: made.clone() })
            })
            .chain(self.gizmo.numbers().iter().map(|one| FieldCase {
                field: one.field.clone(),
                typical: gizmo_typical(one.number),
                outcome: made.clone(),
            }))
            .collect();
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("block-on-setup")?,
            fixtures: Vec::new(),
            picks: Vec::new(),
            // a click on the row of the setup is no place for a clamp: passed over as a miss
            wrong: vec![WrongAim { aim: Aim::Named(SETUP_ROW.to_owned()), refused: RefusalKind::Missed }],
            typical,
            items: Vec::new(),
            sequences: Vec::new(),
            reopened: Vec::new(),
            words: Vec::new(),
            modes,
            switches: Vec::new(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(CamStep::AddFixture.name())),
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
