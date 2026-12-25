//! The operation contract: what every family of requests answers before and while it changes the document.
//!
//! An operation names its undo step, says what kind of change it is ([`OpEffect`]), how heavy its rebuild is
//! ([`Cost`]), what it means to do ([`OpIntent`]), and owns THE check of its input ([`Operation::refusal`]). The field
//! on every keystroke, the pick, the preview, Apply and the rebuild ask that one function, so there is no second copy
//! of a check to drift apart. The check reads the document and, through [`CheckCtx`], the context worked in, the
//! derived facts ([`crate::DerivedFacts`]) and the trials ([`crate::TrialProbe`]); the document holds none of the
//! derived geometry. [`Operation::apply`] asks the check first and writes only through the [`Edit`] it is given; what
//! it reads besides the draft comes through [`ApplyCtx`].

use std::borrow::Cow;

use qymcad_doc::{
    AnyId, ComponentRec, DocState, DocView, Edit, Evaluation, Id, InputSlot, OpName, Refusal, RefusalPlace, ValueKey,
    evaluate,
};
use qymcad_kernel_port::Intent;
use qymcad_phrase::Phrase;
use qymcad_value::Code;

use crate::{DerivedFacts, TrialProbe};

/// One family of requests as the edit door runs it. Implemented once per family ([`crate::DocOp`],
/// [`crate::ValueOp`], [`crate::SketchOp`], ...), and by [`crate::OpRequest`], which dispatches.
pub trait Operation {
    /// The name of the undo step: a catalogue key with typed arguments, read from the document as it stands before
    /// the change (the name of the node deleted, the parameter renamed).
    fn name(&self, view: &DocView<'_>) -> OpName;

    /// What kind of change it is. [`OpEffect::Topology`] tells the session to revalidate the selection and the active
    /// context after the step.
    fn effect(&self) -> OpEffect;

    /// How heavy the change is for the rebuild that follows.
    fn cost(&self) -> Cost;

    /// What the operation means to do, so the door that runs it can compare the result with it.
    fn intent(&self) -> OpIntent;

    /// THE check of the operation's input against the document and what was derived from it: `None` when it may run,
    /// else why not. The field, the pick, the preview, Apply and the rebuild all call this, so nothing else restates
    /// a check.
    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal>;

    /// Writes the change through `edit`. Asks [`Operation::refusal`] of the draft first; refused, it writes nothing.
    ///
    /// # Errors
    ///
    /// The refusal of the check, or of a door of the document the write goes through.
    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal>;
}

/// What kind of change an operation makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpEffect {
    /// Typed values only: the records stay, their numbers change.
    Values,
    /// Records change in place: a name, an order, a switch, a property.
    Structure,
    /// Records appear or go, or what is built appears or goes: after it the session revalidates the selection and the
    /// active context in the same run.
    Topology,
}

/// How heavy a change is for the rebuild that follows: a sign for the planner of rebuild jobs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cost {
    /// A rebuild of a few records, or none.
    Light,
    /// A rebuild of bodies through the kernel.
    Heavy,
}

/// What an operation means to do, compared with what it did by the door that runs it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum OpIntent {
    /// Body work: checked by the kernel door against the volume before and after.
    Body(Intent),
    /// A typed value is set: checked as the evaluated value reaching the asked one within its spec's tolerance.
    SetsValue {
        /// The value set.
        key: ValueKey,
    },
    /// A solve: checked as the sketch solve or the assembly solve holding.
    Solves,
    /// Records only (a rename, an order, a switch): nothing to compare beyond the records themselves.
    Structure,
}

/// The active component path: the assembly or part the person works in, from the root down. Empty at the root.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContextPath {
    path: Vec<Id<ComponentRec>>,
}

impl ContextPath {
    /// The root of the document.
    #[must_use]
    pub fn root() -> ContextPath {
        ContextPath::default()
    }

    /// The path through these components, the outermost first.
    #[must_use]
    pub fn through(path: Vec<Id<ComponentRec>>) -> ContextPath {
        ContextPath { path }
    }

    /// THE PATH THAT STEPS INTO `component` from the root: every component above it, the root left out, and itself - a
    /// component standing anywhere in the document is stepped into, not only one in the context worked in.
    #[must_use]
    pub fn to_component(view: DocView<'_>, component: Id<ComponentRec>) -> ContextPath {
        let root = view.root();
        let mut path: Vec<Id<ComponentRec>> =
            view.components().ancestry(component).into_iter().filter(|above| *above != root).collect();
        path.reverse();
        ContextPath { path }
    }

    /// The component worked in; `None` at the root.
    #[must_use]
    pub fn active(&self) -> Option<Id<ComponentRec>> {
        self.path.last().copied()
    }

    /// The components of the path, the outermost first.
    #[must_use]
    pub fn components(&self) -> &[Id<ComponentRec>] {
        &self.path
    }
}

