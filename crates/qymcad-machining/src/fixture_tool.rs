//! The tool "Clamp": a strap, a jaw of a vise, a block, a bolt or the copy of a body put by the stock of a setup, so
//! every path of the setup is checked against it. It opens on the active setup with a strap over the right edge of the
//! stock; the bar chooses the kind and the setup, the box holds the sizes, and a click on the stock or the table puts
//! the clamp there - two arrows and a ring move and turn it. The clamp stands in the view before Enter; Enter puts it
//! as one step, Esc lets it go; a double click on its row reopens it. The one job owned here: the tool, its spec, its
//! command and its contract; what it makes is a request on the Machining's section, read by [`crate::fixtures`].

use qymcad_cam::{Fixture, FixtureBoxOf, FixtureId, FixtureShape, FixtureStands, SetupLaid};
use qymcad_doc::{Axis3, Refusal, ValueInput};
use qymcad_math::{Placement, Point3, Span3, tol};
use qymcad_ops::PlacementField;
use qymcad_phrase::{Notice, key};
use qymcad_pick::{PlaceKind, WantKind};
use qymcad_raster::OverlayList;
use qymcad_tool::kit::{KitFault, builtin, named_choice};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Condition, ContextCase, ContextKind, ContractPoint,
    Derived, Draft, Drives, Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldOrigin, FieldSet,
    FieldSpec, FieldValue, Flow, Follow, GizmoFrame, GizmoMoves, HandleKey, HandleKind, HandlePlace, HandleRate,
    HandleSpec, HitAnswer, IconId, Made, ModeCase, ModeIs, ModeKey, ModeOutcome, MoveGizmo, Naming, OpCode, Outcome,
    Pick, PointerPlace, PressAnswer, PressKey, PreviewKind, Product, ProductKind, ProductSet, RefusalKind, Remember,
    ReopenTarget, Reopens, SectionOutcome, SectionRequest, Shown, Skip, SkipWhy, SlotKey, SlotSpec, TakenBy, Tool,
    ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WorkbenchId, WrongAim, gizmo_typical, usual,
};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::box_arrows::{ArrowOnBox, BoxFace, TopIn, arrow_at, arrow_handle};
use crate::cam_step::CamStep;
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::fixture_strikes::{StrikesRead, strikes_said};
use crate::fixtures::{
    BODY, BOLT, BOLT_HEIGHT, FixtureKind, FixtureSaid, HEIGHT, KIND, LENGTH, OVER, STANDS, StandsOn, WIDTH,
};
use crate::kept::OwnSection;
use crate::kit::KitAt;
use crate::marks::{MachineRates, fixture_veil};
use crate::named::{FixtureSort, kind_of, put_of, record_of, reopened};
use crate::op_setup::SetupChoice;
use crate::section::told;
use crate::setup_bodies::{BodiesOf, CopyAt, HandClamp, copy_drawn_at};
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

/// A field of the sizes of a clamp: its code, its caption, the kinds it is shown for, and the arrow that drives it -
/// on which face of which box of the clamp, and how much of the size a drag of the face moves.
#[derive(Clone, Copy)]
struct SizeField {
    code: &'static str,
    caption: qymcad_phrase::Key,
    kinds: &'static [FixtureKind],
    arrow: &'static str,
    on: FixtureBoxOf,
    face: BoxFace,
    /// The size a drag of 1 mm moves: 2 for a size across the middle of the clamp, whose two faces move apart, 1 for
    /// a height over its bottom.
    per: f64,
    /// The value the contract types into it: a strap of 30 mm each way over the edge of the block, its bolt 10 mm
    /// across standing 20 mm over the bar.
    typical: f64,
}

/// A field of the sizes of a clamp with the arrow that drives it.
struct SizeArrow {
    field: FieldKey,
    arrow: HandleKey,
    of: SizeField,
}

/// The fields of the sizes of a clamp, their keys, and the arrows that drive them.
struct SizeFields {
    fields: Vec<FieldSpec>,
    sizes: Vec<FieldKey>,
    arrows: Vec<SizeArrow>,
}

