//! THE FRAME: one pass of the toolkit in fixed phases, the same for the live window, a check and a picture.
//!
//! The order is held by [`Phase::ORDER`] and the loop that walks it, not by the sequence of statements in a long
//! function: the program's prologue, its keys, the places at the edges, the dialogs and the modal stack, the middle
//! (last, as the toolkit wants its central panel), then every request of the frame applied in one place, then the
//! program's commit. Requests are collected, never dropped: a panel has no queue of its own to lose.

use std::mem;

use qymcad_settings::hotkeys::Focus;

use crate::ask::{Route, ShellAsk};
use crate::contribution::PanelView;
use crate::dialog::{DialogId, DialogOutcome, DialogWidth, Modality, Shown};
use crate::draw::DrawWith;
use crate::modal::{ModalReason, ModalWait};
use crate::refusal::ShellRefusal;
use crate::shell::Shell;

/// THE PHASES OF A FRAME, in the order they run.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Phase {
    /// The program's start of the frame: the title, the finished jobs, the close request.
    Prologue,
    /// The program's keys, told whether they belong to the program or to the top modal.
    Input,
    /// The menu and the strips of every edge.
    Shell,
    /// The modeless dialogs, then the modal stack bottom to top.
    Dialogs,
    /// The middle and the panels over it.
    Viewport,
    /// Every request of the frame: the shell's applied by the shell, the rest handed to the program.
    Apply,
    /// The program's end of the frame: the step of the history, the saved layout.
    Commit,
}

impl Phase {
    /// The order the phases run in.
    pub const ORDER: [Phase; 7] =
        [Phase::Prologue, Phase::Input, Phase::Shell, Phase::Dialogs, Phase::Viewport, Phase::Apply, Phase::Commit];
}

/// WHO THE KEYS OF THIS FRAME BELONG TO.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeysTo {
    /// The program: its hotkeys may act. With where the keyboard stood as the frame before ended: the toolkit lets a
    /// field's keyboard go on Esc as the frame begins, so only the frame before tells the Esc was the field's.
    Program(Focus),
    /// The modal on top of the stack: no hotkey of the program acts.
    TopModal(ModalReason),
}

/// Did the frame change the saved layout? The program saves the settings when it did.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LayoutNews {
    /// The saved layout is as it was.
    #[default]
    Unchanged,
    /// The saved layout changed.
    Changed,
}

/// WHAT A FRAME DID TO THE SHELL: whether the saved layout changed, and the requests of the shell it refused.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameReport {
    /// Whether the saved layout changed.
    pub layout: LayoutNews,
    /// The requests of the shell not honoured, in the order they were asked; the program tells the person.
    pub refusals: Vec<ShellRefusal>,
}

/// WHAT THE PROGRAM SUPPLIES TO A FRAME. Each method is called once a frame, in its phase.
pub trait FrameHost<A> {
    /// [`Phase::Prologue`].
    fn prologue(&mut self, ctx: &egui::Context);
    /// [`Phase::Input`]: the program's keys and the requests they make.
    fn input(&mut self, ctx: &egui::Context, keys: &KeysTo) -> Vec<A>;
    /// The read view the panels and dialogs of this frame draw from.
    fn view(&self) -> &dyn PanelView;
    /// The frame a place drawn as a bar stands in; it carries the colours of the scheme.
    fn bar_frame(&self, style: &egui::Style) -> egui::Frame;
    /// The name of a panel, written on its tab when it stands with others or the layout is edited by hand.
    fn panel_title(&self, key: &qymcad_settings::PanelKey) -> String;
    /// The card of a wait on the modal stack (the rebuild's progress and its Cancel, the line saying a file is being
    /// chosen), drawn above its barrier; it may draw nothing.
    fn modal_surface(&mut self, ui: &mut egui::Ui, wait: &ModalWait) -> Vec<A>;
    /// [`Phase::Apply`]: the program's requests of the frame, in the order they were made, after the shell applied
    /// its own.
    fn apply(&mut self, asks: Vec<A>, report: &FrameReport);
    /// [`Phase::Commit`].
    fn commit(&mut self, report: &FrameReport);
}

