//! THE NAMES A SUBTREE TAKES WITH IT INTO ANOTHER DOCUMENT: the names given to its own values and the parameters its
//! formulas read, through any chain of formulas. Without them a copy put in elsewhere holds formulas over names nobody
//! gives there. The one job owned here: which names a subtree reads ([`carried_values`]), and how they are put into a
//! document that has names of its own ([`rename_taken`], [`put_values`]).
//!
//! Names are one scope of a document. A name taken where the subtree is put is numbered (`w` -> `w_2`) and the
//! formulas of the subtree read the new one; it is never made one with the name standing there, even of an equal
//! number: a change of one would then change a part that never read it.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_value::{Formula, Ident, Quantity, Rename};

use super::Graft;
use crate::document::NameGiven;
use crate::evaluate::names::owner_of;
use crate::evaluate::walk::{self, by_mut};
use crate::evaluate::{Evaluation, stored_value};
use crate::name::apart::apart_by;
use crate::path::value_record;
use crate::records::ParamRec;
use crate::value_doors::rewrite::{kept_formulas, rewrite, rewrite_kept};
use crate::{DocView, Edit, IdMap, Refusal, SketchItemValue, Value, ValueInput, ValueKey};

/// A parameter a subtree reads: it takes its id where it is put.
#[derive(Clone, Debug, PartialEq)]
struct CarriedParam {
    name: Ident,
    value: Value,
    comment: String,
}

/// The names a subtree takes with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct CarriedValues {
    /// The names given to values of its own records.
    given: Vec<NameGiven>,
    /// The parameters its formulas read; the named value of a record left outside is one of them ([`param_under`]).
    params: Vec<CarriedParam>,
    /// The names its formulas read that its document gives to nothing.
    nobodys: Vec<Ident>,
}

/// The document a subtree is read out of, with the number of every value of it.
#[derive(Clone, Copy)]
pub(super) struct ReadFrom<'a> {
    /// The document.
    pub(super) view: DocView<'a>,
    /// Its values evaluated.
    pub(super) evaluation: &'a Evaluation,
}

/// The formula of a stored value, if it holds one.
fn formula_of(value: &Value) -> Option<&Formula> {
    match value.input() {
        ValueInput::Formula(formula) => Some(formula),
        ValueInput::Literal(_) => None,
    }
}

/// The value under `key` as it is typed; of a size a sketch leaves to its geometry, what its points measure.
fn typed_under(view: DocView<'_>, key: &ValueKey) -> Option<Value> {
    if let Some(value) = stored_value(&view, key) {
        return Some(value.clone());
    }
    let ValueKey::SketchItem(SketchItemValue { sketch, item }) = key else { return None };
    view.sketches().get(*sketch)?.measured(*item).map(Value::literal)
}

/// What stands under `name` in the document, as a parameter to take along. The formula of a named value that is no
/// parameter goes with it only where a parameter reads the same number from it: a parameter measures nothing, so it
/// refuses the `deg` of an angle, and it does not round to the whole number of a count. Else the number goes.
fn param_under(from: ReadFrom<'_>, name: &Ident) -> Option<CarriedParam> {
    let ReadFrom { view, evaluation } = from;
    let key = owner_of(view, name)?;
    let typed = typed_under(view, &key)?;
    if let ValueKey::Param(id) = &key {
        let comment = view.params().get(*id).map(|param| param.comment.clone()).unwrap_or_default();
        return Some(CarriedParam { name: name.clone(), value: typed, comment });
    }
    let read = typed.input().number_for(Quantity::Plain, evaluation).ok();
    let value = match evaluation.number(&key) {
        Ok(number) if read.is_none_or(|read| read.to_bits() != number.to_bits()) => Value::literal(number),
        Ok(_) | Err(_) => typed,
    };
    Some(CarriedParam { name: name.clone(), value, comment: String::new() })
}

