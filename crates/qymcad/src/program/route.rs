//! THE ONE PLACE A REQUEST OF THE WINDOW IS ANSWERED: every [`Ask`] of a frame, in the order it was made, carried to
//! the door of the owner it names - the session's edit, files, history, selection, view and context doors, the tool
//! host, the registry, the settings store, the system. Nothing here decides what a door decides; an answer that is not
//! honoured is said.

use std::sync::mpsc::{Receiver, TryRecvError};

use qymcad_doc::{AnyId, ComponentKind, ItemRef, UndoOutcome};
use qymcad_home::{Chooser, Chosen, FileFilter, OsTarget};
use qymcad_io::{Format, FormatId};
use qymcad_math::Point2;
use qymcad_notice::{Notice, Source};
use qymcad_ops::{ClipHow, ClipRequest, OpRequest};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_session::{
    Choice, ChooserFor, ChosenFile, ClipOutcome, FileOutcome, FileRequest, ImportFrom, ImportRequest, OpOutcome,
    PendingAnswer, SketchScopeChange, UnsavedAnswer,
};
use qymcad_settings::{Effect, SettingsChange};
use qymcad_shell::{DialogId, ModalChange, ModalWait, ShellRequest};
use qymcad_tool::{Code, CommandId, FieldKey, FileChosen, FileKinds, FileWanted, Origin, ToolEvent, UndoAtBox, code};
use qymcad_ui::SettingsAsk;
use qymcad_words::Words;

use super::{Program, World};
use crate::ask::{Ask, ChooseFor, CommandAsk, ExportChoice, FileAsk, LookAsk, Opening, SwitchAsk, ToolAsk};
use crate::panels::dialogs;
use crate::said::AppSaid;

mod answers;
mod clip;
mod scope;
pub(crate) use clip::bench_command;
use clip::{SKETCH_COPY, SKETCH_CUT, SKETCH_PASTE, filters, paste_into, sketch_landing};

/// What a path being chosen is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChosenFor {
    /// A request of the files door.
    File(ChooseFor),
    /// The field of words of the tool in hand.
    Tool(FieldKey),
}

/// A FILE CHOOSER OPEN: where its answer comes, and what the path is for.
pub(crate) struct Choosing {
    answer: Receiver<Chosen>,
    purpose: ChosenFor,
}

/// The most characters the name an export is offered under holds before its outer assemblies are left out: the cut
/// [`qymcad_home::safe_file_stem`] makes, so the name of what is written is never the part cut away.
const EXPORT_STEM_MOST: usize = 120;

impl Program {
    /// ANSWER ONE REQUEST of the window.
    pub(crate) fn answer(&mut self, ask: Ask) {
        match ask {
            Ask::Shell(request) => self.hand.shell_asks.push(request),
            Ask::Operation(request) => self.operation(&request),
            Ask::Command(command) => self.run_command(&command),
            Ask::Tool(ToolAsk::Request { request, origin }) => self.tool_request(request, origin),
            Ask::Tool(ToolAsk::Event(event)) => self.tool_event(event),
            Ask::Bench(event) => self.bench_event(event),
            Ask::BenchAsks(asks) => self.bench_asks(asks),
            Ask::HandShow(tick) => self.world.session.hand_show(tick),
            Ask::MeshDetail(choice) => self.mesh_detail(choice),
            Ask::Select(change) => self.select(change),
            Ask::View(change) => {
                let _applied = self.world.session.view(change);
            }
            Ask::Orbit3d(tick) => self.orbit_3d(tick),
            Ask::Fit => self.fit_view(),
            Ask::Navigate(change) => self.navigate(change),
            Ask::Sketch(change) => self.sketch_scope(change),
            Ask::History(step) => self.history(step),
            Ask::RebuildEverything => self.world.session.rebuild_everything(),
            Ask::File(FileAsk::Request(request)) => self.file(request),
            Ask::File(FileAsk::Choose(ChooseFor::Open)) => self.file(FileRequest::Choose(Choice::Open)),
            Ask::File(FileAsk::Choose(ChooseFor::Template)) => self.file(FileRequest::Choose(Choice::Template)),
            Ask::File(FileAsk::Choose(purpose)) => self.choose(&ChosenFor::File(purpose)),
            Ask::Unsaved(answer) => self.unsaved(answer),
            Ask::Landing(answer) => self.landing(answer),
            Ask::TryLanding(answer) => crate::panels::landing::try_landing(&mut self.world, &answer),
            Ask::Settings(asked) => self.settings(asked),
            Ask::Look(LookAsk::Scheme(edit)) => self.scheme(edit),
            Ask::Look(LookAsk::Icons(asked)) => crate::look::icons_asked(&mut self.world, &asked),
            Ask::Switch(asked) => self.set_switch(asked),
            Ask::AddOn(chosen) => self.choose_add_on(chosen),
            Ask::Listed(record) => self.hand.listed.found(record),
            Ask::Pointed(record) => self.hand.pointed = record,
            Ask::SavePart(component) => self.save_part(component),
            Ask::Rescale(ask) => self.rescale(ask),
            Ask::Work(ask) => self.work(ask),
            Ask::SelectOther(step) => self.hand.other.asked(step),
            Ask::Clip(request) => self.clip(request),
            Ask::Paste => self.paste(Origin::Key),
            Ask::Font(asked) => self.font(asked),
            Ask::Rename(ask) => self.rename(ask),
            Ask::PlaneFace(ask) => self.plane_face(ask),
            Ask::Delete(ask) => self.delete(ask),
            Ask::Unlink(ask) => super::unlink::answered(self, ask),
            Ask::SeatLost(ask) => super::seats::answered(self, ask),
            Ask::SelectAll => self.select_all(),
            Ask::FocusSearch => self.focus_search(),
            Ask::OpenRecent(path) => self.open_recent(&path),
            Ask::ClearRecent => self.clear_recent(),
            Ask::CloseStart => self.hand.start = crate::program::StartScreenState::Closed,
            Ask::UpdatesSeen => self.world.updates.seen(),
            Ask::CrashesSeen => self.crashes_seen(),
            Ask::GraphicsBackToNormal => self.graphics_back_to_normal(),
            Ask::Expand(ask) => self.expand(ask),
            Ask::Say(notice) => self.say(notice, Source::Window),
            Ask::Open(opening) => self.open(opening, Press::Opens),
            Ask::Toggle(opening) => self.open(opening, Press::Toggles),
            Ask::Quit => self.quit(),
        }
    }

