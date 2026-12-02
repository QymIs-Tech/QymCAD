//! GENERATED CHAINS OF EDITS through the document's own doors: parameters added, set, renamed and removed; components
//! added, moved into another assembly, placed and taken out; undo, redo, a save and an open. After every step: the
//! audit finds nothing; a refusal changes nothing; a step is one undo step, undone to the document before it and
//! redone to the document after it; no id is given out twice, an open of a saved file included; the evaluation is the
//! one made afresh and the test's own reading of the formulas; the tree stands where the walk up its parents puts it.
//! A save writes a file that reads back as the same document with the same key and the same next id.

use std::collections::BTreeSet;

use proptest::prelude::*;
use qymcad_doc::{
    Committed, ComponentKind, ComponentMove, ComponentRec, DocKey, DocView, Grounding, History, Id, Name, ParamRec,
    Producer, Refusal, RunResult, UndoCap, UndoOutcome, ValueInput, ValueKey, Visibility, add_param, evaluate,
    from_file, from_ron, remove_param, rename, set_value, to_file, to_ron,
};
use qymcad_math::Placement;
use qymcad_value::{Formula, Rename};

use crate::strategies::{
    Draft, Param, Reading, Wide, change, config, draft, empty_history, param_name, placement, read_params,
};
use crate::tree::tree_holds;

/// The names a chain gives its parameters: few enough that names are taken again and read across steps.
const NAMES: usize = 8;

/// The most steps of a chain.
const MOST_STEPS: usize = 24;

/// One step of a chain. A place among records is taken modulo the records there are when the step runs.
#[derive(Clone, Debug)]
enum Step {
    AddParam { name: usize, draft: Draft },
    SetParam { which: prop::sample::Index, draft: Draft },
    RenameParam { which: prop::sample::Index, to: usize },
    RemoveParam { which: prop::sample::Index },
    AddComponent { parent: prop::sample::Index, kind: ComponentKind, placement: Placement },
    Reparent { which: prop::sample::Index, into: prop::sample::Index },
    Place { which: prop::sample::Index, placement: Placement },
    RemoveComponent { which: prop::sample::Index },
    Undo,
    Redo,
    SaveOpen,
}

fn index() -> BoxedStrategy<prop::sample::Index> {
    any::<prop::sample::Index>().boxed()
}

fn step() -> BoxedStrategy<Step> {
    let kind = proptest::sample::select(&[ComponentKind::Part, ComponentKind::Assembly][..]);
    prop_oneof![
        3 => (0..NAMES, draft(NAMES)).prop_map(|parts| Step::AddParam { name: parts.0, draft: parts.1 }),
        2 => (index(), draft(NAMES)).prop_map(|parts| Step::SetParam { which: parts.0, draft: parts.1 }),
        1 => (index(), 0..NAMES).prop_map(|parts| Step::RenameParam { which: parts.0, to: parts.1 }),
        1 => index().prop_map(|which| Step::RemoveParam { which }),
        3 => (index(), kind, placement(500.0))
            .prop_map(|parts| Step::AddComponent { parent: parts.0, kind: parts.1, placement: parts.2 }),
        1 => (index(), index()).prop_map(|parts| Step::Reparent { which: parts.0, into: parts.1 }),
        1 => (index(), placement(500.0)).prop_map(|parts| Step::Place { which: parts.0, placement: parts.1 }),
        1 => index().prop_map(|which| Step::RemoveComponent { which }),
        1 => Just(Step::Undo),
        1 => Just(Step::Redo),
        1 => Just(Step::SaveOpen),
    ]
    .boxed()
}

/// The ids of every record of a document.
fn ids_of(view: DocView<'_>) -> BTreeSet<u64> {
    let params = view.params().ids().map(Id::raw);
    let components = view.components().store().ids().map(Id::raw);
    params.chain(components).collect()
}

/// The parameter at a place among the parameters.
fn param_at(view: DocView<'_>, which: prop::sample::Index) -> Option<Id<ParamRec>> {
    let ids: Vec<Id<ParamRec>> = view.params().ids().collect();
    (!ids.is_empty()).then(|| ids[which.index(ids.len())])
}

/// The component at a place among the components but the root.
fn component_at(view: DocView<'_>, which: prop::sample::Index) -> Option<Id<ComponentRec>> {
    let root = view.root();
    let ids: Vec<Id<ComponentRec>> = view.components().store().ids().filter(|id| *id != root).collect();
    (!ids.is_empty()).then(|| ids[which.index(ids.len())])
}

