//! THE VALUES OF A FIELD, typed through the window: its range swept (each number of [`value_sweep`] builds, or is
//! refused in words for what it would build and never as a value, and no two numbers taken build the same body), every
//! bad text of [`bad_texts`] refused at the field and Enter refused with the tool kept, a formula over a named value
//! building what its number builds, a formula kept a formula on the record reopened, and the number given to one value
//! of a slot.

use qymcad_tool::{
    About, BadKind, BadText, FieldCase, FieldKey, FieldValue, FixtureCase, InputRef, Origin, Outcome, RefusalKind,
    Shown, Stage, ToolStart, Wanted, bad_texts, number_text, shown_text, usual, value_sweep,
};
use qymcad_value::ValueSpec;

use super::flow::{Run, outcome_faults};
use super::points::{Done, field_of, unless};
use super::{Gap, PointFault};
use crate::check::{Snapshot, StepKind};
use crate::error::DriverError;
use crate::fixture::{PARAMETER, PARAMETER_VALUE, Parameter, Place, Setup};
use crate::measure::{measure_like, measures_agree};

/// Whether typing a value changed the document.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Applied {
    /// It did.
    Changed,
    /// It did not.
    Unchanged,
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
    /// What it built, measured as the contract's result is.
    made: Outcome,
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
        self.ordinary()?;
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
                let before = self.ordinary()?;
                let text = match written {
                    Written::Number => shown_text(self.field_spec(field).as_ref(), case.typical),
                    Written::Formula => formula_of(case.typical),
                };
                self.type_text(field, &text)?;
                self.apply(&before)?;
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
                && let Some(made) = measure_like(self.driver, &self.contract.result)
            {
                // every value taken gives a body of its own: two values that build a body the same to the last bit are
                // read as one; a measure within its slack would take two small radii of a rounding for one
                if let Some(same) = built.iter().find(|other| other.text != text && other.made == made) {
                    faults.push(PointFault::SameBodyOfTwoValues { texts: vec![same.text.clone(), text.clone()] });
                }
                built.push(Built { text, made });
            }
        }
        Ok(faults)
    }

    /// One number typed into the field after the ordinary clicks and applied: the refusal standing at the field,
    /// whether the document changed, and the refusals said.
    fn typed(&mut self, field: &FieldKey, text: &str) -> Result<Typed, DriverError> {
        let before = self.ordinary_for(field)?;
        self.type_text(field, text)?;
        let at_field = self.refusal_at_field(field);
        self.apply(&before)?;
        let applied = if self.unchanged(&before).is_err() { Applied::Changed } else { Applied::Unchanged };
        let said = self.refusals(&before);
        self.down()?;
        Ok(Typed { at_field, applied, said })
    }

    /// THE USE A FIELD'S SWEEP IS TYPED AFTER: a field shown only in a mode is typed on the document the contract gives
    /// for that mode, with its clicks, where the field acts - the setback of a corner of three edges, which the one
    /// edge of the ordinary clicks has none of: every setback builds the same body there; any other field after the
    /// ordinary clicks.
    fn ordinary_for(&mut self, field: &FieldKey) -> Result<Snapshot, DriverError> {
        let Some(case) = self.fixture_showing(field) else { return self.ordinary() };
        self.on_fixture(&case)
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

    /// Whether another number shows as another outcome: only a body or a sheet is measured with its bounds; a sketch,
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

    /// EVERY BAD TEXT IS REFUSED AT THE FIELD: typed into it after the ordinary clicks, it stands refused at that field
    /// (an empty field waits for its value), and Enter keeps the tool in hand and the document as it was. The words of
    /// every refusal are held by the checks after every step: a refusal said with no words is a fault of the step.
    pub(super) fn invalid_values(&mut self, about: &About) -> Result<Done, DriverError> {
        let Some(field) = field_of(about) else { return self.nothing() };
        let typical = self.contract.typical.iter().find(|case| case.field == field).map_or(1.0, |case| case.typical);
        let naming = self.spec.field(&field).map(|spec| spec.naming);
        let before = self.ordinary()?;
        let spec = self.field_spec(&field);
        let texts = naming.map(|naming| bad_texts(spec.as_ref(), naming, typical)).unwrap_or_default();
        let mut faults = Vec::new();
        for bad in &texts {
            if let Some(name) = &bad.named {
                self.name_field(&field, name)?;
            }
            self.type_text(&field, &bad.text)?;
            if !self.stands_refused(&field, bad) {
                faults.push(PointFault::NotRefusedAtField { text: bad.text.clone() });
            }
            self.enter()?;
            faults.extend(unless((!self.in_hand()).then_some(PointFault::NotInHand)));
            faults.extend(self.unchanged(&before).err());
            if !self.in_hand() {
                break;
            }
            if bad.named.is_some() {
                self.name_field(&field, "")?;
            }
        }
        self.down()?;
        Ok(Done::of(faults))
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
            let before = self.ordinary_in(fixture, setup)?;
            let text = match written {
                Written::Number => shown_text(self.field_spec(&field).as_ref(), typical),
                Written::Formula => over_parameter(typical),
            };
            self.type_text(&field, &text)?;
            let at_field = self.refusal_at_field(&field);
            self.apply(&before)?;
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

    /// A formula typed into the field stays a formula on the reopened record.
    pub(super) fn formula_kept(&mut self, about: &About) -> Result<Done, DriverError> {
        let Some(field) = field_of(about) else { return self.nothing() };
        let Some(typical) = self.contract.typical.iter().find(|case| case.field == field).map(|case| case.typical)
        else {
            return self.nothing();
        };
        let before = self.ordinary()?;
        let formula = format!("{typical} + 0");
        self.type_text(&field, &formula)?;
        self.apply(&before)?;
        self.down()?;
        if self.spec.reopens.is_empty() {
            return Ok(Done::of(Vec::new()));
        }
        self.reopen()?;
        let caption = self
            .driver
            .harness()
            .held(|tool| {
                tool.shown_fields().iter().find(|spec| spec.key == field).map(|spec| tool.derived.field_words(spec))
            })
            .flatten();
        let words = caption.map(|caption| self.driver.harness().say(&caption));
        let text = words.and_then(|words| self.driver.field_at_geometry(&words)).and_then(|node| node.value);
        self.down()?;
        Ok(Done::of(unless((!text.is_some_and(|text| text.contains('+'))).then_some(PointFault::FormulaLost))))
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