/// What THE check of an operation reads: the document as it stands, the context worked in, the facts of the latest
/// derived data and the trials it may ask for. The tool's field, the preview and Apply hand the same four, so a check
/// that reads a derived fact (the box of a part, the frame of a connector, the place of a face) answers alike at each.
#[derive(Clone, Copy)]
pub struct CheckCtx<'a> {
    /// The document checked against: the head for a tool, the draft for Apply.
    pub view: DocView<'a>,
    /// The active component path.
    pub context: &'a ContextPath,
    /// The facts of the latest derived data.
    pub facts: &'a dyn DerivedFacts,
    /// The trials of the kernel and the solver.
    pub probe: &'a dyn TrialProbe,
}

impl<'a> CheckCtx<'a> {
    /// The revision checked: the one the facts were read against, when the view shows that very document (the head a
    /// tool, a value field and a gesture are checked against); `None` for a draft something is
    /// written in.
    #[must_use]
    pub fn revision(&self) -> Option<&'a DocState> {
        self.facts.revision().filter(|state| std::ptr::eq(state.doc.as_ref(), self.view.doc()))
    }

    /// THE NUMBERS OF THE DOCUMENT CHECKED: the evaluation of the revision checked, else the document of the view
    /// evaluated now. Reported behaviour: every keystroke in a value field evaluated the whole document again, though
    /// the revision it is checked against holds its evaluation.
    #[must_use]
    pub fn evaluation(&self) -> Cow<'a, Evaluation> {
        match self.revision() {
            Some(state) => Cow::Borrowed(state.evaluation.as_ref()),
            None => Cow::Owned(evaluate(self.view.doc(), &crate::Specs)),
        }
    }
}

/// What an apply reads besides the draft: the context it runs in, the derived facts and the trials its check asks for.
/// The same three a [`CheckCtx`] carries, so the check an apply asks first ([`ApplyCtx::check_on`]) reads what the
/// tool's check read.
#[derive(Clone, Copy)]
pub struct ApplyCtx<'a> {
    /// The active component path.
    pub context: &'a ContextPath,
    /// The facts of the latest derived data.
    pub facts: &'a dyn DerivedFacts,
    /// The trials of the check that runs first, and of the solves an apply asks (whether a tie a drawn shape lays
    /// holds something of its own).
    pub probe: &'a dyn TrialProbe,
}

impl<'a> ApplyCtx<'a> {
    /// The check context over `view` (the draft of the edit) with this apply's context, facts and trials.
    #[must_use]
    pub fn check_on<'v>(&self, view: DocView<'v>) -> CheckCtx<'v>
    where
        'a: 'v,
    {
        CheckCtx { view, context: self.context, facts: self.facts, probe: self.probe }
    }
}

/// What an apply did to the records of the document: the ones it made and the ones it removed, for the selection
/// and the notice that follow the step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// The records made.
    pub made: Vec<AnyId>,
    /// The records removed.
    pub removed: Vec<AnyId>,
}

impl Applied {
    /// An apply that made and removed nothing: a change in place.
    #[must_use]
    pub fn in_place() -> Applied {
        Applied::default()
    }

    /// An apply that made one record.
    #[must_use]
    pub fn made(id: AnyId) -> Applied {
        Applied { made: vec![id], removed: Vec::new() }
    }

    /// What a later step of the same apply did, added to this one: its records made after these, its removed after
    /// these.
    pub fn absorb(&mut self, later: Applied) {
        self.made.extend(later.made);
        self.removed.extend(later.removed);
    }
}

/// Asks the check of `op` against the draft of `edit`: the first step of every apply.
///
/// # Errors
///
/// The refusal of the check.
pub(crate) fn refused_first(op: &dyn Operation, edit: &Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<(), Refusal> {
    match op.refusal(&ctx.check_on(edit.view().as_view())) {
        Some(refusal) => Err(refusal),
        None => Ok(()),
    }
}

/// THE REFUSAL OF A CONTOUR an operation takes as `asked` ([`qymcad_doc::DocView::contour_use`]): placed at the
/// contour and said by why it is lost, or refused as gone; `None` while it is usable. For every check of a profile,
/// a section or a path.
pub(crate) fn contour_refusal(
    view: DocView<'_>,
    contour: Id<qymcad_doc::ContourRec>,
    asked: qymcad_doc::ContourAsked,
) -> Option<Refusal> {
    let at = AnyId::Contour(contour);
    match view.contour_use(contour, asked) {
        qymcad_doc::ContourUse::Usable => None,
        qymcad_doc::ContourUse::Lost { why } => Some(said(qymcad_phrase::Said::phrase(&why), RefusalPlace::Record(at))),
        qymcad_doc::ContourUse::Gone => Some(Refusal::gone(at)),
    }
}

/// The place of an input of a request, named by its code. Every code named so is a literal of the code grammar, so the
/// request as a whole is never the answer for a code written here.
pub(crate) fn input_at(code: &'static str) -> RefusalPlace {
    Code::fixed(code).map_or(RefusalPlace::Whole, |code| RefusalPlace::Input(InputSlot { code }))
}

/// A refusal of the inputs of an operation, put as a phrase by this crate, placed at `at`.
pub(crate) fn said(phrase: Phrase, at: RefusalPlace) -> Refusal {
    Refusal::said(phrase, at)
}