/// THE FIELDS OF THE SIZES of a clamp, each of `spec`, shown for the kinds it sizes, at the arrow that drives it.
fn size_fields(spec: ValueSpec) -> Result<SizeFields, KitFault> {
    let mut made = SizeFields { fields: Vec::new(), sizes: Vec::new(), arrows: Vec::new() };
    for size in SIZES {
        let key = FieldKey::new(size.code)?;
        let shown = size.kinds.iter().map(|one| one.chosen()).collect::<Result<Vec<Condition>, KitFault>>()?;
        made.fields.push(FieldSpec {
            key: key.clone(),
            caption: builtin(size.caption),
            value: FieldValue::Own(spec),
            default: FieldDefault::Offered,
            anchor: FieldAnchor::AtHandle(HandleKey::new(size.arrow)?),
            naming: Naming::Plain,
            shown: Shown::When(Condition::Any(shown)),
        });
        made.arrows.push(SizeArrow { field: key.clone(), arrow: HandleKey::new(size.arrow)?, of: size });
        made.sizes.push(key);
    }
    Ok(made)
}

/// The arrow of the height of the face a clamp stands on, on the middle of its bottom.
const OVER_ARROW: &str = "fixture-over-arrow";

/// The fields of the sizes, in the order of the box.
const SIZES: [SizeField; 5] = [
    SizeField {
        code: LENGTH,
        arrow: "fixture-length-arrow",
        on: FixtureBoxOf::Bar,
        face: BoxFace::Right,
        per: 2.0,
        caption: key!("cam-fixture-length"),
        kinds: &[FixtureKind::Strap, FixtureKind::ViseJaw, FixtureKind::Block],
        typical: 30.0,
    },
    SizeField {
        code: WIDTH,
        arrow: "fixture-width-arrow",
        on: FixtureBoxOf::Bar,
        face: BoxFace::Back,
        per: 2.0,
        caption: key!("cam-fixture-width"),
        kinds: &[FixtureKind::Strap, FixtureKind::ViseJaw, FixtureKind::Block],
        typical: 30.0,
    },
    SizeField {
        code: HEIGHT,
        arrow: "fixture-height-arrow",
        on: FixtureBoxOf::Bar,
        face: BoxFace::Top(TopIn::Left),
        per: 1.0,
        caption: key!("cam-fixture-height"),
        kinds: &[FixtureKind::Strap, FixtureKind::ViseJaw, FixtureKind::Block],
        typical: 30.0,
    },
    SizeField {
        code: BOLT,
        arrow: "fixture-bolt-arrow",
        on: FixtureBoxOf::Bolt,
        face: BoxFace::Right,
        per: 2.0,
        caption: key!("cam-fixture-diameter"),
        kinds: &[FixtureKind::Strap, FixtureKind::Bolt],
        typical: 10.0,
    },
    SizeField {
        code: BOLT_HEIGHT,
        arrow: "fixture-bolt-height-arrow",
        on: FixtureBoxOf::Bolt,
        face: BoxFace::Top(TopIn::Front),
        per: 1.0,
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
    stands: ModeKey,
    over: FieldKey,
    body: SlotKey,
    sizes: Vec<FieldKey>,
    arrows: Vec<SizeArrow>,
    over_arrow: HandleKey,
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
        let stands = ModeKey::new(STANDS)?;
        let over = FieldKey::new(OVER)?;
        let body = SlotKey::new(BODY)?;
        let gizmo = MoveGizmo::in_plane()?;
        let add = OpCode::new(CamStep::AddFixture.code())?;
        let change = OpCode::new(CamStep::ChangeFixture.code())?;
        let kinds: Vec<Offer> =
            FixtureKind::ALL.into_iter().map(|one| Offer { code: one.code(), word: one.word() }).collect();
        let standings: Vec<Offer> =
            StandsOn::ALL.into_iter().map(|one| Offer { code: one.code(), word: one.word() }).collect();
        let size_spec = ValueSpec {
            quantity: Quantity::Length,
            range: field_range(0.0..=MOST_SIZE),
            number: NumberKind::Real,
            zero: ZeroRule::Refused,
        };
        let over_arrow = HandleKey::new(OVER_ARROW)?;
        let SizeFields { mut fields, sizes, arrows } = size_fields(size_spec)?;
        fields.push(FieldSpec {
            key: over.clone(),
            caption: builtin(key!("cam-fixture-over")),
            value: FieldValue::Own(ValueSpec { zero: ZeroRule::Takes, ..size_spec }),
            default: FieldDefault::Offered,
            anchor: FieldAnchor::AtHandle(over_arrow.clone()),
            naming: Naming::Plain,
            shown: Shown::When(StandsOn::Face.chosen()?),
        });
        fields.extend(gizmo.fields(&GizmoMoves {
            value: |number| FieldValue::Own(place_spec(number)),
            naming: Naming::Plain,
            shown: Shown::Always,
            default: FieldDefault::Offered,
        }));
        let spec =
            ToolSpec {
                id: qymcad_tool::kit::tool_id(bench, TOOL)?,
                head: HEAD.tool_head()?,
                flow: Flow::Command,
                modes: vec![
                    group_of(KIND, key!("cam-fixture-kind"), &kinds)?,
                    group_of(STANDS, key!("cam-fixture-stands"), &standings)?,
                    setup.spec()?,
                ],
                switches: Vec::new(),
                presses: Vec::new(),
                slots: vec![body_slot()?, place_slot()?],
                fields,
                handles: gizmo
                    .handles()
                    .into_iter()
                    .chain(arrows.iter().map(|one| {
                        HandleSpec::of_command(&one.arrow, HandleKind::Arrow, Drives::Field(one.field.clone()))
                    }))
                    .chain([HandleSpec::of_command(&over_arrow, HandleKind::Arrow, Drives::Field(over.clone()))])
                    .collect(),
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
        Ok(FixtureTool {
            spec,
            bench: bench.clone(),
            setup,
            kind,
            stands,
            over,
            body,
            sizes,
            arrows,
            over_arrow,
            gizmo,
            add,
            change,
            section,
        })
    }

    /// THE REQUEST THE TOOL HOLDS NOW: the kind and the setup chosen, the sizes and the place typed, the copy picked
    /// for
    /// a body. What Enter asks and what the preview reads the clamp from, by the one reading ([`crate::fixtures`]).
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> SectionRequest {
        let placed = self.gizmo.numbers().iter().map(|one| &one.field);
        let values = self
            .sizes
            .iter()
            .chain([&self.over])
            .chain(placed)
            // a size or a place the tool derived stays the tool's: a kind chosen after stands where and as large as
            // that kind first stands, not where the strap derived before it stood
            .filter(|field| !state.untouched(field))
            .filter_map(|field| {
                let number = usual::field_number(state, field, read)?;
                Some(FieldSet { field: field.clone(), input: ValueInput::Literal(number) })
            })
            .collect();
        let mut picks = crate::tool_parts::slot_puts(state, &self.body);
        let named = reopened::<FixtureId>(state.editing).and_then(put_of);
        let op = if named.is_some() { self.change.clone() } else { self.add.clone() };
        picks.extend(named);
        let choices = state
            .chosen(&self.kind)
            .into_iter()
            .chain(state.chosen(&self.stands))
            .chain(self.setup.asked(state))
            .collect();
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
        if let FixtureStands::Face { over } = fixture.at.stands {
            defaults.push(set(&self.over, over.mm));
        }
        defaults
    }

    /// WHERE THE ARROWS OF THE SIZES OF `fixture` STAND in the world, its frame there `world`: each on the face of the
    /// box of the clamp it drives, pointing out - the arrow of the height of the face it stands on under its bottom.
    fn arrows_placed(&self, fixture: Fixture, world: Placement) -> Vec<HandlePlace> {
        let kind = FixtureKind::of(fixture.shape);
        let boxes = fixture.shape.boxes();
        let place = |handle: &HandleKey, arrow: ArrowOnBox, per: f64| {
            arrow_handle(handle, arrow, world, HandleRate::Scaled { per })
        };
        let mut placed: Vec<HandlePlace> = self
            .arrows
            .iter()
            .filter(|one| one.of.kinds.contains(&kind))
            .filter_map(|one| {
                let on = boxes.iter().find(|one_box| one_box.of == one.of.on)?;
                Some(place(&one.arrow, arrow_at(one.of.face, on.span), one.of.per))
            })
            .collect();
        let on_face = matches!(fixture.at.stands, FixtureStands::Face { .. });
        if let Some(lowest) = boxes.first().filter(|_| on_face) {
            // dragged down, the arrow lowers the bottom: the height over the stock falls
            placed.push(place(&self.over_arrow, arrow_at(BoxFace::Bottom, lowest.span), -1.0));
        }
        placed
    }

    /// `state` with the place of the clamp at the point `at` of the world, the clamp drafted standing by the stock
    /// `laid`: its middle there, seen from above, standing on what the point is on - the top of the stock (a point
    /// within it seen from above, the top of a part included), the table, or a face at its height (the top of a copy,
    /// of another clamp).
    fn put_at(&self, state: &ToolState, at: Point3, laid: SetupLaid) -> ToolState {
        let local = laid.frame.inverse().point(at);
        let middle = laid.block.centre();
        let mut next = state.clone();
        let mut put = |field: &FieldKey, number: f64| {
            let entry = qymcad_tool::FieldEntry::of_input(&ValueInput::Literal(number), FieldOrigin::Typed);
            next.fields.insert(field.clone(), entry);
        };
        if let Some(field) = self.gizmo.field(PlacementField::Shift(Axis3::X)) {
            put(field, local.x - middle.x);
        }
        if let Some(field) = self.gizmo.field(PlacementField::Shift(Axis3::Y)) {
            put(field, local.y - middle.y);
        }
        let over = local.z - laid.block.min.z;
        // a click within the stock seen from above, no higher than its top, is on the stock: the top of a part shows
        // there, under the top of the stock by its margin
        let within = laid.block.gap_from_above(Span3 { min: local, max: local }) <= tol::WELD.mm;
        let on = if within && local.z <= laid.block.max.z + tol::WELD.mm {
            StandsOn::Stock
        } else if over <= tol::WELD.mm {
            StandsOn::Table
        } else {
            put(&self.over, over);
            StandsOn::Face
        };
        if let Ok(choice) = qymcad_tool::ChoiceKey::new(on.code()) {
            next.modes.insert(self.stands.clone(), choice);
        }
        next
    }
}

/// A group of the bar and the code of the choice it is reopened with.
struct ModeChosen<'a> {
    group: &'a ModeKey,
    code: &'static str,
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
                let of = BodiesOf { held: &section, sides: read.doc.section(self.section.code()) };
                let drawn = copy_drawn_at(of, read.facts, &CopyAt { fixture, laid });
                let middle = fixture.frame(laid, drawn).then(laid.frame);
                let mut handles =
                    self.gizmo.placed(GizmoFrame { at: middle.point(Point3::ORIGIN), axes: middle.rotation });
                handles.extend(self.arrows_placed(fixture, middle));
                // the operations it would be struck by, as the rows will say after Enter; nothing for a machine that
                // does not read
                let hand = HandClamp { fixture, replaces: reopened::<FixtureId>(state.editing).map(|named| named.id) };
                let flying =
                    MachineRates::default().flying(&section, KitAt::of_read(read, &self.section, fixture.setup));
                let strikes =
                    |flying| strikes_said(hand, StrikesRead { of, own: &self.section, facts: read.facts, flying });
                let says = flying.as_deref().map(strikes).into_iter().collect();
                Derived { inputs, handles, choices, says, defaults: self.defaults(&drafted), ..Derived::default() }
            }
            Err(refusal) => Derived { choices, says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        self.setup.stood(derived, state, read, &self.section)
    }

    /// The clamp held, made as one request on the section; reopened on a clamp, it changes that clamp.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let chosen = state.choice(&self.kind).map(qymcad_tool::ChoiceKey::as_str);
        let body = named_choice(FixtureKind::ALL, FixtureKind::code, chosen) == Some(FixtureKind::Body);
        let named = reopened::<FixtureId>(state.editing).is_some();
        if body && state.values(&self.body).is_empty() && !named {
            return Draft::Waiting(Wanted::Slot(self.body.clone()));
        }
        if let Some(field) = usual::unread(&self.spec, state, read) {
            return Draft::Waiting(field);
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
        let modes = [
            ModeChosen { group: &self.kind, code: FixtureKind::of(fixture.shape).code() },
            ModeChosen { group: &self.stands, code: StandsOn::of(fixture.at.stands).code() },
        ];
        for mode in modes {
            if let Ok(choice) = qymcad_tool::ChoiceKey::new(mode.code) {
                state.modes.insert(mode.group.clone(), choice);
            }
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
            .chain(StandsOn::ALL.into_iter().map(|one| {
                // the strap it opens with lies over the edge of the stock: on the table, or on a face under the top
                // of the stock, it stands in the stock
                let outcome = match one {
                    StandsOn::ByKind | StandsOn::Stock => ModeOutcome::Builds(made.clone()),
                    StandsOn::Table | StandsOn::Face => {
                        ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("cam-fixture-inside-stock"))))
                    }
                };
                let chosen = ModeIs { group: self.stands.clone(), choice: qymcad_tool::ChoiceKey::new(one.code())? };
                Ok(ModeCase { mode: chosen, outcome })
            }))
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
            // the height over the table is shown only standing on a face; that stand is made by its mode case
            skips: vec![Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault }],
        })
    }
}
