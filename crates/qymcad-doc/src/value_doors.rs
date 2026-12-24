//! The doors that check and write a value, a name or a parameter. Nothing else writes a [`Value`] or a name.
//!
//! [`check_value`] is what a field asks on every keystroke and what Apply asks: the typed input tried in place of the
//! stored one, worked out by the one scope algorithm of [`crate::evaluate`] and judged against the key's spec. A
//! value that would read itself, read a name without a number, fail to evaluate or fall outside its spec is refused
//! with that reason, and the document stays as it was. [`set_value`] is the same check, then the write.
//!
//! Names: one name belongs to one value. [`name_value`] gives a name (or renames a named value), [`rename`] moves a
//! name and rewrites every formula of the document that reads it, [`unname`] takes a name off; each refuses a name
//! held by another value and a name that would close a circle. [`add_param`] and [`remove_param`] keep the
//! parameters table; removing a parameter leaves the formulas that read it faulty, visible in
//! [`crate::Evaluation::faults`], rather than refusing.
//!
//! A value whose place may stand empty (a drive or a limit of a joint slot, a size of a sketch item left to the
//! geometry) is emptied by [`clear_value`].
//!
//! Every door that can refuse has a check door beside it ([`check_value`], [`check_name`], [`check_rename`],
//! [`check_unname`], [`check_add_param`], [`check_clear`]; [`check_values`] for several inputs judged together): the
//! same checks without the write, answering the same [`Refusal`], so an operation answers before Enter what Apply would
//! answer. Each writing door runs the same checks first.
//!
//! Every door writes through [`Edit`], so a door runs only inside an operation and its change is one undo step with
//! the rest of that operation.

use qymcad_value::{Ident, Rename};

use crate::evaluate::names::{name_of, name_taken, owner_of};
use crate::evaluate::table::Table;
use crate::evaluate::walk::{self, Slot, by_mut};
use crate::records::{ParamRec, SketchRec};
use crate::{
    AnyId, DatumValue, DocView, Edit, Id, Refusal, RefusalPlace, SketchItem, SketchItemValue, SpecSource, Value,
    ValueInput, ValueKey, ValueRefusal,
};

pub(crate) mod rewrite;

use rewrite::rewrite_everywhere;

/// A value written: where, and the number it has now.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueSet {
    /// Where.
    pub key: ValueKey,
    /// Its number, judged by its spec.
    pub number: f64,
}

/// What naming a value did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameValue {
    /// The value had no name and has this one now.
    Named,
    /// The value had another name: it was renamed, and every formula reading the old name follows.
    Renamed(Renamed),
    /// The value already had this name; nothing changed.
    Kept,
}

/// A rename done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Renamed {
    /// How many formulas of the document were rewritten to read the new name.
    pub formulas_rewritten: usize,
}

/// The number `input` would give the value under `key`, or why it is refused: the value is gone, the formula does not
/// parse into a number, it reads itself through a chain of names, it reads a name that has no number, or the number
/// is outside the key's spec. A literal that is not a finite number is refused by the spec.
///
/// # Errors
///
/// A [`Refusal`] placed at the key, with the [`ValueRefusal`] that says why.
pub fn check_value(
    view: &DocView<'_>,
    key: &ValueKey,
    input: &ValueInput,
    specs: &dyn SpecSource,
) -> Result<f64, Refusal> {
    match walk::slot(view, key) {
        Slot::Absent => return Err(ValueRefusal::NoSuchValue.at(key.clone())),
        Slot::Held(_) | Slot::Empty => {}
    }
    let mut table = Table::of(*view);
    table.set(key.clone(), input.clone());
    table.outcome(key, specs).map_err(|fault| fault.refusal().of_key(view, key).at(key.clone()))
}

/// A typed input proposed for the value under a key, one of several judged together by [`check_values`].
#[derive(Clone, Debug, PartialEq)]
pub struct ValueChange {
    /// Where.
    pub key: ValueKey,
    /// What is typed there.
    pub input: ValueInput,
}