    /// Undo with the tool in hand let past its box: a tool whose box takes Undo starts again first, empty, its
    /// draft not laid ([`ToolEvent::Undo`]), then the document's last step is taken back unless the box stood at a
    /// record not made yet ([`qymcad_tool::ToolView::undo_at_box`]).
    fn undo_past_box(&mut self) -> UndoOutcome {
        let at_box = self.hand.tools.undo_at_box();
        if at_box != UndoAtBox::Past {
            self.tool_event(ToolEvent::Undo);
        }
        match at_box {
            UndoAtBox::Closes => UndoOutcome::Nothing,
            UndoAtBox::Past | UndoAtBox::ClosesAndUndoes => self.world.session.undo(),
        }
    }

    /// "3D ORBIT" of the View menu ticked: the 3D view in front of the sheet of the sketch open, or the sheet again.
    fn orbit_3d(&mut self, tick: qymcad_tool::Lit) {
        let loan = match tick {
            qymcad_tool::Lit::On => qymcad_session::ViewLoan::Space,
            qymcad_tool::Lit::Off => qymcad_session::ViewLoan::GiveBack,
        };
        let _lent = self.world.session.lend_view(loan);
    }

    /// THE VIEW FRAMED round the whole scene as it is drawn now.
    fn fit_view(&mut self) {
        let hand = crate::scene::held_ask(self);
        let scene = crate::scene::scene_now(&self.world, &hand, &mut qymcad_scene::SceneCache::default());
        if let Some(change) = qymcad_raster::fit_whole(&scene) {
            let _applied = self.world.session.view(change);
        }
    }

    /// Words for the person on the session's board.
    pub(crate) fn say(&mut self, notice: Notice, source: Source) {
        self.world.session.say(notice, source);
    }

    /// RUN AN OPERATION through the session's edit door. The door says its refusal on the board itself, once: said
    /// here again, one click on the cross of a held connector was refused twice.
    pub(crate) fn operation(&mut self, request: &OpRequest) {
        let _answered = self.operation_answered(request);
    }

    /// An operation run as [`Program::operation`] runs it, what the door did handed back: a door that says what the
    /// step came to says it only once the step is made. The refusal is the door's to say, as for every caller.
    pub(crate) fn operation_answered(&mut self, request: &OpRequest) -> OpOutcome {
        self.world.session.run(request)
    }

    /// The detail a mesh file is written at asked before its file.
    fn mesh_detail(&mut self, choice: ExportChoice) {
        self.hand.mesh_export = Some(choice);
        self.hand.shell_asks.push(ShellRequest::Open(DialogId::new(dialogs::MESH_DETAIL)));
    }

    /// A COMPONENT ASKED TO BE SAVED AS A PART: its picture drawn, the window of the saving opened, what to type said.
    fn save_part(&mut self, component: qymcad_doc::Id<qymcad_doc::ComponentRec>) {
        let asked = crate::panels::save_part::asked(&self.world, component, self.hand.saving_part.as_ref());
        self.hand.saving_part = Some(asked);
        let hint = Phrase::new(key!("lib-save-hint"));
        self.say(Notice { tone: qymcad_phrase::Tone::Info, phrase: hint }, Source::Window);
        self.hand.shell_asks.push(ShellRequest::Open(DialogId::new(dialogs::SAVE_PART)));
    }

