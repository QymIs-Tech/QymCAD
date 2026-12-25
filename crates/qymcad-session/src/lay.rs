//! The projections laid after a rebuild: a projection made where nothing was derived, or one whose face gained edges,
//! holds edges no curve of it holds yet ([`qymcad_rebuild::SketchDerived::to_lay`]); a projection whose body was
//! rebuilt elsewhere has its curves follow it, and what is tied or dimensioned to them. Once the rebuild of the head
//! lands, each sketch with such edges gets them through [`SketchOp::LayProjections`], after the operation's own check
//! (a refusal is nothing to lay). An edge that is of another kind now has its curve laid as that kind, and the ties the
//! new curve gives no meaning are named to the person ([`TiesDropped`]).
//!
//! The lay is no step of its own ([`qymcad_doc::History::fill`]): it belongs to the step whose rebuild found the edges,
//! so one undo takes the edit back with what followed from it, and one redo brings both. Reported behaviour: a
//! dimension changed and undone once, and the bodies stood at the changed value: the undo took the lay alone.
//!
//! The lay runs once per head ([`crate::host::DocHost::lay_for`]): one an edit made, and one undo or redo brought back -
//! the step it is of may have been left before its rebuild landed, and one laid already has nothing to lay. It writes
//! no step, so the steps to redo stay. Nor does it run for its own write, or while a gesture is open (a run
//! would finish the gesture under the person's hand).

use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_doc::{AnyId, ConstraintKind, ConstraintRec, DocView, Id, SketchRec, constraint_kind_key, display_name_arg};
use qymcad_notice::{Notice, Source};
use qymcad_ops::{ApplyCtx, LayProjections, OpDoor, OpRequest, Operation, SketchOp, run};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::facts::Facts;
use crate::probe::{Asking, Probe};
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
            let was = self.host.history.head().clone();
            self.lay_into_the_step(&request);
            let before = was.view().sketch(sketch);
            let dropped = before.and_then(|before| TiesDropped::since(self.host.history.head().view(), before));
            if let Some(dropped) = dropped {
                self.board.say(Notice::of(&dropped), Source::Document);
            }
        }
        // neither the rebuild of the head the lays made nor another landing for this head lays again
        self.host.lay_for = None;
    }

    /// Writes the lay `request` into the step on top, and lets the rebuild follow.
    fn lay_into_the_step(&mut self, request: &OpRequest) {
        let was = self.host.history.head().clone();
        let host = &mut self.host;
        let facts = Facts::new(Arc::clone(&host.derived), was.clone());
        let probe = Probe {
            desk: &host.trials,
            at: host.stamp(),
            now: self.clock,
            asking: Asking::Only,
            threads: &self.threads,
            settle: &self.settle,
        };
        let ctx = ApplyCtx { context: &host.context, facts: &facts, probe: &probe };
        let name = request.name(&was.view());
        let filled =
            host.history.fill(name, &self.settle.reading(&facts), &mut |edit| run(request, edit, &ctx).map(drop));
        let laid = match filled {
            Ok(Some(laid)) => laid,
            Ok(None) => return,
            Err(refusal) => {
                self.board.say(Notice::of(&refusal), Source::Document);
                return;
            }
        };
        host.saved_follows(&was);
        // a rebuild of the lay that unwinds takes the whole step back, to the revision under it where that was derived
        if host.computed == Some(was.key) {
            let under = host.history.last_step().map(|step| step.before.key);
            host.computed = host.computed_before.take().filter(|before| Some(*before) == under);
        }
        self.watch_seats(was.view(), laid.rev);
        self.revalidate(&was);
        self.host.rebuilder.follow(self.host.history.shown());
    }
}