/// The numbers several inputs would give their values, judged together, or why one is refused: every input is tried
/// in place of what is stored at once and the values are worked out in one pass, so a formula that reads another of
/// the changed values, directly or through a chain of names of the document, reads that value's new number. This is
/// what a change of several numbers of one record asks (a node reopened by its tool), where judging each input alone
/// would read the other numbers as they were. The answers come in the order of `changes`; a key given twice takes its
/// last input.
///
/// # Errors
///
/// The first change, in the order given, that [`check_value`] would refuse once the others are in place, placed at its
/// key.
pub fn check_values(
    view: &DocView<'_>,
    changes: &[ValueChange],
    specs: &dyn SpecSource,
) -> Result<Vec<ValueSet>, Refusal> {
    if let Some(absent) = changes.iter().find(|c| matches!(walk::slot(view, &c.key), Slot::Absent)) {
        return Err(ValueRefusal::NoSuchValue.at(absent.key.clone()));
    }
    let mut table = Table::of(*view);
    for change in changes {
        table.set(change.key.clone(), change.input.clone());
    }
    let keys: Vec<ValueKey> = changes.iter().map(|c| c.key.clone()).collect();
    let outcomes = table.outcomes(&keys, specs);
    keys.into_iter()
        .zip(outcomes)
        .map(|(key, outcome)| match outcome {
            Ok(number) => Ok(ValueSet { key, number }),
            Err(fault) => Err(fault.refusal().of_key(view, &key).at(key.clone())),
        })
        .collect()
}

/// Writes `input` under `key` after [`check_value`] takes it. An empty slot (a free joint slot, an ellipse size left to
/// the geometry) is filled.
///
/// # Errors
///
/// The refusal of [`check_value`]; nothing is written.
pub fn set_value(
    edit: &mut Edit<'_>,
    key: ValueKey,
    input: &ValueInput,
    specs: &dyn SpecSource,
) -> Result<ValueSet, Refusal> {
    let number = check_value(&edit.view(), &key, input, specs)?;
    write(edit, &key, input)?;
    Ok(ValueSet { key, number })
}

/// Whether the value under `key` may be cleared, with the refusal [`clear_value`] would answer: the check of that
/// door without the write. A place already empty passes: clearing it does nothing.
///
/// # Errors
///
/// The key holds no place ([`ValueRefusal::NoSuchValue`]); the place is one its record cannot stand without
/// ([`ValueRefusal::NotClearable`]).
pub fn check_clear(view: &DocView<'_>, key: &ValueKey) -> Result<(), Refusal> {
    match walk::slot(view, key) {
        Slot::Absent => Err(ValueRefusal::NoSuchValue.at(key.clone())),
        Slot::Empty => Ok(()),
        Slot::Held(_) if clearable(key) => Ok(()),
        Slot::Held(_) => Err(ValueRefusal::NotClearable.at(key.clone())),
    }
}

/// Clears the value under `key` after [`check_clear`] takes it: a drive of a joint slot left free, a limit taken off,
/// a size or a turn of a sketch item left to the geometry. A name given to the value is taken off with it, so a
/// formula reading the name turns faulty, as when a name is taken off ([`unname`]), instead of reading a value that
/// is gone.
///
/// # Errors
///
/// The refusal of [`check_clear`]; nothing is written.
pub fn clear_value(edit: &mut Edit<'_>, key: &ValueKey) -> Result<(), Refusal> {
    check_clear(&edit.view(), key)?;
    // a place that reads the geometry keeps its name: emptied, it stands as a reference the name reads
    if !reads_geometry(key)
        && let Some(name) = name_of(edit.view().as_view(), key)
    {
        edit.names().take(&name);
    }
    let emptied = match key {
        ValueKey::Joint(at) => match edit.joints().get_mut(at.joint) {
            Some(joint) => empty(walk::role_mut(joint.slots.get_mut(at.slot), at.role)),
            None => Written::No,
        },
        ValueKey::SketchItem(at) => match edit.sketches().get_mut(at.sketch) {
            Some(sketch) => empty_item(sketch, at),
            None => Written::No,
        },
        ValueKey::Param(_)
        | ValueKey::Dimension(_)
        | ValueKey::Feature(_)
        | ValueKey::Datum(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_)
        | ValueKey::CompPattern(_) => Written::No,
    };
    match emptied {
        Written::Yes => Ok(()),
        Written::No => Err(ValueRefusal::NoSuchValue.at(key.clone())),
    }
}