    /// THE COMPONENT WORKED IN CHANGED FROM `worked_in` - a step into or out of one, an undo or a redo taking back the
    /// one worked in: the tool in hand, taken for the component left, is put down, of this workbench or another; a step
    /// that stayed in it leaves the tool in hand.
    fn left_component(&mut self, worked_in: &qymcad_ops::ContextPath) {
        if self.world.session.read().context() != worked_in && self.hand.tools.held_tool().is_some() {
            let effects = self.hand.tools.put_down(qymcad_tool::PutDownWhy::WorkbenchLeft);
            self.carry_out(effects);
        }
    }

    /// THE DOCUMENT WAS REPLACED by another, opened or made new: the tool in hand, taken in the document gone, is put
    /// down. Reported behaviour: a fillet taken in a part of one project stood in hand at the root of the assembly of
    /// the project opened after it, its picks gone.
    pub(super) fn left_document(&mut self) {
        let now = self.world.session.read().replaced();
        if now == self.hand.document {
            return;
        }
        self.hand.document = now;
        crate::laid::document_replaced(&mut self.world);
        if self.hand.tools.held_tool().is_some() {
            let effects = self.hand.tools.put_down(qymcad_tool::PutDownWhy::WorkbenchLeft);
            self.carry_out(effects);
        }
    }

    /// The person left the workbench worked in: its tool is put down.
    fn left_bench(&mut self) {
        let active = self.world.active_bench();
        let held = self.hand.tools.held_tool().map(|tool| tool.bench.clone());
        if held.is_some() && held != active {
            let effects = self.hand.tools.put_down(qymcad_tool::PutDownWhy::WorkbenchLeft);
            self.carry_out(effects);
        }
    }

    /// A REQUEST OF THE FILES DOOR, and what its answer asks of the window.
    pub(crate) fn file(&mut self, request: FileRequest) {
        let outcome = self.world.session.file(request);
        self.file_outcome(outcome);
        self.open_wanted_chooser();
    }

    /// THE CHOOSER OF A FILE TO OPEN OR A TEMPLATE, once the document may be left: at once when it is clean, after
    /// the question about unsaved work is answered, or after the save it asked for lands - the released program asked
    /// before its chooser came up.
    pub(crate) fn open_wanted_chooser(&mut self) {
        if self.hand.choosing.is_some() {
            return;
        }
        let Some(choice) = self.world.session.take_chooser() else { return };
        let purpose = match choice {
            Choice::Open => ChooseFor::Open,
            Choice::Template => ChooseFor::Template,
        };
        self.choose(&ChosenFor::File(purpose));
    }

    fn file_outcome(&mut self, outcome: FileOutcome) {
        match outcome {
            FileOutcome::Started(_) | FileOutcome::Queued | FileOutcome::Done => {}
            FileOutcome::Asking(_) => self.hand.shell_asks.push(ShellRequest::Open(DialogId::new(dialogs::UNSAVED))),
            FileOutcome::NeedsPath => self.choose(&ChosenFor::File(ChooseFor::SaveAs)),
            FileOutcome::Refused(refusal) => self.say(Notice::of(&refusal), Source::File),
        }
    }

    /// THE ANSWER ABOUT UNSAVED WORK: the dialog closes, the files door goes on, and a close that waited for it is
    /// asked again.
    fn unsaved(&mut self, answer: UnsavedAnswer) {
        self.hand.shell_asks.push(ShellRequest::Close(DialogId::new(dialogs::UNSAVED)));
        let outcome = self.world.session.unsaved(answer);
        self.file_outcome(outcome);
        self.after_unsaved(answer);
    }

    /// A FILE WAITING TO LAND answered: landed at the scale given, as one step, or dropped and said so.
    fn landing(&mut self, answer: PendingAnswer) {
        self.hand.shell_asks.push(ShellRequest::Close(DialogId::new(crate::panels::landing::IMPORT_SCALE)));
        let dropped = answer == PendingAnswer::Drop;
        let drawing = crate::panels::seat::waits(self);
        let outcome = self.world.session.answer(answer);
        crate::panels::landing::remember_units(&mut self.world);
        match outcome {
            OpOutcome::Refused(refusal) => self.say(Notice::of(&refusal), Source::Document),
            OpOutcome::Unchanged if dropped => {
                let said = if drawing { AppSaid::DrawingDropped } else { AppSaid::ImportDropped };
                self.say(Notice::of(&said), Source::Document);
            }
            // A DRAWING LANDED IS OPENED: its sketch entered, how many curves came in said
            OpOutcome::Done { made, .. } if drawing => {
                if let Some(sketch) = crate::panels::seat::landed_sketch(&made) {
                    // a drawing brought in while a sketch was open opens in its place
                    if self.world.sketch().is_some() {
                        self.sketch_scope(SketchScopeChange::Leave);
                    }
                    self.sketch_scope(SketchScopeChange::Enter(sketch));
                    let curves = self.world.session.read().doc().sketch(sketch).map_or(0, |s| s.entities.len());
                    self.say(Notice::of(&AppSaid::DrawingLanded { curves }), Source::Document);
                }
            }
            OpOutcome::Done { .. } | OpOutcome::Pending | OpOutcome::Busy | OpOutcome::Unchanged => {}
        }
    }