/// The component at a place among every component, the root first.
fn any_component_at(view: DocView<'_>, which: prop::sample::Index) -> Id<ComponentRec> {
    let ids: Vec<Id<ComponentRec>> = view.components().store().ids().collect();
    ids[which.index(ids.len())]
}

/// A chain being run: the history and every id any document of the chain has held.
struct Chain {
    history: History,
    seen: BTreeSet<u64>,
}

/// What a step of the chain came to.
enum Ran {
    /// A run of the history, with its outcome.
    Run(Result<RunResult<()>, Refusal>),
    /// Undo, redo or an open: nothing to undo of its own.
    Moved,
    /// Nothing to run the step on.
    Nothing,
}

impl Chain {
    fn run(&mut self, body: impl FnMut(&mut qymcad_doc::Edit<'_>) -> Result<(), Refusal>) -> Ran {
        Ran::Run(change(&mut self.history, body))
    }

    /// Runs one step.
    fn step(&mut self, step: &Step) -> Result<Ran, TestCaseError> {
        let view = self.history.head().view();
        Ok(match step {
            Step::AddParam { name, draft } => {
                let typed = ValueInput::Formula(draft.formula());
                let name = param_name(*name);
                self.run(|edit| add_param(edit, name.clone(), typed.clone(), &Wide).map(drop))
            }
            Step::SetParam { which, draft } => match param_at(view, *which) {
                None => Ran::Nothing,
                Some(id) => {
                    let typed = ValueInput::Formula(draft.formula());
                    self.run(|edit| set_value(edit, ValueKey::Param(id), &typed, &Wide).map(drop))
                }
            },
            Step::RenameParam { which, to } => match param_at(view, *which).and_then(|id| view.param(id)) {
                None => Ran::Nothing,
                Some(param) => {
                    let renaming = Rename { from: param.name.clone(), to: param_name(*to) };
                    self.run(|edit| rename(edit, &renaming).map(drop))
                }
            },
            Step::RemoveParam { which } => match param_at(view, *which) {
                None => Ran::Nothing,
                Some(id) => self.run(|edit| remove_param(edit, id)),
            },
            Step::AddComponent { parent, kind, placement } => {
                let parent = any_component_at(view, *parent);
                let (kind, placement) = (*kind, *placement);
                self.run(|edit| {
                    let id = edit.new_id::<ComponentRec>();
                    let name = Name::Given(format!("c{}", id.raw()));
                    let record = ComponentRec {
                        id,
                        name,
                        kind,
                        parent: Some(parent),
                        order: 0,
                        placement,
                        visibility: Visibility::Shown,
                        grounding: Grounding::Free,
                        context_hidden: qymcad_doc::HiddenInContext::default(),
                    };
                    edit.components().insert(record).map(drop)
                })
            }
            Step::Reparent { which, into } => match component_at(view, *which) {
                None => Ran::Nothing,
                Some(component) => {
                    let into = any_component_at(view, *into);
                    self.run(|edit| edit.components().reparent(ComponentMove { component, into }))
                }
            },
            Step::Place { which, placement } => match component_at(view, *which) {
                None => Ran::Nothing,
                Some(id) => self.run(|edit| edit.components().set_placement(id, *placement)),
            },
            Step::RemoveComponent { which } => match component_at(view, *which) {
                None => Ran::Nothing,
                Some(id) => self.run(|edit| edit.components().remove(id).map(drop)),
            },
            Step::Undo => {
                self.history.undo();
                Ran::Moved
            }
            Step::Redo => {
                self.history.redo();
                Ran::Moved
            }
            Step::SaveOpen => {
                self.save_open()?;
                Ran::Moved
            }
        })
    }

    /// Saves the head, reads the file back and opens it: the same document, key and next id.
    fn save_open(&mut self) -> Result<(), TestCaseError> {
        let producer = Producer { build: "generated".to_owned() };
        let head = self.history.head();
        let file = to_file(&head.doc, &producer, self.history.ids());
        let text = to_ron(&file);
        prop_assert!(text.is_ok(), "{:?}", text);
        let read = from_ron(&text.unwrap());
        prop_assert!(read.is_ok(), "{:?}", read);
        let read = read.unwrap();
        prop_assert_eq!(&read, &file, "the text reads back as the file");
        let loaded = from_file(read, &Wide);
        prop_assert!(loaded.is_ok(), "{:?}", loaded.err());
        let loaded = loaded.unwrap();
        prop_assert_eq!(loaded.document.authored_key(), head.key);
        prop_assert_eq!(loaded.next_id, self.history.ids().stored_next());
        prop_assert_eq!(to_file(&loaded.document, &producer, self.history.ids()), file);
        self.history = History::from_loaded(loaded.document, loaded.next_id, UndoCap::FACTORY, &Wide);
        Ok(())
    }
}

/// The parameters of a document as the test reads them, with their ids.
fn params_of(view: DocView<'_>) -> Vec<ParamPlace> {
    view.params()
        .iter()
        .map(|rec| {
            let formula = match rec.value.input() {
                ValueInput::Formula(formula) => formula.clone(),
                ValueInput::Literal(number) => Formula::parse(&format!("{number}")).unwrap(),
            };
            ParamPlace { id: rec.id, param: Param { name: rec.name.clone(), formula } }
        })
        .collect()
}

/// A parameter and its id.
struct ParamPlace {
    id: Id<ParamRec>,
    param: Param,
}

/// Everything that holds of the head after any step.
fn head_holds(history: &History) -> Result<(), TestCaseError> {
    let head = history.head();
    let faults = head.doc.audit();
    prop_assert!(faults.is_empty(), "{:?}", faults);
    prop_assert_eq!(head.key, head.doc.authored_key());
    let again = evaluate(&head.doc, &Wide);
    prop_assert_eq!(&again, &*head.evaluation, "the evaluation is the one made afresh");
    let view = head.view();
    let places = params_of(view);
    let params: Vec<Param> = places.iter().map(|place| place.param.clone()).collect();
    for (place, want) in places.iter().zip(read_params(&params)) {
        let got = again.number(&ValueKey::Param(place.id)).ok();
        match want {
            Reading::Number(number) => prop_assert_eq!(got.map(f64::to_bits), Some(number.to_bits())),
            Reading::Circle | Reading::Fault => prop_assert!(got.is_none(), "{:?} came to {:?}", place.param, got),
        }
    }
    tree_holds(view)
}

/// One step, then everything that must hold after it.
fn checked_step(chain: &mut Chain, step: &Step) -> Result<(), TestCaseError> {
    let before = chain.history.head().clone();
    let ran = chain.step(step)?;
    let head = chain.history.head().clone();
    if let Ran::Run(outcome) = ran {
        match outcome {
            Err(refusal) => {
                prop_assert_eq!(head.rev, before.rev, "a refusal changes nothing: {:?}", refusal);
            }
            Ok(RunResult { committed: Committed::Unchanged, .. }) => prop_assert_eq!(head.key, before.key),
            Ok(RunResult { committed: Committed::Step { .. }, .. }) => {
                let fresh: Vec<u64> = ids_of(head.view()).difference(&ids_of(before.view())).copied().collect();
                prop_assert!(fresh.iter().all(|id| !chain.seen.contains(id)), "an id given out twice: {:?}", fresh);
                let undone = chain.history.undo();
                prop_assert!(matches!(undone, UndoOutcome::Undone { .. }), "{:?}", undone);
                prop_assert_eq!(chain.history.head().key, before.key, "one undo step takes the step back");
                head_holds(&chain.history)?;
                let redone = chain.history.redo();
                prop_assert!(matches!(redone, UndoOutcome::Redone { .. }), "{:?}", redone);
                prop_assert_eq!(chain.history.head().key, head.key, "redo brings the step back");
            }
        }
    }
    head_holds(&chain.history)?;
    chain.seen.extend(ids_of(chain.history.head().view()));
    Ok(())
}

/// The key of a document written by a chain, for the round trip of every step undone.
fn key_of(history: &History) -> DocKey {
    history.head().key
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn every_step_of_a_generated_chain_keeps_the_document_sound_and_comes_back_by_undo_and_redo(
        steps in proptest::collection::vec(step(), 1..=MOST_STEPS),
    ) {
        let mut chain = Chain { history: empty_history(), seen: BTreeSet::new() };
        chain.seen.extend(ids_of(chain.history.head().view()));
        let mut start = key_of(&chain.history);
        for step in &steps {
            checked_step(&mut chain, step)?;
            if matches!(step, Step::SaveOpen) {
                start = key_of(&chain.history);
            }
        }
        // Every step undone comes back to the document the history started from (the last open, or the empty one).
        for _ in 0..=steps.len() {
            if matches!(chain.history.undo(), UndoOutcome::Nothing) {
                break;
            }
        }
        prop_assert_eq!(key_of(&chain.history), start, "every step undone");
        head_holds(&chain.history)?;
    }
}
