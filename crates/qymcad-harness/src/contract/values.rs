//! THE VALUES OF A FIELD, typed through the window: its range swept (each number of [`value_sweep`] builds, or is
//! refused in words for what it would build and never as a value, and no two numbers taken build the same body), every
//! bad text of [`bad_texts`] refused at the field and Enter refused with the tool kept, a formula over a named value
//! building what its number builds, a formula kept a formula on the record reopened, and the number given to one value
//! of a slot.

use qymcad_doc::FeatureCode;
use qymcad_math::tol;
use qymcad_tool::{
    About, BadKind, BadText, Condition, Drawing, EditingKind, FieldCase, FieldDefault, FieldKey, FieldValue, Finish,
    FixtureCase, Flow, InputRef, ModeIs, Origin, Outcome, PreviewKind, RefusalKind, Shown, Stage, ToolStart, Wanted,
    bad_texts, number_text, shown_text, usual, value_sweep,
};
use qymcad_value::{Quantity, ValueSpec};

use super::flow::{Run, outcome_faults};
use super::points::{Done, field_of, unless};
use super::{Gap, PointFault};
use crate::check::{Snapshot, StepKind};
use crate::error::DriverError;
use crate::fixture::{Fixture, PARAMETER, PARAMETER_VALUE, Parameter, Place, Setup};
use crate::measure::{DatumStanding, last_datum_placed, measure_like, measures_agree};

/// Whether typing a value changed the document.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Applied {
    /// It did.
    Changed,
    /// It did not.
    Unchanged,
}

/// What a bad text is typed into and judged by.
struct BadTyped {
    /// The field.
    field: FieldKey,
    /// The document as a refused text leaves it.
    laid: Snapshot,
    /// The slot asked for before anything was typed; `None` for a field typed before the clicks.
    asked_first: Option<qymcad_tool::SlotKey>,
}

/// What typing one number of the sweep came to: the refusal at the field, whether it changed the document, the
/// refusals said.
struct Typed {
    at_field: Option<RefusalKind>,
    applied: Applied,
    said: Vec<RefusalKind>,
}

/// What a value of the sweep built.
struct Built {
    /// The number as typed.
    text: String,
    /// The number.
    value: f64,
    /// What it built.
    made: MadeNow,
}

/// What an applied value made, as two values are told apart by it.
#[derive(Debug, PartialEq)]
enum MadeNow {
    /// The shape, measured as the contract's result is.
    Shape(Outcome),
    /// The datum: it changes no shape, it stands elsewhere or turned otherwise.
    Datum(DatumStanding),
}

/// Whether every one of `built` is a whole turn of the angle `spec` is of: a whole turn forward and one back are one
/// body.
fn whole_turns(spec: &ValueSpec, built: [&Built; 2]) -> bool {
    spec.quantity == Quantity::Angle && built.iter().all(|one| (one.value.abs() - 360.0).abs() <= tol::VALUE)
}

/// A formula with no names that comes to a number: the number tripled, then divided by three.
fn formula_of(value: f64) -> String {
    format!("{} * 3 / 3", number_text(value))
}

/// A formula over the named value of the harness that comes to a number: the number times the value, divided by the
/// value's number.
fn over_parameter(value: f64) -> String {
    format!("{} * {PARAMETER} / {}", number_text(value), number_text(PARAMETER_VALUE))
}

/// How a value is written into a field: its number as a person types it there, or a formula coming to it.
#[derive(Clone, Copy)]
enum Written {
    /// The number, in the unit the field is shown in.
    Number,
    /// A formula; it carries its units, and a number in it is as stored.
    Formula,
}

