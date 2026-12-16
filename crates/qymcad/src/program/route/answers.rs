//! The answers of the table of `route.rs` whose work is more than a call: an event of a workbench's panel, a change
//! of the selection, a step into a component, a step of the history, the search given the keyboard, the crash reports
//! seen, the graphics back to normal, the window closed.

use qymcad_notice::{Notice, Source};
use qymcad_select::SelectionChange;
use qymcad_session::{ContextChange, Navigated};

use super::super::Program;
use crate::ask::{BenchEvent, HistoryMove};
use crate::panels::tree;

impl Program {
    /// An event of a workbench's own panel, handed to its registry with the tools held, and what it asks carried out.
    pub(super) fn bench_event(&mut self, BenchEvent { bench, event }: BenchEvent) {
        let held = super::super::tool::held_records(&self.hand.tools);
        let outcome = self.world.with_bench(&held, |view| self.world.registry.ui_event(&bench, &event, view));
        self.bench_asks(outcome.asks);
    }

    /// A change of the selection, read against the rows of the tree in their order.
    pub(super) fn select(&mut self, change: SelectionChange) {
        let rows = tree::order(&self.world);
        self.world.session.select(change, &rows);
    }

    /// AN ITEM OF A LIST OF AN ADD-ON CLICKED: the pick of what it stands for for the tool in hand; with none in hand it
    /// joins the selection as a row of the tree does - alone, with Shift the run from the row clicked before, with the
    /// command key added or let go.
    pub(super) fn select_item(&mut self, clicked: &qymcad_ui::ItemSelected) {
        if self.hand.tools.held().is_some() {
            let hit = qymcad_pick::Hit::Body { item: qymcad_doc::ItemRef::Laid(clicked.item) };
            self.tool_event(qymcad_tool::ToolEvent::Pick(qymcad_tool::Pick::off_view(hit)));
            return;
        }
        let held = self.hand.ctx.as_ref().map_or(egui::Modifiers::NONE, |ctx| ctx.input(|input| input.modifiers));
        let op = qymcad_select::selection_op(qymcad_select::PlaceKind::Tree, qymcad_ui::selection_modifiers(held));
        let pick = |item: qymcad_doc::LaidRef| qymcad_select::Picked::whole(qymcad_doc::ItemRef::Laid(item));
        let rows = qymcad_tree::RowsInOrder::of_picks(clicked.shown.iter().copied().map(pick).collect());
        self.world.session.select(SelectionChange::of(op, vec![pick(clicked.item)]), &rows);
    }

    /// A step into or out of a component: the tool in hand is put down - it was taken for the component left, of this
    /// workbench or another - a refusal said. Reported behaviour: the mirror taken in an assembly stayed in hand once a
    /// subassembly was stepped into by a double click on its row.
    pub(crate) fn navigate(&mut self, change: ContextChange) {
        let worked_in = self.world.session.read().context().clone();
        match self.world.session.navigate(change) {
            // a step to the component worked in already (its own crumb clicked) leaves the tool in hand
            Navigated::Moved => self.left_component(&worked_in),
            Navigated::Stayed(refused) => self.say(Notice::of(&refused), Source::Window),
        }
    }

    /// Undo or Redo: a step taken back or brought back puts back the component it was worked in with, and a tool of
    /// the workbench left is put down, as a step into a component puts it down.
    pub(super) fn history(&mut self, step: HistoryMove) {
        let worked_in = self.world.session.read().context().clone();
        let _moved = match step {
            HistoryMove::Undo => self.undo_past_box(),
            HistoryMove::Redo => self.world.session.redo(),
        };
        self.left_component(&worked_in);
    }

    /// The search field of the commands given the keyboard on the next frame.
    pub(super) fn focus_search(&self) {
        if let Some(ctx) = &self.hand.ctx {
            ctx.data_mut(|data| data.insert_temp(crate::panels::bars::search_id(), true));
        }
    }

    /// Every crash report waiting marked seen; a mark that fails is said.
    pub(super) fn crashes_seen(&mut self) {
        for report in std::mem::take(&mut self.hand.crashes) {
            if let Err(refusal) = report.mark_seen() {
                self.say(Notice::of(&refusal), Source::Window);
            }
        }
    }

    /// The graphics taken back to their usual settings, and the window told it was asked.
    pub(super) fn graphics_back_to_normal(&mut self) {
        self.world.lifecycle.back_to_normal();
        self.hand.back_to_normal = crate::program::BackToNormal::Asked;
    }

    /// The window asked to close.
    pub(super) fn quit(&self) {
        if let Some(ctx) = &self.hand.ctx {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
