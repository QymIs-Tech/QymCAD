//! The context a session works in: the scope of the sketch open, the face sheet of a sketch on a face, the way into
//! and out of a component, what stays selected as the context changes, and what is dragged and driven in it.

use qymcad_doc::{ComponentRec, JointRec, UndoOutcome};
use qymcad_ops::{DragLead, Grab, drag_lead};

use super::{
    AnyId, Committed, ContextChange, ContextPath, Id, ItemRef, KeepReason, NavRefused, Navigated, NoRows, OpName,
    Phrase, Picked, SelectionChange, SelectionOp, Session, SketchEntered, SketchRec, SketchScopeChange, SketchScoped,
    context_kept, key,
};

impl Session {
    /// What a drag of a body of `owner` leads in the active context.
    #[must_use]
    pub fn drag_lead(&self, owner: Id<ComponentRec>) -> DragLead {
        let view = self.host.history.shown().view();
        let at = qymcad_ops::component_worked_in(view, &self.host.context);
        drag_lead(view, Grab { owner, at })
    }

    /// Whether `joint` is shown and driven in the active context.
    #[must_use]
    pub fn joint_acts_here(&self, joint: &JointRec) -> bool {
        let view = self.host.history.shown().view();
        let at = qymcad_ops::component_worked_in(view, &self.host.context);
        qymcad_doc::joint_acts_in(view, joint, at)
    }

    /// Enters or leaves the sketch scope.
    pub fn sketch_scope(&mut self, change: SketchScopeChange) -> SketchScoped {
        self.drop_landing_preview();
        self.finish_following();
        match change {
            SketchScopeChange::Enter(sketch) => match self.host.history.enter_sketch(sketch) {
                SketchEntered::Entered => {
                    self.select_within_sketch(sketch);
                    self.face_sheet(sketch);
                    SketchScoped::Entered
                }
                SketchEntered::AlreadyIn { sketch } => SketchScoped::AlreadyIn { sketch },
            },
            SketchScopeChange::Leave => {
                let folded = OpName::new(Phrase::new(key!("session-sketch-edited")));
                self.host.gesture = None;
                self.host.sheet_wanted = None;
                let _back = self.host.view.leave(KeepReason::Sketch);
                let open = self.read().sketch_scope();
                let left = match self.host.history.leave_sketch(folded) {
                    Committed::Step { name, state: _ } => {
                        self.stood_laid();
                        self.host.lay_for = Some(self.host.history.head().rev);
                        self.host.rebuilder.follow(self.host.history.shown());
                        SketchScoped::Folded { name }
                    }
                    Committed::Unchanged => match open {
                        Some(sketch) if self.read().sketch_as_made(sketch) => self.withdrawn(sketch),
                        _ => SketchScoped::LeftUnchanged,
                    },
                };
                self.select_outside_sketches();
                left
            }
        }
    }

    /// A NEW SKETCH LEFT WITH NOTHING DRAWN IS TAKEN BACK with the step that made it ([`Session::take_back_made`]):
    /// no sketch was asked for. A sketch made earlier and reopened is not the last step's making and stays.
    fn withdrawn(&mut self, sketch: Id<SketchRec>) -> SketchScoped {
        match self.take_back_made(&[AnyId::Sketch(sketch)]) {
            Some(UndoOutcome::Undone { .. }) => SketchScoped::Withdrawn,
            Some(_) | None => SketchScoped::LeftUnchanged,
        }
    }

    /// A sketch opened is worked on its own sheet, flat, as the released program drew it: the 3D view is put aside
    /// and comes back when the sketch is left ([`crate::loan`]). A sketch whose plane is not derived yet (one just
    /// made) waits for the rebuild to place it: the view goes flat when that rebuild lands.
    pub(crate) fn face_sheet(&mut self, sketch: Id<SketchRec>) {
        let Some(flat) = self.flat_sheet(sketch) else {
            self.host.sheet_wanted = Some(sketch);
            return;
        };
        self.host.sheet_wanted = None;
        self.show_sheet(KeepReason::Sketch, flat);
    }

    /// Moves the active context, the 3D view seated in the frame of the level it comes to. Never a step, never dirty.
    pub fn navigate(&mut self, change: ContextChange) -> Navigated {
        let moved = self.step_context(change);
        if moved == Navigated::Moved {
            self.select_within_worked_in();
            crate::levels::seat_level(&mut self.host);
        }
        moved
    }