impl Run<'_> {
    /// EVERY VALUE OF THE FIELD'S RANGE: the typical values make what the contract says, and so does a formula of
    /// numbers coming to the first of them; every number the sweep of the field's spec types (its ends, zero where
    /// taken, a fraction) is taken by the field and builds, or is refused for what it would build, in words, never as
    /// a value out of range.
    pub(super) fn valid_values(&mut self, about: &About) -> Result<Done, DriverError> {
        let Some(field) = field_of(about) else { return self.nothing() };
        let cases: Vec<_> = self.contract.typical.iter().filter(|case| case.field == field).cloned().collect();
        let mut faults = self.typical_faults(&field, &cases)?;
        let Some(typical) = cases.first().map(|case| case.typical) else { return self.answered_after_fixture(faults) };
        self.ordinary_to_type(&field)?;
        let spec = self.field_spec(&field);
        self.down()?;
        let Some(spec) = spec else { return Ok(Done::of(faults)) };
        faults.extend(self.sweep_faults(&field, &spec, typical)?);
        Ok(Done::of(faults))
    }

    /// The typical values typed, each as a number and as a formula coming to it, making what the contract says.
    fn typical_faults(&mut self, field: &FieldKey, cases: &[FieldCase]) -> Result<Vec<PointFault>, DriverError> {
        let mut faults = Vec::new();
        for case in cases {
            for written in [Written::Number, Written::Formula] {
                let before = self.ordinary_to_type(field)?;
                let text = match written {
                    Written::Number => shown_text(self.field_spec(field).as_ref(), case.typical),
                    Written::Formula => formula_of(case.typical),
                };
                self.type_text(field, &text)?;
                self.typed_when_refused(Some(field))?;
                self.placed_and_applied(field, &before)?;
                self.down()?;
                faults.extend(outcome_faults(self.driver, &case.outcome, &before));
            }
        }
        Ok(faults)
    }

    /// Every number of the sweep of the field's spec typed: taken and built, or refused for what it would build, in
    /// words, never as a value out of range; two values that build a body the same to the last bit read as one.
    fn sweep_faults(
        &mut self,
        field: &FieldKey,
        spec: &ValueSpec,
        typical: f64,
    ) -> Result<Vec<PointFault>, DriverError> {
        let mut faults = Vec::new();
        let mut built: Vec<Built> = Vec::new();
        for swept in value_sweep(spec, typical) {
            let text = shown_text(Some(spec), swept.value);
            let typed = self.typed(field, &text)?;
            if self.refused_by_sweep(&typed) {
                faults.push(PointFault::ValueRefused { text });
            } else if self.tells_apart()
                && typed.applied == Applied::Changed
                && let Some(made) = self.made_now()
            {
                // every value taken gives a body of its own: two values that build a body the same to the last bit are
                // read as one; a measure within its slack would take two small radii of a rounding for one
                let now = Built { text, value: swept.value, made };
                let twin = |other: &&Built| other.text != now.text && other.made == now.made;
                if let Some(same) = built.iter().find(|other| twin(other) && !whole_turns(spec, [*other, &now])) {
                    faults.push(PointFault::SameBodyOfTwoValues { texts: vec![same.text.clone(), now.text.clone()] });
                }
                built.push(now);
            }
        }
        Ok(faults)
    }

    /// What the tool made, measured to tell two values apart; `None` where nothing of the kind stands.
    fn made_now(&mut self) -> Option<MadeNow> {
        if matches!(self.contract.node, Some(FeatureCode::Plane | FeatureCode::Axis | FeatureCode::Point)) {
            return last_datum_placed(self.driver).map(MadeNow::Datum);
        }
        measure_like(self.driver, &self.contract.result).map(MadeNow::Shape)
    }

    /// One number typed into the field after the ordinary clicks and applied: the refusal standing at the field,
    /// whether the document changed, and the refusals said.
    fn typed(&mut self, field: &FieldKey, text: &str) -> Result<Typed, DriverError> {
        let before = self.ordinary_for(field)?;
        self.type_text(field, text)?;
        let at_field = self.refusal_at_field(field);
        self.placed_and_applied(field, &before)?;
        let applied = if self.unchanged(&before).is_err() { Applied::Changed } else { Applied::Unchanged };
        let said = self.refusals(&before);
        self.down()?;
        Ok(Typed { at_field, applied, said })
    }

    /// THE ORDINARY USE UP TO THE VALUE of `field`: its clicks made, or, for a value typed before them
    /// ([`Run::typed_before_clicks`]), the tool taken alone.
    fn ordinary_to_type(&mut self, field: &FieldKey) -> Result<Snapshot, DriverError> {
        match self.placed_in(field, Setup::PLAIN)? {
            Some(before) => Ok(before),
            None => self.ordinary(),
        }
    }

    /// The tool taken on the contract's fixture built as `setup` says, no click made, where `field` is typed before
    /// the clicks; `None`, nothing built, where it is typed after them.
    fn placed_in(&mut self, field: &FieldKey, setup: Setup) -> Result<Option<Snapshot>, DriverError> {
        if !self.typed_before_clicks(field) {
            return Ok(None);
        }
        let before = self.fresh_fixture_in(Fixture::named(&self.contract.fixture)?, setup)?;
        self.take()?;
        Ok(Some(before))
    }

    /// Whether a person types `field` before the clicks: the click that places what the tool makes lays it and puts the
    /// tool down (the height of a text), or the field stands only while the shape is not laid (the sides of a polygon:
    /// laid by its last click, it is opened with fields of its own).
    fn typed_before_clicks(&self, field: &FieldKey) -> bool {
        let Flow::Drawing(Drawing { finish, .. }) = self.spec.flow else { return false };
        let while_new = Shown::When(Condition::Editing(EditingKind::New));
        finish == Finish::Placed || self.spec.field(field).is_some_and(|spec| spec.shown == while_new)
    }

    /// The value typed into `field` applied: by the clicks still to come, or by Enter.
    fn placed_and_applied(&mut self, field: &FieldKey, before: &Snapshot) -> Result<(), DriverError> {
        if self.typed_before_clicks(field) {
            let picks = self.picks_after_take();
            self.click_all(&picks)?;
        }
        self.apply(before)
    }

    /// THE USE A FIELD'S SWEEP IS TYPED AFTER: a field shown only in a mode is typed on the document the contract gives
    /// for that mode, with its clicks, where the field acts - the setback of a corner of three edges, which the one
    /// edge of the ordinary clicks has none of: every setback builds the same body there; any other field after the
    /// ordinary clicks.
    fn ordinary_for(&mut self, field: &FieldKey) -> Result<Snapshot, DriverError> {
        if let Some(case) = self.fixture_showing(field) {
            return self.on_fixture(&case);
        }
        let Some(mode) = self.named_by_command(field) else { return self.ordinary_to_type(field) };
        let before = self.fresh()?;
        self.take_named(&mode)?;
        let picks = self.picks_after_take();
        self.click_all(&picks)?;
        Ok(before)
    }

    /// The mode a field is shown in that no list offers, only a command of the tool names it (the angle of the circular
    /// pattern of components); `None` for every other field.
    fn named_by_command(&self, field: &FieldKey) -> Option<ModeIs> {
        let Some(Shown::When(condition)) = self.spec.field(field).map(|spec| &spec.shown) else { return None };
        self.command_mode(condition)
    }

    /// The mode a condition asks for that only a command of the tool names, other than the one a plain take stands in.
    fn command_mode(&self, condition: &Condition) -> Option<ModeIs> {
        match condition {
            Condition::Mode(mode) => {
                let spec = self.spec.mode(&mode.group)?;
                (spec.shown == Shown::ByCommand && spec.default != mode.choice).then(|| mode.clone())
            }
            Condition::All(all) => all.iter().find_map(|one| self.command_mode(one)),
            Condition::Any(_)
            | Condition::Switch(_)
            | Condition::Filled(_)
            | Condition::Empty(_)
            | Condition::Editing(_)
            | Condition::Fact(_)
            | Condition::Not(_) => None,
        }
    }

    /// The case of another document the sweep of `field` is typed on: the one that names it among its sweeps, else one
    /// whose mode or switch shows a field a fresh take hides; `None` for any other field or with no such case.
    fn fixture_showing(&self, field: &FieldKey) -> Option<FixtureCase> {
        if let Some(named) = self.contract.fixtures.iter().find(|case| case.setup.sweeps.contains(field)) {
            return Some(named.clone());
        }
        let Some(Shown::When(condition)) = self.spec.field(field).map(|spec| &spec.shown) else { return None };
        let fresh = usual::start_from_selection(self.spec, &ToolStart::nothing(Origin::Button));
        let reveal = condition.reveal(&fresh)?;
        if reveal.modes.is_empty() && reveal.switches.is_empty() {
            return None;
        }
        self.contract
            .fixtures
            .iter()
            .find(|case| {
                case.mode.as_ref().is_some_and(|mode| reveal.modes.contains(mode))
                    || case.setup.switch.as_ref().is_some_and(|switch| reveal.switches.contains(switch))
            })
            .cloned()
    }

    /// Whether a number of the sweep was refused when it should have been taken: refused as a value, or a change the
    /// contract makes made by none, with no words.
    fn refused_by_sweep(&self, typed: &Typed) -> bool {
        let as_value = typed.at_field == Some(RefusalKind::Value) || typed.said.contains(&RefusalKind::Value);
        as_value
            || (self.contract.result != Outcome::Unchanged
                && typed.applied == Applied::Unchanged
                && typed.said.is_empty())
    }

    /// Whether another number shows as another outcome: only a body, a sheet or a datum is measured with where it
    /// stands; a sketch,
    /// pieces and parts are counted, and the fields of a tool of tolerances alone (the recognition of a block's mesh:
    /// the same six planes at every value) rightly build the same.
    fn tells_apart(&self) -> bool {
        let changes = self.contract.result != Outcome::Unchanged;
        let tolerances = self.contract.skips.iter().any(|skip| skip.why == qymcad_tool::SkipWhy::TolerancesOnly);
        let bounded = matches!(self.contract.result, Outcome::Body(_) | Outcome::Sheet(_));
        changes && bounded && !tolerances
    }

    /// The fixture built and checked when a point has nothing of its own to type, with the faults found before.
    fn answered_after_fixture(&mut self, faults: Vec<PointFault>) -> Result<Done, DriverError> {
        if faults.is_empty() { self.nothing() } else { Ok(Done::of(faults)) }
    }

    /// EVERY BAD TEXT IS REFUSED AT THE FIELD: typed into it after the ordinary clicks (a field shown only in a mode
    /// after the clicks of the case of that mode), it stands refused at that field (an empty field waits for its
    /// value), and Enter keeps the tool in hand and the document as it was. The words of every refusal are held by the
    /// checks after every step: a refusal said with no words is a fault of the step.
    pub(super) fn invalid_values(&mut self, about: &About) -> Result<Done, DriverError> {
        let Some(field) = field_of(about) else { return self.nothing() };
        let typical = self.contract.typical.iter().find(|case| case.field == field).map_or(1.0, |case| case.typical);
        let naming = self.spec.field(&field).map(|spec| spec.naming);
        let before = self.ordinary_for(&field)?;
        let spec = self.field_spec(&field);
        let texts = naming.map(|naming| bad_texts(spec.as_ref(), naming, typical)).unwrap_or_default();
        self.reveal(&field)?;
        // a pick asked for before anything was typed (the edge a row goes along) is asked for still: the emptied field
        // waits behind it, and Enter makes nothing. A field typed before the clicks is asked for before them
        let asked_first = if self.typed_before_clicks(&field) { None } else { self.slot_waited_for() };
        // a tool that lays its draft in the document as it goes keeps what the last good value laid under a bad one
        let laid = if self.spec.preview == PreviewKind::Gesture { Snapshot::of(self.driver)? } else { before.clone() };
        let typed = BadTyped { field, laid, asked_first };
        let mut faults = Vec::new();
        for bad in &texts {
            faults.extend(self.bad_text(&typed, bad)?);
            if !self.in_hand() {
                break;
            }
        }
        self.down()?;
        // the tool given up, nothing of the bad numbers is left
        faults.extend(self.unchanged(&before).err());
        Ok(Done::of(faults))
    }

    /// ONE BAD TEXT TYPED AND APPLIED: refused at its field, the tool kept in hand and the document as it was. The field
    /// given back to the tool by being emptied ([`FieldDefault::Offered`]) neither waits nor is refused empty.
    fn bad_text(&mut self, typed: &BadTyped, bad: &BadText) -> Result<Vec<PointFault>, DriverError> {
        let BadTyped { field, laid, asked_first } = typed;
        if let Some(name) = &bad.named {
            self.name_field(field, name)?;
        }
        self.type_text(field, &bad.text)?;
        let empty = bad.kind == BadKind::Empty;
        let refused = self.stands_refused(field, bad);
        if empty && self.spec.field(field).is_some_and(|spec| spec.default == FieldDefault::Offered) {
            return Ok(unless(refused.then_some(PointFault::EmptiedNotGivenBack)));
        }
        let behind = empty && asked_first.is_some() && self.slot_waited_for() == *asked_first;
        let left = !behind && !refused;
        let mut faults = unless(left.then(|| PointFault::NotRefusedAtField { text: bad.text.clone() }));
        faults.extend(self.bad_applied(field, laid)?);
        if bad.named.is_some() && self.in_hand() {
            self.name_field(field, "")?;
        }
        Ok(faults)
    }

    /// A bad text applied as a person would, by Enter and by the clicks still to come of a field typed before them: the
    /// tool put down or the document changed is a fault.
    fn bad_applied(&mut self, field: &FieldKey, before: &Snapshot) -> Result<Vec<PointFault>, DriverError> {
        self.enter()?;
        if self.typed_before_clicks(field) && self.in_hand() {
            let picks = self.picks_after_take();
            self.click_all(&picks)?;
        }
        let mut faults = unless((!self.in_hand()).then_some(PointFault::NotInHand));
        faults.extend(self.unchanged(before).err());
        Ok(faults)
    }

    /// The slot the tool in hand waits for a pick of.
    fn slot_waited_for(&self) -> Option<qymcad_tool::SlotKey> {
        let waited = self.driver.harness().held(|tool| match &tool.stage {
            Stage::Waiting { wanted: Wanted::Slot(slot) } => Some(slot.clone()),
            Stage::Waiting { wanted: Wanted::Field(_) }
            | Stage::Refused { .. }
            | Stage::Checking { .. }
            | Stage::Ready { .. }
            | Stage::Applying { .. } => None,
        });
        waited.flatten()
    }

    /// Whether the tool in hand holds a bad text refused at its field: the check refused at that field, or, for an
    /// empty field, the draft waiting for its value.
    fn stands_refused(&self, field: &FieldKey, bad: &BadText) -> bool {
        let at = InputRef::Field(field.clone());
        self.driver
            .harness()
            .held(|tool| match tool.stage {
                Stage::Refused { at: standing, .. } => *standing == at,
                Stage::Waiting { wanted: Wanted::Field(waits) } => bad.kind == BadKind::Empty && waits == field,
                Stage::Waiting { wanted: Wanted::Slot(_) }
                | Stage::Checking { .. }
                | Stage::Ready { .. }
                | Stage::Applying { .. } => false,
            })
            .unwrap_or(false)
    }

    /// The cause of the refusal standing at a field of the tool in hand, if one stands there.
    fn refusal_at_field(&self, field: &FieldKey) -> Option<RefusalKind> {
        let at = InputRef::Field(field.clone());
        self.driver.harness().held(|tool| tool.refusal_at(&at).map(|refusal| RefusalKind::of(&refusal.cause))).flatten()
    }

    /// THE SPEC A FIELD OF THE TOOL IN HAND IS JUDGED BY, from the one place it is declared; `None` for a field the
    /// operation alone judges (the drive of a joint follows the kind of joint not chosen yet).
    pub(super) fn field_spec(&self, field: &FieldKey) -> Option<ValueSpec> {
        self.driver.field_spec(field)
    }

    /// A FIELD TAKES THE NAME OF A VALUE: on the contract's fixture with a named value made first, a formula over that
    /// name coming to the typical value builds what the typical number builds there.
    pub(super) fn by_parameter(&mut self, about: &About) -> Result<Done, DriverError> {
        let Some(field) = field_of(about) else { return self.nothing() };
        let Some(typical) = self.contract.typical.iter().find(|case| case.field == field).map(|case| case.typical)
        else {
            return self.nothing();
        };
        let Some(fixture) = self.own_fixture() else { return Ok(Done::Gap(Gap::NoContextFixture)) };
        let setup = Setup { place: Place::Root, parameter: Parameter::Named };
        let mut faults = Vec::new();
        let mut measured = Vec::new();
        for written in [Written::Number, Written::Formula] {
            let before = match self.placed_in(&field, setup)? {
                Some(before) => before,
                None => self.ordinary_in(fixture, setup)?,
            };
            let text = match written {
                Written::Number => shown_text(self.field_spec(&field).as_ref(), typical),
                Written::Formula => over_parameter(typical),
            };
            self.type_text(&field, &text)?;
            let at_field = self.refusal_at_field(&field);
            self.typed_when_refused(Some(&field))?;
            self.placed_and_applied(&field, &before)?;
            self.down()?;
            let applied = self.unchanged(&before).is_err() || self.contract.result == Outcome::Unchanged;
            if at_field.is_some() || !applied {
                faults.push(PointFault::ValueRefused { text });
                continue;
            }
            measured.extend(measure_like(self.driver, &self.contract.result));
        }
        if let [by_number, by_name] = measured.as_slice()
            && let Err(mismatches) = measures_agree(crate::Against { want: by_number, got: by_name })
        {
            faults.push(PointFault::ParameterNotFollowed { mismatches });
        }
        Ok(Done::of(faults))
    }

    /// A formula typed into the field stays a formula on the reopened record: the field typed after the clicks of the
    /// case that shows it, and shown again on the reopened tool as a person shows it (a rounding reopens by its radius,
    /// its chord shown by choosing the chord).
    pub(super) fn formula_kept(&mut self, about: &About) -> Result<Done, DriverError> {
        let Some(field) = field_of(about) else { return self.nothing() };
        let Some(typical) = self.contract.typical.iter().find(|case| case.field == field).map(|case| case.typical)
        else {
            return self.nothing();
        };
        let before = self.ordinary_for(&field)?;
        let formula = format!("{typical} + 0");
        self.type_text(&field, &formula)?;
        self.placed_and_applied(&field, &before)?;
        self.down()?;
        if self.spec.reopens.is_empty() {
            return Ok(Done::of(Vec::new()));
        }
        self.reopen()?;
        self.reveal(&field)?;
        let reopened = self.same_value_shown(&field);
        let text = self.driver.field_node(&reopened).ok().and_then(|node| node.value);
        self.down()?;
        Ok(Done::of(unless((!text.is_some_and(|text| text.contains('+'))).then_some(PointFault::FormulaLost))))
    }

    /// The field of the tool in hand that shows the value `field` gives: `field` itself where it is shown, else the one
    /// shown of the same value (the sides of a polygon typed while it is drawn stand in a field of the laid polygon).
    fn same_value_shown(&self, field: &FieldKey) -> FieldKey {
        let given = self.spec.field(field).map(|spec| spec.value.clone());
        let twin = self.driver.harness().held(|tool| {
            let shown = tool.shown_fields();
            let itself = shown.iter().any(|spec| spec.key == *field);
            shown.iter().find(|spec| !itself && Some(&spec.value) == given.as_ref()).map(|spec| spec.key.clone())
        });
        twin.flatten().unwrap_or_else(|| field.clone())
    }

    /// A NUMBER GIVEN TO ONE VALUE OF A SLOT, typed into that value's row of the box after the ordinary clicks, makes
    /// what the contract says.
    pub(super) fn item_values(&mut self, about: &About) -> Result<Done, DriverError> {
        let Some(case) = self.item_case(about) else { return self.nothing() };
        let before = self.ordinary()?;
        if let Some(mode) = &case.mode {
            self.mode(mode)?;
        }
        // the per-item field shown first as a person shows it (a span per edge stands only with the span ticked), then
        // the case's own switch
        self.reveal(&case.at.field)?;
        if let Some(switch) = &case.switch {
            self.switch(switch)?;
        }
        self.type_item_number(&case.at, case.typical)?;
        self.apply(&before)?;
        self.down()?;
        let faults = outcome_faults(self.driver, &case.outcome, &before);
        if !faults.is_empty() || self.spec.reopens.is_empty() {
            return Ok(Done::of(faults));
        }
        // reopened and applied again as it stands, the value of the one item is kept: the same outcome
        self.reopen()?;
        let entered = self.driver.enter();
        self.watched("Enter on the node reopened", StepKind::Edit, entered)?;
        self.down()?;
        Ok(Done::of(outcome_faults(self.driver, &case.outcome, &before)))
    }

    /// The case of the contract for the value of a slot `about` names, where its field is a field per value.
    fn item_case(&self, about: &About) -> Option<qymcad_tool::ItemCase> {
        let About::Item(at) = about else { return None };
        let case = self.contract.items.iter().find(|case| case.at == *at).cloned()?;
        let item_field = self.spec.field(&at.field).is_some_and(|spec| matches!(spec.value, FieldValue::PerItem(_)));
        item_field.then_some(case)
    }
}