/// THE NAMES THE SUBTREE `graft` READS OUT OF ITS DOCUMENT: a parameter no formula of it reads stays behind, and so
/// does whatever stands under a name the document itself does not know: the name alone is kept, so that where the
/// subtree is put it is not read as a name standing there.
pub(super) fn carried_values(from: ReadFrom<'_>, graft: &Graft) -> CarriedValues {
    let view = from.view;
    let carried = super::carried_ids(graft);
    let inside = |key: &ValueKey| value_record(key).is_some_and(|record| carried.contains(&record));
    let given: Vec<NameGiven> = view.names().given().iter().filter(|one| inside(&one.key)).cloned().collect();
    let stored = walk::every(&view);
    let own = stored.iter().filter(|keyed| inside(&keyed.key)).filter_map(|keyed| formula_of(keyed.value));
    let mut waiting: Vec<Ident> =
        own.chain(graft.sketches.iter().flat_map(kept_formulas)).flat_map(Formula::names).cloned().collect();
    let mut met: BTreeSet<Ident> = given.iter().map(|one| one.name.clone()).collect();
    let mut read: BTreeMap<Ident, CarriedParam> = BTreeMap::new();
    let mut nobodys = Vec::new();
    while let Some(name) = waiting.pop() {
        if !met.insert(name.clone()) {
            continue;
        }
        let Some(param) = param_under(from, &name) else {
            nobodys.push(name);
            continue;
        };
        waiting.extend(formula_of(&param.value).into_iter().flat_map(Formula::names).cloned());
        read.insert(name, param);
    }
    // in the order of the table of parameters, then what was a value of a record left outside
    let mut params: Vec<CarriedParam> = view.params().iter().filter_map(|param| read.remove(&param.name)).collect();
    params.extend(read.into_values());
    CarriedValues { given, params, nobodys }
}

/// THE NAMES OF `piece` TAKEN IN THE DOCUMENT IT IS PUT INTO, NUMBERED THERE, its formulas reading the new ones. No new
/// name is one the piece carries, so the renames are made one after another.
pub(super) fn rename_taken(view: DocView<'_>, piece: &mut Graft) {
    let params = view.params().iter().map(|param| param.name.as_str());
    let host: BTreeSet<String> =
        params.chain(view.names().all().map(|one| one.name.as_str())).map(str::to_owned).collect();
    let own: Vec<Ident> = piece.values.names().cloned().collect();
    let mut taken = host.clone();
    taken.extend(own.iter().map(|name| name.as_str().to_owned()));
    for from in own.into_iter().filter(|name| host.contains(name.as_str())) {
        let to = apart_by(from.as_str(), &|name| taken.contains(name), &|k| format!("{}_{k}", from.as_str()));
        taken.insert(to.clone());
        let rename = Rename { from, to: Ident::readable(&to) };
        piece.values.rename(&rename);
        each_value(piece, &mut |value| {
            rewrite(value, &rename);
        });
        for sketch in &mut piece.sketches {
            rewrite_kept(sketch, &rename);
        }
    }
}

impl CarriedValues {
    /// Every name carried, and those the formulas read of nobody.
    fn names(&self) -> impl Iterator<Item = &Ident> {
        self.given.iter().map(|one| &one.name).chain(self.params.iter().map(|one| &one.name)).chain(&self.nobodys)
    }

    /// The name `rename.from` given anew; the formulas are the caller's.
    fn rename(&mut self, rename: &Rename) {
        let given = self.given.iter_mut().map(|one| &mut one.name);
        let params = self.params.iter_mut().map(|one| &mut one.name);
        for name in given.chain(params).chain(&mut self.nobodys).filter(|name| **name == rename.from) {
            name.clone_from(&rename.to);
        }
    }
}

/// Every value the piece holds, its parameters among them, handed to `f` to be changed.
fn each_value(piece: &mut Graft, f: &mut dyn FnMut(&mut Value)) {
    piece.values.params.iter_mut().for_each(|param| f(&mut param.value));
    piece.sketches.iter_mut().for_each(|one| by_mut::sketch_values(one, &mut |_, value| f(value)));
    piece.nodes.iter_mut().for_each(|one| by_mut::feature_values(&mut one.kind, &mut |_, value| f(value)));
    piece.planes.iter_mut().for_each(|one| by_mut::plane_values(one, &mut |_, value| f(value)));
    piece.points.iter_mut().for_each(|one| by_mut::point_values(one, &mut |_, value| f(value)));
    piece.axes.iter_mut().for_each(|one| by_mut::axis_values(one, &mut |_, value| f(value)));
    piece.joints.iter_mut().for_each(|one| by_mut::joint_values(one, &mut |_, _, value| f(value)));
    piece.connectors.iter_mut().for_each(|one| by_mut::connector_values(one, &mut |_, value| f(value)));
    piece.relations.iter_mut().for_each(|one| f(&mut one.ratio));
    piece.comp_patterns.iter_mut().for_each(|one| by_mut::comp_pattern_values(one, &mut |_, value| f(value)));
}

/// The names written into the document the records are put into, each on the id `map` gave its record.
pub(super) fn put_values(edit: &mut Edit<'_>, values: CarriedValues, map: &IdMap) -> Result<(), Refusal> {
    let CarriedValues { given, params, nobodys: _ } = values;
    for CarriedParam { name, value, comment } in params {
        let id = edit.new_id();
        edit.params().insert(ParamRec { id, name, value, comment })?;
    }
    for one in given {
        let _named_before = edit.names().give(one.name, one.key.moved(map));
    }
    Ok(())
}