impl<A: ShellAsk> Shell<A> {
    /// RUN ONE FRAME into the toolkit's root `ui` (`ctx.run_ui(input, |ui| shell.frame(ui, host))`), phase by phase.
    ///
    /// The toolkit may run a frame in two passes, the first one discarded (a grid or a window sizing itself on its
    /// first show). The prologue and the keys belong to the first pass alone - the events of a frame reach only it -
    /// and the requests, the apply and the commit to the pass the toolkit shows: a discarded pass draws, and its
    /// requests wait for the next pass of the same frame. So the prologue and the commit run once per real frame, and
    /// a click made in a discarded pass is applied once, not lost.
    pub fn frame(&mut self, ui: &mut egui::Ui, host: &mut dyn FrameHost<A>) -> FrameReport {
        let mut asks: Vec<A> = Vec::new();
        let mut report = FrameReport::default();
        let first_pass = ui.ctx().current_pass_index() == 0;
        for phase in Phase::ORDER {
            match phase {
                Phase::Prologue => {
                    if first_pass {
                        host.prologue(ui.ctx());
                    }
                }
                Phase::Input => {
                    if first_pass {
                        let keys = match self.modals.top() {
                            Some(reason) => KeysTo::TopModal(reason.clone()),
                            None => KeysTo::Program(self.keyboard),
                        };
                        asks.extend(host.input(ui.ctx(), &keys));
                    }
                }
                Phase::Shell => {
                    self.record.begin();
                    let bar = host.bar_frame(ui.style());
                    let titles = |key: &qymcad_settings::PanelKey| host.panel_title(key);
                    let held = self.events_held(ui.ctx());
                    asks.extend(self.drawer(DrawWith { view: host.view(), bar, titles: &titles }).edges(ui));
                    give_back(ui.ctx(), held);
                }
                Phase::Dialogs => {
                    let ctx = ui.ctx().clone();
                    asks.extend(self.dialogs_phase(&ctx, host));
                }
                Phase::Viewport => {
                    let bar = host.bar_frame(ui.style());
                    let titles = |key: &qymcad_settings::PanelKey| host.panel_title(key);
                    let held = self.events_held(ui.ctx());
                    asks.extend(self.drawer(DrawWith { view: host.view(), bar, titles: &titles }).centre(ui));
                    give_back(ui.ctx(), held);
                }
                Phase::Apply => {
                    if ui.ctx().will_discard() {
                        self.held.append(&mut asks);
                        return report;
                    }
                    let mut all = mem::take(&mut self.held);
                    all.append(&mut asks);
                    report = self.route(all, host);
                }
                Phase::Commit => host.commit(&report),
            }
        }
        self.keyboard = if ui.ctx().egui_wants_keyboard_input() { Focus::Field } else { Focus::Free };
        report
    }

    /// THE KEYS OF THE FRAME TAKEN FROM WHAT A MODAL STANDS OVER: its events held aside while a panel or a modeless
    /// window draws under a modal, so an Enter that answers the question on top applies nothing under it; none held
    /// while no modal stands. Put back by [`give_back`].
    fn events_held(&self, ctx: &egui::Context) -> Vec<egui::Event> {
        self.modals.top().map(|_| take_events(ctx)).unwrap_or_default()
    }

    /// THE DIALOGS: every open modeless one as a window, then the modal stack.
    fn dialogs_phase(&mut self, ctx: &egui::Context, host: &mut dyn FrameHost<A>) -> Vec<A> {
        let mut drawn = Drawn { asks: Vec::new(), closing: Vec::new() };
        self.modeless_dialogs(ctx, host.view(), &mut drawn);
        self.modal_stack(ctx, host, &mut drawn);
        for id in drawn.closing {
            self.dialogs.close_known(&id, &mut self.modals);
        }
        drawn.asks
    }

    /// Every open modeless dialog as a window, without the keys of the frame under a modal - but the one window that
    /// waits for a key to bind, under the words of its own wait.
    fn modeless_dialogs(&mut self, ctx: &egui::Context, view: &dyn PanelView, drawn: &mut Drawn<A>) {
        let Drawn { asks, closing } = drawn;
        let top = self.modals.top().cloned();
        for hosted in self
            .dialogs
            .dialogs
            .iter_mut()
            .filter(|hosted| hosted.shown == Shown::Open && hosted.modality == Modality::Modeless)
        {
            let mut open = true;
            let title = hosted.dialog.title(view);
            let size = hosted.dialog.size();
            let width = hosted.dialog.width();
            let dialog = &mut hosted.dialog;
            // A window opens in the middle of the program's window, never over its menu: at the toolkit's corner it
            // covered the menu bar, and a click meant for File landed on the window.
            let window = egui::Window::new(title)
                .id(egui::Id::new("shell-dialog").with(&hosted.id))
                .open(&mut open)
                .default_size(size);
            let window = match width {
                DialogWidth::Kept => window.resizable([false, true]).min_width(size.x).max_width(size.x),
                DialogWidth::Follows => window,
            };
            let held = match &top {
                None => Vec::new(),
                Some(ModalReason::Wait(ModalWait::KeyCapture { window })) if *window == hosted.id => Vec::new(),
                Some(_) => take_events(ctx),
            };
            let shown = window
                // Opened in the middle of the window, then held by its top-left corner: held by its middle, a window
                // whose content grows (longer words in another language) moved both its edges.
                .default_pos(ctx.content_rect().center() - size / 2.0)
                .show(ctx, |ui| dialog.show(ui, view));
            give_back(ctx, held);
            if let Some(outcome) = shown.and_then(|shown| shown.inner) {
                let closed = take_outcome(outcome, asks);
                if closed == Shown::Closed {
                    closing.push(hosted.id.clone());
                }
            }
            if !open {
                asks.extend(hosted.dialog.crossed(view));
                closing.push(hosted.id.clone());
            }
        }
    }