    /// OPEN A FILE CHOOSER for `purpose`; the shell holds the person's input until it answers.
    pub(crate) fn choose(&mut self, purpose: &ChosenFor) {
        if self.hand.choosing.is_some() {
            return;
        }
        let (chooser, filters, wanted) = match purpose {
            ChosenFor::File(ChooseFor::Open) => {
                (Chooser::Open, filters(|format| format.id == FormatId::Qcad), ChooserFor::Open)
            }
            ChosenFor::File(ChooseFor::SaveAs) => {
                (Chooser::Save, filters(|format| format.id == FormatId::Qcad), ChooserFor::SaveAs)
            }
            ChosenFor::File(ChooseFor::Import) => {
                // every format read, together first, then each on its own, as the released chooser of an import
                let imported = qymcad_io::choosable(qymcad_io::Choose::Import(qymcad_io::Want::Anything));
                let each = filters(|format| imported.iter().any(|taken| taken.id == format.id));
                let all = FileFilter {
                    name: Phrase::new(key!("pk-import-all")),
                    extensions: each.iter().flat_map(|filter| filter.extensions.iter().cloned()).collect(),
                };
                (Chooser::Open, std::iter::once(all).chain(each).collect(), ChooserFor::Import)
            }
            ChosenFor::File(ChooseFor::Export(ExportChoice { format: id, of, .. })) => {
                let extension = id.format().extensions.first().copied().unwrap_or_default();
                let stem = self.export_stem(of);
                (Chooser::Save, filters(|format| format.id == *id), ChooserFor::Export { extension, stem })
            }
            ChosenFor::File(ChooseFor::Template) => {
                (Chooser::Open, filters(|format| format.id == FormatId::Qcad), ChooserFor::Template)
            }
            // a profile of the settings is a RON file, offered under the released name
            ChosenFor::File(ChooseFor::ProfileExport) => {
                (Chooser::Save, super::said::profile_filter(), ChooserFor::Open)
            }
            ChosenFor::File(ChooseFor::ProfileImport) => {
                (Chooser::Open, super::said::profile_filter(), ChooserFor::Open)
            }
            ChosenFor::Tool(_) => (Chooser::Open, Vec::new(), ChooserFor::Open),
        };
        let start = self.world.session.read().chooser_start(wanted);
        let file_name = match purpose {
            ChosenFor::File(ChooseFor::ProfileExport) => Some(super::said::PROFILE_NAME.to_owned()),
            ChosenFor::File(_) | ChosenFor::Tool(_) => start.file_name,
        };
        self.open_chooser(qymcad_home::FileAsk { chooser, folder: start.folder, file_name, filters }, purpose.clone());
    }

    /// THE NAME AN EXPORT OF `of` IS OFFERED UNDER (at most [`EXPORT_STEM_MOST`] characters, the outer assemblies left
    /// out first): for one component or one sketch, the names of its row's path in the tree - the assemblies down to
    /// it, then it - each made a safe part of a file name and joined by `_` (`Torso_Head_Ear.step`, a sketch
    /// `Torso_Head_Ear_Sketch 1.svg`); `None` for the whole document or its root, offered under the document's own
    /// name. Reported behaviour: a part exported from its row was offered under the name of the project.
    fn export_stem(&self, of: &crate::ask::ExportOf) -> Option<qymcad_home::FileStem> {
        let read = self.world.session.read();
        let view = read.doc();
        let record = match of {
            crate::ask::ExportOf::Everything => return None,
            crate::ask::ExportOf::Component(component) if *component == view.root() => return None,
            crate::ask::ExportOf::Component(component) => AnyId::Component(*component),
            crate::ask::ExportOf::Sketch(sketch) => AnyId::Sketch(*sketch),
        };
        let words = &self.world.words;
        let mut pieces: Vec<String> = qymcad_doc::record_place(view, record)?
            .path
            .steps
            .iter()
            .map(|step| {
                let name = crate::panels::said_name(words, view, step.item);
                qymcad_home::safe_file_stem(&name).as_str().to_owned()
            })
            .collect();
        // a path too long for a file name loses its outer assemblies first: the name of what is written stays
        while pieces.len() > 1 && pieces.join("_").chars().count() > EXPORT_STEM_MOST {
            pieces.remove(0);
        }
        (!pieces.is_empty()).then(|| qymcad_home::safe_file_stem(&pieces.join("_")))
    }