/// Whether the place of `key` reads the geometry where it stands empty: a turn of a polygon, a size or a turn of an
/// ellipse ([`SketchRec::measured`]). Such a place emptied stands as a reference: it keeps its name, a name may be
/// given to it, and the name reads what the points measure.
#[must_use]
pub fn reads_geometry(key: &ValueKey) -> bool {
    match key {
        ValueKey::SketchItem(at) => match at.item {
            SketchItem::PolygonTurn(_)
            | SketchItem::EllipseWidth(_)
            | SketchItem::EllipseHeight(_)
            | SketchItem::EllipseTurn(_) => true,
            SketchItem::Pattern(_) | SketchItem::TextHeight(_) | SketchItem::PolygonSides(_) => false,
        },
        ValueKey::Param(_)
        | ValueKey::Dimension(_)
        | ValueKey::Feature(_)
        | ValueKey::Datum(_)
        | ValueKey::Joint(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_)
        | ValueKey::CompPattern(_) => false,
    }
}

/// Whether the place of `key` may stand empty: a drive or a limit of a joint slot, a turn of a polygon, a size or a
/// turn of an ellipse. The one list [`check_clear`] and [`clear_value`] read.
fn clearable(key: &ValueKey) -> bool {
    match key {
        ValueKey::Joint(_) => true,
        ValueKey::SketchItem(at) => match at.item {
            SketchItem::PolygonTurn(_)
            | SketchItem::EllipseWidth(_)
            | SketchItem::EllipseHeight(_)
            | SketchItem::EllipseTurn(_) => true,
            SketchItem::Pattern(_) | SketchItem::TextHeight(_) | SketchItem::PolygonSides(_) => false,
        },
        ValueKey::Param(_)
        | ValueKey::Dimension(_)
        | ValueKey::Feature(_)
        | ValueKey::Datum(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_)
        | ValueKey::CompPattern(_) => false,
    }
}

/// Empties a place that may stand empty.
fn empty(place: &mut Option<Value>) -> Written {
    *place = None;
    Written::Yes
}

/// Empties the place of a sketch item that may stand empty; [`Written::No`] for an item gone or one whose place may
/// not stand empty.
fn empty_item(sketch: &mut SketchRec, at: &SketchItemValue) -> Written {
    let item = at.item;
    let place = match item {
        SketchItem::PolygonTurn(figure) => {
            sketch.figures.map_mut_at(figure).get_mut(&figure).and_then(walk::polygon_turn_mut)
        }
        SketchItem::EllipseWidth(entity) | SketchItem::EllipseHeight(entity) | SketchItem::EllipseTurn(entity) => {
            sketch.entities.map_mut_at(entity).get_mut(&entity).and_then(|entity| walk::ellipse_mut(entity, item))
        }
        SketchItem::Pattern(_) | SketchItem::TextHeight(_) | SketchItem::PolygonSides(_) => None,
    };
    place.map_or(Written::No, empty)
}

/// Whether `name` may be given to the value under `key`, with the refusal [`name_value`] would answer: the check of
/// that door without the write, so a field can answer before Enter. Naming a value that has a name is a rename and is
/// checked as [`check_rename`] checks it.
///
/// # Errors
///
/// The refusals of [`name_value`].
pub fn check_name(view: &DocView<'_>, key: &ValueKey, name: &Ident) -> Result<(), Refusal> {
    plan_name(*view, key, name).map(drop)
}

