//! The projections laid after a rebuild: a projection made where nothing was derived, or one whose face gained edges,
//! holds edges no curve of it holds yet ([`qymcad_rebuild::SketchDerived::to_lay`]); a projection whose body was
//! rebuilt elsewhere has its curves follow it, and what is tied or dimensioned to them. Once the rebuild of the head
//! lands, each sketch with such edges gets them through [`SketchOp::LayProjections`], one undo step per sketch, run
//! through the edit door after the operation's own check (a refusal is nothing to lay). An edge that is of another kind
//! now has its curve laid as that kind, and the ties the new curve gives no meaning are named to the person
//! ([`TiesDropped`]).
//!
//! The lay runs once per head an edit made ([`crate::host::DocHost::lay_for`]), never for a revision undo or redo
//! brought back: the step undone would be laid again as a new step, and the redo it left behind would be lost. Nor
//! does it run for its own step, or while a gesture is open (a run would finish the gesture under the person's hand).

use std::collections::BTreeSet;

use qymcad_doc::{AnyId, ConstraintKind, ConstraintRec, DocView, Id, SketchRec, constraint_kind_key, display_name_arg};
use qymcad_notice::{Notice, Source};
use qymcad_ops::{LayProjections, OpDoor, OpRequest, SketchOp};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::outcome::OpOutcome;
use crate::session::Session;

/// The ties and dimensions a lay of the projections of a sketch took off it: they named a curve by what it is no
/// more - a parallel of a line bent into an arc, the radius of a circle seen as an ellipse.
#[derive(Clone, Debug, PartialEq)]
struct TiesDropped {
    /// The name of the sketch.
    sketch: Arg,
    /// What they were, in the order the sketch held them.
    ties: Vec<ConstraintKind>,
}

impl TiesDropped {
    /// What `was`, a sketch before its lay, held that it holds no more in `view`; `None` when nothing went. What a
    /// figure holds itself by and what a pattern laid is not the person's and is not named.
    fn since(view: DocView<'_>, was: &SketchRec) -> Option<TiesDropped> {
        let now = view.sketch(was.id)?;
        let own: BTreeSet<Id<ConstraintRec>> = was
            .figures
            .iter()
            .flat_map(|figure| figure.own.iter().copied())
            .chain(was.patterns.iter().flat_map(|pattern| pattern.ties.iter().copied()))
            .collect();
        let ties: Vec<ConstraintKind> = was
            .constraints
            .iter()
            .filter(|tie| !own.contains(&tie.id) && now.constraints.get(tie.id).is_none())
            .map(|tie| tie.kind.clone())
            .collect();
        (!ties.is_empty()).then(|| TiesDropped { sketch: display_name_arg(&view, AnyId::Sketch(was.id)), ties })
    }
}

impl Said for TiesDropped {
    fn phrase(&self) -> Phrase {
        let words = self.ties.iter().map(|tie| Arg::Phrase(Box::new(Phrase::new(constraint_kind_key(tie))))).collect();
        Phrase::new(key!("session-projection-ties-dropped"))
            .with("name", self.sketch.clone())
            .with("ties", Arg::List(words))
    }

    fn tone(&self) -> Tone {
        Tone::Warning
    }
}

impl Session {
    /// Lays the projections the derived data of the head found unlaid, when the head is one a lay may run for.
    pub(crate) fn lay_projections(&mut self) {
        let host = &self.host;
        let head = host.history.head();
        let for_head = host.lay_for == Some(head.rev) && host.derived.for_doc() == Some(head.rev);
        if !for_head || host.history.gesture().is_some() || self.opening() {
            return;
        }
        // every sketch with a projection is asked: edges new to lay, or curves its rebuilt body moved to follow; the
        // check of the lay answers which have nothing
        let view = head.view();
        let sketches: Vec<Id<SketchRec>> = view
            .sketches()
            .iter()
            .filter(|sketch| !sketch.projections.is_empty() && host.derived.sketch(sketch.id).is_some())
            .map(|sketch| sketch.id)
            .collect();
        for sketch in sketches {
            let request = OpRequest::Sketch(SketchOp::LayProjections(LayProjections { sketch }));
            if self.check(&request).is_some() {
                continue;
            }
            let was = self.host.history.head().view().sketch(sketch).cloned();
            // one that changed nothing made no step: the last one is the person's
            if let OpOutcome::Done { .. } = self.run(&request) {
                self.host.own_steps.extend(self.host.history.last_step().map(|step| step.id));
            }
            let dropped = was.and_then(|was| TiesDropped::since(self.host.history.head().view(), &was));
            if let Some(dropped) = dropped {
                self.board.say(Notice::of(&dropped), Source::Document);
            }
        }
        // Each lay is a run of the edit door, which marks its own head as one a lay may run for. Cleared, so neither
        // the rebuild of the lays' own head nor another landing for this head lays again.
        self.host.lay_for = None;
    }
}