    /// A FILE THE TOOL IN HAND ASKED FOR (a font from a file): chosen, then told to the tool's field.
    pub(crate) fn choose_for_tool(&mut self, wanted: FileWanted) {
        // a font is chosen in the program's own window of the fonts, the system's chooser behind its "From a file..."
        let filters = match &wanted.kinds {
            FileKinds::Fonts => {
                self.hand.font_for = Some(wanted.into);
                let fonts = DialogId::new(crate::panels::font_window::FONTS);
                self.hand.shell_asks.push(ShellRequest::Open(fonts));
                return;
            }
            FileKinds::Formats(codes) => {
                filters(|format| codes.iter().any(|code| format.extensions.contains(&code.as_str())))
            }
        };
        let ask = qymcad_home::FileAsk { chooser: Chooser::Open, folder: None, file_name: None, filters };
        self.open_chooser(ask, ChosenFor::Tool(wanted.into));
    }

    /// What the window of the fonts asked: the face into the field it was opened for, or the system's chooser of a
    /// font file for that field.
    fn font(&mut self, asked: crate::ask::FontAsk) {
        let Some(into) = self.hand.font_for.take() else { return };
        match asked {
            crate::ask::FontAsk::Face(text) => {
                self.tool_event(ToolEvent::Typed(qymcad_tool::FieldTyped { field: into, text }));
            }
            crate::ask::FontAsk::FromFile => {
                let ask =
                    qymcad_home::FileAsk { chooser: Chooser::Open, folder: None, file_name: None, filters: Vec::new() };
                self.open_chooser(ask, ChosenFor::Tool(into));
            }
            crate::ask::FontAsk::Left => {}
        }
    }

    fn open_chooser(&mut self, ask: qymcad_home::FileAsk, purpose: ChosenFor) {
        let answer = self.world.os.choose(ask);
        self.hand.choosing = Some(Choosing { answer, purpose });
        self.hand.shell_asks.push(ShellRequest::Modal(ModalChange::Begin(ModalWait::FileChooser)));
    }

    /// WHAT THE FILE CHOOSER ANSWERED, once it has: the path goes where it was asked for.
    pub(crate) fn poll_chooser(&mut self) {
        let Some(choosing) = &self.hand.choosing else { return };
        let chosen = match choosing.answer.try_recv() {
            Ok(chosen) => chosen,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Chosen::Nothing,
        };
        let Some(Choosing { purpose, .. }) = self.hand.choosing.take() else { return };
        self.hand.shell_asks.push(ShellRequest::Modal(ModalChange::End(ModalWait::FileChooser)));
        let choice = match purpose {
            ChosenFor::File(ChooseFor::Open) => Some(Choice::Open),
            ChosenFor::File(ChooseFor::Template) => Some(Choice::Template),
            ChosenFor::File(_) | ChosenFor::Tool(_) => None,
        };
        if let Some(choice) = choice {
            let path = match chosen {
                Chosen::Path(path) => Some(path),
                Chosen::Nothing => None,
            };
            self.file(FileRequest::Chosen(ChosenFile { choice, path }));
            return;
        }
        let Chosen::Path(path) = chosen else { return };
        match purpose {
            ChosenFor::File(ChooseFor::Open | ChooseFor::Template) => {}
            ChosenFor::File(ChooseFor::SaveAs) => self.file(FileRequest::SaveAs(path)),
            ChosenFor::File(ChooseFor::Import) => {
                let names = qymcad_session::ShownNames::of(&self.world.session.read().doc(), &|name| {
                    self.world.words.name(name)
                });
                self.file(FileRequest::Import(ImportRequest { from: ImportFrom::File(path), names }));
            }
            ChosenFor::File(ChooseFor::Export(choice)) => {
                self.file(crate::panels::file_menu::export_request(&self.world, choice, path));
            }
            ChosenFor::File(ChooseFor::ProfileExport) => match self.world.store.export_profile(&path) {
                Ok(()) => {
                    let phrase = Phrase::new(key!("settings-profile-saved")).with("path", Arg::path(&path));
                    self.say(Notice { tone: qymcad_phrase::Tone::Done, phrase }, Source::Window);
                }
                Err(refusal) => self.say(super::said::profile_failed(&refusal), Source::Window),
            },
            ChosenFor::File(ChooseFor::ProfileImport) => match self.world.store.import_profile(&path) {
                Ok(applied) => {
                    self.settings_applied(applied);
                    let phrase = Phrase::new(key!("settings-profile-loaded"));
                    self.say(Notice { tone: qymcad_phrase::Tone::Done, phrase }, Source::Window);
                }
                Err(refusal) => self.say(super::said::profile_failed(&refusal), Source::Window),
            },
            ChosenFor::Tool(into) => self.tool_event(ToolEvent::FileChosen(FileChosen { into, path })),
        }
    }