/// Whether `name` is free, so a value not made yet (the number of a node a tool is about to make) may take it: the
/// part of the check of [`name_value`] that needs no value to exist. The rest of that check (a name closing a circle)
/// runs when the value is named, inside the same edit that makes it.
///
/// # Errors
///
/// A parameter or a value holds the name ([`ValueRefusal::NameTaken`]), placed at the request as a whole.
pub fn check_free_name(view: &DocView<'_>, name: &Ident) -> Result<(), Refusal> {
    match owner_of(*view, name) {
        Some(holder) => Err(name_taken(*view, name, &holder).whole()),
        None => Ok(()),
    }
}

/// Gives `name` to the value under `key`. A value that has a name already is renamed ([`rename`]), so a value never
/// holds two names; a parameter is always named, so naming one renames it.
///
/// # Errors
///
/// The key holds no value ([`ValueRefusal::NoSuchValue`]); another value holds the name
/// ([`ValueRefusal::NameTaken`]); the name would close a circle: a formula reads it while nobody holds it, and the
/// value's own formula reads that one back ([`ValueRefusal::Circle`]). Nothing is written.
pub fn name_value(edit: &mut Edit<'_>, key: ValueKey, name: Ident) -> Result<NameValue, Refusal> {
    let plan = plan_name(edit.view().as_view(), &key, &name)?;
    match plan {
        NamePlan::Kept => Ok(NameValue::Kept),
        NamePlan::Rename(names) => move_name(edit, &key, &names).map(NameValue::Renamed),
        NamePlan::Give => {
            edit.names().give(name, key);
            Ok(NameValue::Named)
        }
    }
}

/// What naming a value comes to, decided before anything is written.
enum NamePlan {
    /// The value holds the name already.
    Kept,
    /// The value is named for the first time.
    Give,
    /// The value has a name: it moves.
    Rename(Rename),
}

/// The checks of [`name_value`], and what the naming comes to when they pass: the one place both the check door and
/// the writing door read them from.
fn plan_name(view: DocView<'_>, key: &ValueKey, name: &Ident) -> Result<NamePlan, Refusal> {
    match walk::slot(&view, key) {
        Slot::Absent => return Err(ValueRefusal::NoSuchValue.at(key.clone())),
        Slot::Empty if !reads_geometry(key) => return Err(ValueRefusal::NoSuchValue.at(key.clone())),
        Slot::Empty | Slot::Held(_) => {}
    }
    match owner_of(view, name) {
        Some(owner) if owner == *key => return Ok(NamePlan::Kept),
        Some(holder) => return Err(name_taken(view, name, &holder).at(key.clone())),
        None => {}
    }
    if let Some(from) = name_of(view, key) {
        let names = Rename { from, to: name.clone() };
        check_rename(&view, &names)?;
        return Ok(NamePlan::Rename(names));
    }
    let mut table = Table::of(view);
    table.name(name.clone(), key.clone());
    match table.circle_through(key) {
        Some(chain) => Err(ValueRefusal::Circle { chain }.at(key.clone())),
        None => Ok(NamePlan::Give),
    }
}

/// Whether the name `rename.from` may move to `rename.to`, with the refusal [`rename`] would answer: the check of that
/// door without the write. A rename to the same name passes: it does nothing.
///
/// # Errors
///
/// The refusals of [`rename`].
pub fn check_rename(view: &DocView<'_>, rename: &Rename) -> Result<(), Refusal> {
    if rename.from == rename.to {
        return Ok(());
    }
    let view = *view;
    let Some(key) = owner_of(view, &rename.from) else {
        return Err(ValueRefusal::NoSuchValue.whole());
    };
    if let Some(holder) = owner_of(view, &rename.to) {
        return Err(name_taken(view, &rename.to, &holder).at(key.clone()));
    }
    let mut table = Table::of(view);
    let before = table.circle_through(&key);
    table.rename(rename);
    match table.circle_through(&key) {
        Some(chain) if before.is_none() => Err(ValueRefusal::Circle { chain }.at(key.clone())),
        Some(_) | None => Ok(()),
    }
}