    /// THE SELECTION KEPT TO WHAT THE COMPONENT WORKED IN SHOWS AS ITS OWN after a step: a component, a body or a
    /// connector inside it stays - what its view and its panel pick; a node, a sketch or a datum stays only of the
    /// component itself - what its tree lists; anything of another component goes, so the properties show what is
    /// worked in and nothing beside it. An item of no component (a parameter, a joint) stays; an item gone goes.
    /// Reported behaviour: a part selected, then another part entered, the properties still showed the first; a feature
    /// selected in a part stood lit in the view after the part was left.
    fn select_within_worked_in(&mut self) {
        let worked = qymcad_ops::component_worked_in(self.host.history.shown().view(), &self.host.context);
        // the component stepped into goes too: worked in with nothing picked, its own card is shown, not it selected
        // as a row of the level above. Reported behaviour: a part or a sub-assembly stepped into stood selected.
        self.keep_selected(|view, item| {
            if item == ItemRef::Record(AnyId::Component(worked)) {
                return false;
            }
            match qymcad_doc::item_owner(view, item) {
                Ok(owner) => match item {
                    // a connector stands on a part and is picked in the assembly around it, as a body is
                    ItemRef::Body(_) | ItemRef::Record(AnyId::Component(_) | AnyId::Connector(_)) => {
                        view.components().within(qymcad_doc::Nest { inner: owner, outer: worked })
                    }
                    ItemRef::Record(_) => owner == worked,
                    // laid by a workbench in the world of the document, beside every context
                    ItemRef::Laid(_) => true,
                },
                Err(qymcad_doc::Unplaced::Gone) => false,
                Err(qymcad_doc::Unplaced::NoOwner | qymcad_doc::Unplaced::Loop | qymcad_doc::Unplaced::NoPlace) => true,
            }
        });
    }

    /// THE SELECTION KEPT TO THE SKETCH ENTERED: a body, a part, a datum or an item of another sketch goes, so the
    /// properties show the sketch and nothing of the part around it; an item of no place (a parameter, a joint) stays,
    /// as on a step into a component. Reported behaviour: in a sketch, the properties
    /// showed the part or the datum selected before it was entered.
    fn select_within_sketch(&mut self, sketch: Id<SketchRec>) {
        self.keep_selected(|view, item| {
            matches!(item, ItemRef::Record(id) if view.sketch_of(id) == Some(sketch))
                || matches!(qymcad_doc::item_owner(view, item), Err(qymcad_doc::Unplaced::NoPlace))
        });
    }

    /// THE SELECTION LET GO OF WHAT STANDS INSIDE A SKETCH as the sketch is left: its curves, points and ties are no
    /// picks of the part worked in; the sketch itself stays selected, for the next tool of the part to take it, unless
    /// it is gone. Reported behaviour: the lines picked in a sketch stood selected after it was finished.
    fn select_outside_sketches(&mut self) {
        self.keep_selected(|view, item| match item {
            ItemRef::Record(AnyId::Sketch(_)) | ItemRef::Body(_) | ItemRef::Laid(_) => true,
            ItemRef::Record(id) => view.sketch_of(id).is_none(),
        });
    }

    /// The selection kept to the items `keep` answers yes for, read on the document shown; unchanged when all stay.
    fn keep_selected(&mut self, keep: impl Fn(qymcad_doc::DocView<'_>, ItemRef) -> bool) {
        let state = self.host.history.shown().clone();
        let view = state.view();
        let items = self.host.selection.items();
        let kept: Vec<Picked> = items.iter().copied().filter(|picked| keep(view, picked.item)).collect();
        if kept.len() != items.len() {
            self.host.selection.apply(SelectionChange::of(SelectionOp::Replace, kept), &NoRows);
        }
    }

    /// The active context moved by `change`, and the views of the levels kept and given back.
    fn step_context(&mut self, change: ContextChange) -> Navigated {
        let state = self.host.history.shown().clone();
        let view = state.view();
        let context = &mut self.host.context;
        match change {
            ContextChange::Enter(component) => {
                let Some(record) = view.component(component) else {
                    return Navigated::Stayed(NavRefused::Gone { component });
                };
                let active = qymcad_ops::component_worked_in(view, context);
                if record.parent != Some(active) {
                    return Navigated::Stayed(NavRefused::NotHere { component });
                }
                let mut path = context.components().to_vec();
                path.push(component);
                *context = ContextPath::through(path);
                crate::levels::keep_level(&mut self.host.view);
                Navigated::Moved
            }
            ContextChange::Leave => {
                let mut path = context.components().to_vec();
                if path.pop().is_none() {
                    return Navigated::Stayed(NavRefused::AtRoot);
                }
                *context = ContextPath::through(path);
                crate::levels::leave_level(&mut self.host.view);
                Navigated::Moved
            }
            ContextChange::To(path) => {
                let kept = context_kept(view, &path);
                if let Some(component) = path.components().get(kept.components().len()) {
                    let why = if view.component(*component).is_none() {
                        NavRefused::Gone { component: *component }
                    } else {
                        NavRefused::NotHere { component: *component }
                    };
                    return Navigated::Stayed(why);
                }
                let from = context.clone();
                *context = kept;
                crate::levels::levels_moved(
                    &mut self.host.view,
                    &crate::levels::LevelMove { from: &from, to: context },
                );
                Navigated::Moved
            }
        }
    }
}