    /// THE ADD-ON WORKED IN chosen on the path bar, or none: the tool in hand put down first, as its workbench gives
    /// the window over; an add-on that is not on is not chosen.
    fn choose_add_on(&mut self, chosen: Option<qymcad_tool::WorkbenchId>) {
        let chosen = chosen.filter(|id| self.world.add_on_lit(id));
        if chosen != self.world.add_on {
            self.tool_request(qymcad_tool::ToolRequest::PutDown, Origin::Button);
            // the sketch open is finished first: its sheet is no view of an add-on, and its view put aside lies under
            // the view of the CAD
            if chosen.is_some() && self.world.sketch().is_some() {
                self.answer(Ask::Sketch(SketchScopeChange::Leave));
            }
            crate::laid::set_add_on(&mut self.world, chosen);
        }
    }

    /// A SWITCH OF THE PATH BAR OR OF A PANEL SET: one a settings row holds through the settings, so the row shows
    /// what the chip set; one the bar holds kept for the while the program runs.
    fn set_switch(&mut self, asked: SwitchAsk) {
        // the tool in hand that holds the same switch follows the mode, as the mode follows the tool's
        if let Some(is) = super::keys::tool_switch(self, &asked) {
            self.tool_event(ToolEvent::Switched(is));
        }
        let SwitchAsk { switch, lit } = asked;
        let declared = self.world.registry.path_switches().iter();
        let held = declared.into_iter().find(|owned| owned.bench == switch.bench && owned.item.key == switch.key);
        match held.and_then(|owned| owned.item.setting_to(lit)) {
            Some(change) => self.settings(SettingsAsk::Change(change)),
            None => {
                for at in self.world.registry.held_as(&switch) {
                    self.world.switches.insert(at, lit);
                }
            }
        }
    }

    /// A SETTING CHANGED through the store's one door, and the effects it names carried out.
    pub(crate) fn settings(&mut self, asked: SettingsAsk) {
        let applied = match asked {
            SettingsAsk::Change(change) => match self.world.store.apply(change) {
                Ok(applied) => applied,
                Err(refused) => {
                    self.say(Notice::of(&refused), Source::Window);
                    return;
                }
            },
            SettingsAsk::Reset(page) => {
                let applied = self.world.store.reset_page(&page);
                self.settings_applied(applied);
                // the section named back at its factory values, as the released window said it
                if let Some(name) = page.label() {
                    let name = Arg::Phrase(Box::new(Phrase::new(name)));
                    let phrase = Phrase::new(key!("settings-reset-done")).with("name", name);
                    self.say(Notice { tone: qymcad_phrase::Tone::Done, phrase }, Source::Window);
                }
                return;
            }
        };
        self.settings_applied(applied);
    }

    /// What a changed record answered carried out: its notes said, its effects performed by their owners.
    fn settings_applied(&mut self, applied: qymcad_settings::Applied) {
        for phrase in applied.notes {
            self.say(Notice { tone: qymcad_phrase::Tone::Warning, phrase }, Source::Window);
        }
        if let qymcad_settings::Saved::NotWritten(refusal) = &applied.saved {
            self.say(Notice::of(refusal), Source::Window);
        }
        for effect in applied.effects {
            self.effect_of_setting(&effect);
        }
        // The steps a handle and a drag snap to, and the decimals a number dragged into a field is rounded to, are read
        // by the tools at every step: no effect names them.
        self.world.tool_settings.snap = self.world.store.settings().snap;
        self.world.tool_settings.numbers = self.world.store.settings().general.numbers;
    }

    /// AN EDIT OF THE COLOUR SCHEMES carried out by the look; a scheme it made or left is chosen through the setting,
    /// and what it says is said.
    fn scheme(&mut self, edit: qymcad_ui::SchemeEdit) {
        let edited = self.world.looks.edit_scheme(self.world.session.read().home(), edit, &self.world.words);
        if let Some(id) = edited.choose {
            let value = qymcad_settings::SettingValue::Resource(id);
            self.settings(SettingsAsk::Change(SettingsChange { field: qymcad_settings::FieldId::Scheme, value }));
        }
        // said under the buttons of the page of the schemes, as the released page said it, not on the line of messages
        self.world.looks.scheme_note = edited.said;
    }