/// Moves the name `rename.from` to `rename.to` and rewrites every formula of the document that reads it, so nothing
/// is left reading a name that no longer exists. The values do not change. A rename to the same name does nothing.
///
/// Reported behaviour: the name of a parameter was edited in place on every keystroke with no update of the formulas,
/// so renaming `w` left `w*2+5` all over the document reading a name nobody held.
///
/// # Errors
///
/// No value holds `rename.from` ([`ValueRefusal::NoSuchValue`]); another value holds `rename.to`
/// ([`ValueRefusal::NameTaken`]); the rename would close a circle ([`ValueRefusal::Circle`]): a formula reads the new
/// name while nobody holds it, and the renamed value's own formula reads that one back. A value that already reads
/// itself may still be renamed: the rename closes nothing new. Nothing is written.
pub fn rename(edit: &mut Edit<'_>, rename: &Rename) -> Result<Renamed, Refusal> {
    check_rename(&edit.view(), rename)?;
    if rename.from == rename.to {
        return Ok(Renamed { formulas_rewritten: 0 });
    }
    let owner = owner_of(edit.view().as_view(), &rename.from);
    let Some(key) = owner else {
        return Err(ValueRefusal::NoSuchValue.whole());
    };
    move_name(edit, &key, rename)
}

/// Moves a name of the value under `key` and rewrites the formulas reading it, the checks of [`check_rename`] passed.
fn move_name(edit: &mut Edit<'_>, key: &ValueKey, rename: &Rename) -> Result<Renamed, Refusal> {
    match key {
        ValueKey::Param(id) => {
            let mut params = edit.params();
            let Some(param) = params.get_mut(*id) else {
                return Err(ValueRefusal::NoSuchValue.at(key.clone()));
            };
            param.name = rename.to.clone();
        }
        ValueKey::Dimension(_)
        | ValueKey::Feature(_)
        | ValueKey::Datum(_)
        | ValueKey::Joint(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_)
        | ValueKey::SketchItem(_)
        | ValueKey::CompPattern(_) => {
            let _named = edit.names().rename(&rename.from, rename.to.clone());
        }
    }
    let formulas_rewritten = rewrite_everywhere(edit, rename)?;
    Ok(Renamed { formulas_rewritten })
}

/// Whether `name` may be taken off the value that holds it, with the refusal [`unname`] would answer.
///
/// # Errors
///
/// The refusals of [`unname`].
pub fn check_unname(view: &DocView<'_>, name: &Ident) -> Result<(), Refusal> {
    match owner_of(*view, name) {
        None => Err(ValueRefusal::NoSuchValue.whole()),
        Some(ValueKey::Param(id)) => {
            Err((ValueRefusal::ParamKeepsName { name: name.clone() }).placed(RefusalPlace::Record(AnyId::Param(id))))
        }
        Some(
            ValueKey::Dimension(_)
            | ValueKey::Feature(_)
            | ValueKey::Datum(_)
            | ValueKey::Joint(_)
            | ValueKey::Connector(_)
            | ValueKey::Relation(_)
            | ValueKey::SketchItem(_)
            | ValueKey::CompPattern(_),
        ) => Ok(()),
    }
}

/// Takes `name` off the value that holds it. Formulas reading the name stay as written and turn faulty
/// ([`qymcad_value::ExprError::UnknownName`]) until the name is given again: a removed name is not silently replaced
/// by a number.
///
/// # Errors
///
/// No value holds `name` ([`ValueRefusal::NoSuchValue`]), or a parameter holds it: a parameter keeps its name and is
/// removed by [`remove_param`] instead ([`ValueRefusal::ParamKeepsName`]).
pub fn unname(edit: &mut Edit<'_>, name: &Ident) -> Result<(), Refusal> {
    check_unname(&edit.view(), name)?;
    edit.names().take(name);
    Ok(())
}