    /// THE MODAL STACK bottom to top as the toolkit's modal layers - the lowest dims the window, the ones above it lie
    /// on clear barriers - so the top one alone answers, and the keys of the frame reach it alone.
    fn modal_stack(&mut self, ctx: &egui::Context, host: &mut dyn FrameHost<A>, drawn: &mut Drawn<A>) {
        let Drawn { asks, closing } = drawn;
        let reasons = self.modals.reasons().to_vec();
        for (depth, reason) in reasons.iter().enumerate() {
            let modal = egui::Modal::new(egui::Id::new("shell-modal").with(reason));
            let modal = if depth == 0 { modal } else { modal.backdrop_color(egui::Color32::TRANSPARENT) };
            // the card of work waited for stands at once, as the released splash did: faded in, the first frames of a
            // load showed the window through it
            let modal = match reason {
                ModalReason::Wait(ModalWait::Work) => {
                    modal.area(egui::Modal::default_area(egui::Id::new("shell-modal").with(reason)).fade_in(false))
                }
                ModalReason::Wait(ModalWait::FileChooser | ModalWait::KeyCapture { .. }) | ModalReason::Dialog(_) => {
                    modal
                }
            };
            // one under the top draws without the keys
            let top = depth + 1 == reasons.len();
            let events = if top { Vec::new() } else { take_events(ctx) };
            match reason {
                ModalReason::Dialog(id) => {
                    let view = host.view();
                    let Some(hosted) = self.dialogs.dialogs.iter_mut().find(|hosted| &hosted.id == id) else {
                        give_back(ctx, events);
                        continue;
                    };
                    let title = hosted.dialog.title(view);
                    let size = hosted.dialog.size();
                    let dialog = &mut hosted.dialog;
                    let shown = modal.show(ctx, |ui| {
                        ui.set_width(size.x);
                        ui.set_max_height(size.y);
                        ui.strong(title);
                        ui.separator();
                        dialog.show(ui, view)
                    });
                    if take_outcome(shown.inner, asks) == Shown::Closed {
                        closing.push(id.clone());
                    }
                }
                ModalReason::Wait(wait) => {
                    let shown = modal.frame(egui::Frame::NONE).show(ctx, |ui| host.modal_surface(ui, wait));
                    asks.extend(shown.inner);
                }
            }
            give_back(ctx, events);
        }
    }

    /// ROUTE THE FRAME'S REQUESTS: the shell's to [`Shell::request`], in order; the program's, in order, to the program.
    fn route(&mut self, asks: Vec<A>, host: &mut dyn FrameHost<A>) -> FrameReport {
        let mut report = FrameReport::default();
        let mut program = Vec::new();
        for ask in asks {
            match ask.route() {
                Route::Shell(request) => match self.request(request) {
                    Ok(LayoutNews::Changed) => report.layout = LayoutNews::Changed,
                    Ok(LayoutNews::Unchanged) => {}
                    Err(refusal) => report.refusals.push(refusal),
                },
                Route::Program(ask) => program.push(ask),
            }
        }
        host.apply(program, &report);
        report
    }
}

/// What the dialogs of a frame asked, and the ones that close.
struct Drawn<A> {
    asks: Vec<A>,
    closing: Vec<DialogId>,
}

/// The events of the frame taken out of the toolkit's input.
fn take_events(ctx: &egui::Context) -> Vec<egui::Event> {
    ctx.input_mut(|input| mem::take(&mut input.events))
}

/// The events held aside put back, before any that came while they were.
fn give_back(ctx: &egui::Context, held: Vec<egui::Event>) {
    if !held.is_empty() {
        ctx.input_mut(|input| {
            input.events.splice(0..0, held);
        });
    }
}

/// Take a dialog's requests of the frame; whether it stays open.
fn take_outcome<A>(outcome: DialogOutcome<A>, asks: &mut Vec<A>) -> Shown {
    match outcome {
        DialogOutcome::Open(more) => {
            asks.extend(more);
            Shown::Open
        }
        DialogOutcome::Closed(more) => {
            asks.extend(more);
            Shown::Closed
        }
    }
}