    /// One effect of a changed setting, carried out by its owner.
    pub(crate) fn effect_of_setting(&mut self, effect: &Effect) {
        let settings = self.world.store.settings().clone();
        match effect {
            Effect::Language | Effect::HelpLanguage => {
                let words = Words::new(
                    std::sync::Arc::clone(&self.world.catalogue),
                    &settings.general.language,
                    &self.world.locale,
                    self.world.words.style(),
                )
                .with_numbers(settings.general.numbers);
                self.world.lifecycle.language(words.language().clone());
                self.world.plugin_words.speak(words.clone());
                if let Some(system) = &self.world.system {
                    system.speak(words.clone());
                }
                self.world.words = words;
            }
            Effect::Theme | Effect::IconThemes => self.world.looks.follow(&settings),
            // the projection and the field of view reach the camera at once, as the released setting turned the view
            Effect::RenderCache => {
                let projection = qymcad_view::projection_of(&settings.viewport);
                let _lens = self.world.session.view(qymcad_view::CameraChange::Lens { projection });
            }
            Effect::UiScale | Effect::Hotkeys | Effect::Restart => {}
            // every number the window writes from the next frame on with the decimals set, what is stored kept
            Effect::Numbers => self.world.words = self.world.words.clone().with_numbers(settings.general.numbers),
            Effect::KernelThreads | Effect::MeshDensity | Effect::UndoCap | Effect::Autosave | Effect::Recent => {
                self.world.session.settings_changed(settings.general.clone());
            }
            Effect::Layout => {
                let saved = super::benches::saved_layout(&settings);
                self.hand.shell_asks.push(ShellRequest::Layout(qymcad_shell::ShellChange::Restore(saved)));
            }
            Effect::Workbench(_) => {
                self.world.tool_settings.values =
                    crate::registry::tool_defaults(&self.world.store, &self.world.registry).values;
            }
            Effect::AddOns => self.rebuild_benches(),
        }
    }

    /// A COPY OR A CUT through the session's clipboard door; a refusal is said.
    pub(crate) fn clip(&mut self, request: ClipRequest) {
        if let ClipOutcome::Refused(refusal) = self.world.session.clip(request) {
            self.say(Notice::of(&refusal), Source::Window);
        }
    }

    /// WHAT A COPY OR A CUT ASKS of what is picked. In an open sketch it takes the copy or cut tool of the sketch's
    /// workbench with the geometry picked, which asks for the base point the geometry is held by - the tool in hand
    /// put down first, as taking any tool does; outside a sketch the components, else a node or a sketch, go to the
    /// clipboard at once. `None` when nothing picked can go to the clipboard: a mis-pressed key costs nothing, the
    /// tool in hand stays.
    pub(crate) fn clip_ask(world: &World, how: ClipHow, origin: Origin) -> Option<Ask> {
        let read = world.session.read();
        let records: Vec<AnyId> = read
            .selection()
            .items()
            .iter()
            .filter_map(|picked| match picked.item {
                ItemRef::Record(id) => Some(id),
                ItemRef::Body(_) | ItemRef::Laid(_) => None,
            })
            .collect();
        if world.sketch().is_some() {
            // a copy of nothing in a sketch says what to pick, as the released copy said, and leaves the tool in hand.
            // Reported behaviour: Ctrl+C said nothing, and the copy seemed not to work
            if !records.iter().any(|id| matches!(id, AnyId::Entity(_))) {
                let phrase = Phrase::new(key!("g-pick-for-copy"));
                return Some(Ask::Say(Notice { tone: qymcad_phrase::Tone::Info, phrase }));
            }
            let tool = match how {
                ClipHow::Copy => SKETCH_COPY,
                ClipHow::Move => SKETCH_CUT,
            };
            return bench_command(world, tool, origin);
        }
        let components: Vec<_> = records
            .iter()
            .filter_map(|id| if let AnyId::Component(component) = id { Some(*component) } else { None })
            .collect();
        if !components.is_empty() {
            return Some(Ask::Clip(ClipRequest::Components { components, how }));
        }
        records
            .iter()
            .find_map(|id| {
                if let AnyId::Node(node) = id {
                    Some(ClipRequest::Node(*node))
                } else if let AnyId::Sketch(sketch) = id {
                    Some(ClipRequest::Sketch { sketch: *sketch, how })
                } else if matches!(id, AnyId::Plane(_) | AnyId::Axis(_) | AnyId::Point(_)) {
                    // a datum is copied by the node that makes it, pasted as that node is: its command opened with its
                    // values. Reported behaviour: Ctrl+C did nothing on a datum
                    qymcad_doc::node_holding(read.doc(), *id).map(|node| ClipRequest::Node(node.id))
                } else {
                    None
                }
            })
            .map(Ask::Clip)
    }