/// Whether a global parameter named `name` holding `value` may be added, with the refusal [`add_param`] would answer:
/// the check of that door without the write. The value is tried under a parameter id past every id of the document,
/// one no record holds; the refusal is placed at the request as a whole, since the parameter has no key until it is
/// added.
///
/// # Errors
///
/// The refusals of [`add_param`].
pub fn check_add_param(
    view: &DocView<'_>,
    name: &Ident,
    value: &ValueInput,
    specs: &dyn SpecSource,
) -> Result<(), Refusal> {
    let view = *view;
    if let Some(holder) = owner_of(view, name) {
        return Err(name_taken(view, name, &holder).whole());
    }
    let trial = view.doc().greatest_id().map_or(1, |greatest| greatest.saturating_add(1));
    let key = ValueKey::Param(Id::from_raw(trial));
    let mut table = Table::of(view);
    table.set(key.clone(), value.clone());
    table.name(name.clone(), key.clone());
    table.outcome(&key, specs).map(drop).map_err(|fault| fault.refusal().whole())
}

/// Adds a global parameter named `name` holding `value`, checked as [`set_value`] checks a value: it may not read
/// itself, read a name without a number or fall outside the parameter spec.
///
/// # Errors
///
/// Another value holds the name ([`ValueRefusal::NameTaken`]), or the value is refused as [`check_value`] refuses it;
/// placed at the request as a whole ([`check_add_param`]). Nothing is written.
pub fn add_param(
    edit: &mut Edit<'_>,
    name: Ident,
    value: ValueInput,
    specs: &dyn SpecSource,
) -> Result<Id<ParamRec>, Refusal> {
    check_add_param(&edit.view(), &name, &value, specs)?;
    let id = edit.new_id::<ParamRec>();
    edit.params()
        .insert(ParamRec { id, name, value: Value::typed(value), comment: String::new() })
        .map_err(Refusal::from)
}

/// Removes a global parameter. The formulas that read it are not refused and not rewritten: they turn faulty
/// ([`crate::ValueFault::Expr`] with the unknown name) and show in [`crate::Evaluation::faults`] until the name is
/// given again.
///
/// # Errors
///
/// The parameter does not exist ([`ValueRefusal::NoSuchValue`]).
pub fn remove_param(edit: &mut Edit<'_>, param: Id<ParamRec>) -> Result<(), Refusal> {
    match edit.params().remove(param) {
        Some(_) => Ok(()),
        None => Err(ValueRefusal::NoSuchValue.at(ValueKey::Param(param))),
    }
}

/// Whether a write found its place.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Written {
    /// The value was written.
    Yes,
    /// The record or the field was not there.
    No,
}

/// Writes `input` into the place a walk hands out under `wanted`.
fn set_in<F: PartialEq + Copy>(
    wanted: F,
    input: &ValueInput,
    walk: impl FnOnce(&mut dyn FnMut(F, &mut Value)),
) -> Written {
    let mut written = Written::No;
    walk(&mut |field, value| {
        if field == wanted {
            value.set(input.clone());
            written = Written::Yes;
        }
    });
    written
}

/// Writes `input` into a place that may be empty: the stored value is replaced, an empty place is filled.
fn fill(place: &mut Option<Value>, input: &ValueInput) -> Written {
    match place {
        Some(value) => value.set(input.clone()),
        None => *place = Some(Value::typed(input.clone())),
    }
    Written::Yes
}