    /// THE PASTE DOOR: what the clipboard holds, pasted through the session's clipboard into what is open - sketch
    /// geometry at the pointer into the open sketch, components into the assembly worked in - as one request of the
    /// edit door.
    pub(crate) fn paste(&mut self, origin: Origin) {
        let read = self.world.session.read();
        let Some(clip) = read.clipboard() else {
            self.say(Notice::of(&AppSaid::NothingToPaste), Source::Window);
            return;
        };
        let request = if let Some(sketch) = self.world.sketch() {
            // In a sketch the insert is the sketch's tool: the geometry follows the pointer held by its base point
            // and lands where the person clicks, again on every Ctrl+V.
            if clip.paste_geometry(sketch, Point2::ORIGIN).is_none() {
                self.say(Notice::of(&AppSaid::NothingToPaste), Source::Window);
                return;
            }
            match bench_command(&self.world, SKETCH_PASTE, origin) {
                Some(Ask::Command(command)) => self.run_command(&command),
                Some(_) | None => self.say(Notice::of(&AppSaid::NothingToPaste), Source::Window),
            }
            return;
        } else if let qymcad_session::Clip::Sketch { .. } = clip {
            // a sketch copied goes into the component selected, else the one worked in, as the released paste of the
            // tree put it, and onto a face or a datum plane selected. Reported behaviour: a sketch copied could not be
            // pasted, nor pasted onto another plane
            match sketch_landing(read) {
                Ok(landing) => clip.paste_sketch(read.doc(), &landing),
                Err(refusal) => {
                    self.say(Notice::of(&refusal), Source::Window);
                    return;
                }
            }
        } else if let Some(node) = clip.node(read.doc()) {
            // a node copied opens its command with its values as a new operation, its face taken on the body the part
            // worked in ends in now, and waits for a click and Enter, as the released paste of a feature did
            let doc = read.doc();
            let take = self.world.registry.again(&qymcad_tool::ReopenTarget::Node(node), &doc, origin);
            match take {
                Some(take) => self.take(take),
                None => self.say(Notice::of(&AppSaid::NothingToPaste), Source::Window),
            }
            return;
        } else {
            let doc = read.doc();
            let into = paste_into(read);
            if doc.component(into).is_some_and(|component| component.kind == ComponentKind::Part) {
                self.say(Notice::of(&AppSaid::PasteNeedsAssembly), Source::Window);
                return;
            }
            clip.paste_components(into)
        };
        match request {
            Some(request) => self.operation(&request),
            None => self.say(Notice::of(&AppSaid::NothingToPaste), Source::Window),
        }
    }

    /// A WINDOW OF THE PROGRAM opened (or, by `press`, closed when it is open), or a folder shown by the system.
    fn open(&mut self, opening: Opening, press: Press) {
        let dialog = match opening {
            Opening::Settings => dialogs::SETTINGS,
            Opening::Help => match qymcad_help::ArticleId::new(crate::panels::help::FRONT) {
                Some(front) => return self.open(Opening::Article(front), press),
                None => dialogs::HELP,
            },
            Opening::Article(article) => {
                // The help opens where the settings say: in the program's own window, or the same article on the site.
                if self.world.store.settings().general.help_opens == qymcad_settings::HelpOpens::OnSite {
                    let language = dialogs::help_language_of(&self.world);
                    let url = self.world.help.site_url(&language, &article).as_str().to_owned();
                    return self.open(Opening::Page(url), press);
                }
                let number = self.hand.article.as_ref().map_or(0, |asked| asked.number.wrapping_add(1));
                self.hand.article = Some(crate::program::ArticleAsked { article, number });
                dialogs::HELP
            }
            Opening::Hotkeys => {
                let number = self.hand.settings_page.as_ref().map_or(1, |asked| asked.number.wrapping_add(1));
                let page = qymcad_settings::PageId::MouseAndPick;
                let group = Some(qymcad_phrase::key!("settings-group-keys"));
                self.hand.settings_page = Some(crate::program::SettingsAsked { page, group, number });
                dialogs::SETTINGS
            }
            Opening::Support => dialogs::SUPPORT,
            Opening::SaveTemplate => dialogs::TEMPLATE,
            Opening::Page(url) => {
                if let Err(refusal) = self.world.os.open(&OsTarget::Page { url }) {
                    self.say(Notice::of(&refusal), Source::Window);
                }
                return;
            }
            Opening::Start => {
                self.hand.start = crate::program::StartScreenState::Asked;
                dialogs::START
            }
            Opening::About => dialogs::ABOUT,
            Opening::DocProps => dialogs::DOC_PROPS,
            Opening::Library => dialogs::LIBRARY,
            Opening::Params => dialogs::PARAMS,
            Opening::Faults => dialogs::FAULTS,
            Opening::Report => dialogs::REPORT,
            Opening::Updates => {
                self.world.updates.ask_by_hand(&mut self.world.store);
                dialogs::UPDATES
            }
            Opening::UpdatesShown => dialogs::UPDATES,
            Opening::Folder(path) => {
                if let Err(refusal) = self.world.os.open(&OsTarget::Folder { path }) {
                    self.say(Notice::of(&refusal), Source::Window);
                }
                return;
            }
            Opening::Resources(kind) => {
                let path = self.world.session.read().home().folder(qymcad_home::Folder::Resource(kind));
                let shown =
                    qymcad_home::made_folder(&path).and_then(|()| self.world.os.open(&OsTarget::Folder { path }));
                if let Err(refusal) = shown {
                    self.say(Notice::of(&refusal), Source::Window);
                }
                return;
            }
        };
        let id = DialogId::new(dialog);
        self.hand.shell_asks.push(match press {
            Press::Opens => ShellRequest::Open(id),
            Press::Toggles => ShellRequest::Toggle(id),
        });
    }
}

/// What a press of an item that names a window does to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    /// It opens.
    Opens,
    /// It opens when closed and closes when open.
    Toggles,
}