/// Writes `input` under `key`, the check already done.
fn write(edit: &mut Edit<'_>, key: &ValueKey, input: &ValueInput) -> Result<(), Refusal> {
    let written = match key {
        ValueKey::Param(id) => match edit.params().get_mut(*id) {
            Some(param) => {
                param.value.set(input.clone());
                Written::Yes
            }
            None => Written::No,
        },
        ValueKey::Dimension(at) => match edit.sketches().get_mut(at.sketch) {
            Some(sketch) => {
                match sketch
                    .constraints
                    .map_mut_at(at.constraint)
                    .get_mut(&at.constraint)
                    .and_then(|c| c.dimension.as_mut())
                {
                    Some(dimension) => {
                        dimension.value.set(input.clone());
                        Written::Yes
                    }
                    None => Written::No,
                }
            }
            None => Written::No,
        },
        ValueKey::Feature(at) => {
            let kind = edit.view().node(at.node).map(|node| node.kind.clone());
            match kind {
                Some(mut kind) => {
                    let written = set_in(at.field, input, |f| by_mut::feature_values(&mut kind, f));
                    if written == Written::Yes {
                        edit.timeline().replace_kind(at.node, kind)?;
                    }
                    written
                }
                None => Written::No,
            }
        }
        ValueKey::Datum(DatumValue::Plane { datum, field }) => match edit.planes().get_mut(*datum) {
            Some(plane) => set_in(*field, input, |f| by_mut::plane_values(plane, f)),
            None => Written::No,
        },
        ValueKey::Datum(DatumValue::Point { datum, field }) => match edit.points().get_mut(*datum) {
            Some(point) => set_in(*field, input, |f| by_mut::point_values(point, f)),
            None => Written::No,
        },
        ValueKey::Datum(DatumValue::Axis { datum, field }) => match edit.axes().get_mut(*datum) {
            Some(axis) => set_in(*field, input, |f| by_mut::axis_values(axis, f)),
            None => Written::No,
        },
        ValueKey::Joint(at) => match edit.joints().get_mut(at.joint) {
            Some(joint) => fill(walk::role_mut(joint.slots.get_mut(at.slot), at.role), input),
            None => Written::No,
        },
        ValueKey::Connector(at) => match edit.connectors().get_mut(at.connector) {
            Some(connector) => set_in(at.field, input, |f| by_mut::connector_values(connector, f)),
            None => Written::No,
        },
        ValueKey::Relation(id) => match edit.relations().get_mut(*id) {
            Some(relation) => {
                relation.ratio.set(input.clone());
                Written::Yes
            }
            None => Written::No,
        },
        ValueKey::SketchItem(at) => match edit.sketches().get_mut(at.sketch) {
            Some(sketch) => write_sketch_item(sketch, at, input),
            None => Written::No,
        },
        ValueKey::CompPattern(at) => match edit.comp_patterns().get_mut(at.pattern) {
            Some(pattern) => set_in(at.field, input, |f| by_mut::comp_pattern_values(pattern, f)),
            None => Written::No,
        },
    };
    match written {
        Written::Yes => Ok(()),
        Written::No => Err(ValueRefusal::NoSuchValue.at(key.clone())),
    }
}

/// Writes `input` into a number of a sketch item.
fn write_sketch_item(sketch: &mut SketchRec, at: &SketchItemValue, input: &ValueInput) -> Written {
    let item = at.item;
    match item {
        SketchItem::Pattern(number) => match sketch.patterns.map_mut_at(number.pattern).get_mut(&number.pattern) {
            Some(pattern) => set_in(item, input, |f| by_mut::pattern_values(pattern, f)),
            None => Written::No,
        },
        SketchItem::TextHeight(text) => match sketch.texts.map_mut_at(text).get_mut(&text) {
            Some(text) => set_in(item, input, |f| by_mut::text_values(text, f)),
            None => Written::No,
        },
        SketchItem::PolygonSides(figure) => match sketch.figures.map_mut_at(figure).get_mut(&figure) {
            Some(figure) => set_in(item, input, |f| by_mut::figure_values(figure, f)),
            None => Written::No,
        },
        SketchItem::PolygonTurn(figure) => {
            match sketch.figures.map_mut_at(figure).get_mut(&figure).and_then(walk::polygon_turn_mut) {
                Some(turn) => fill(turn, input),
                None => Written::No,
            }
        }
        SketchItem::EllipseWidth(entity) | SketchItem::EllipseHeight(entity) | SketchItem::EllipseTurn(entity) => {
            match sketch.entities.map_mut_at(entity).get_mut(&entity).and_then(|entity| walk::ellipse_mut(entity, item))
            {
                Some(size) => fill(size, input),
                None => Written::No,
            }
        }
    }
}
