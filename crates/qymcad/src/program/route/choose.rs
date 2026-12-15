//! THE CHOOSER OF THE SYSTEM, FROM ITS OPENING TO ITS ANSWER: which chooser a purpose puts up, with which kinds of
//! files and from which folder, and where the path chosen goes - the files door of the session, the field of the tool
//! in hand, the profile of the settings, the bytes a workbench made. The one job owned here: a path asked of the
//! person and carried to what asked for it.

use std::sync::mpsc::{Receiver, TryRecvError};

use qymcad_home::{Chooser, Chosen, FileFilter};
use qymcad_io::FormatId;
use qymcad_notice::{Notice, Source};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_session::{Choice, ChooserFor, ChosenFile, FileRequest, ImportFrom, ImportRequest};
use qymcad_shell::{DialogId, ModalChange, ModalWait, ShellRequest};
use qymcad_tool::{FieldKey, FileChosen, FileKinds, FileWanted, ToolEvent};

use super::{Program, clip, filters};
use crate::ask::{ChooseFor, ExportChoice};

/// What a path being chosen is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChosenFor {
    /// A request of the files door.
    File(ChooseFor),
    /// The field of words of the tool in hand.
    Tool(FieldKey),
    /// Bytes a workbench made, written into the file chosen.
    Written(qymcad_tool::BenchFile),
    /// Files a workbench made, written into the folder chosen.
    WrittenAll(Vec<qymcad_tool::BenchFile>),
}

/// A FILE CHOOSER OPEN: where its answer comes, and what the path is for.
pub(crate) struct Choosing {
    answer: Receiver<Chosen>,
    purpose: ChosenFor,
}

impl Program {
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
                let extension = id.format().extensions.first().copied().unwrap_or_default().to_owned();
                let stem = self.export_stem(of);
                (Chooser::Save, filters(|format| format.id == *id), ChooserFor::Export { extension, stem })
            }
            ChosenFor::File(ChooseFor::Template) => {
                (Chooser::Open, filters(|format| format.id == FormatId::Qcad), ChooserFor::Template)
            }
            // a profile of the settings is a RON file, offered under the released name
            ChosenFor::File(ChooseFor::ProfileExport) => {
                (Chooser::Save, crate::program::said::profile_filter(), ChooserFor::Open)
            }
            ChosenFor::File(ChooseFor::ProfileImport) => {
                (Chooser::Open, crate::program::said::profile_filter(), ChooserFor::Open)
            }
            ChosenFor::Tool(_) => (Chooser::Open, Vec::new(), ChooserFor::Open),
            ChosenFor::Written(file) => {
                let filter = clip::file_filter(Phrase::new(file.kind), &[file.extension.as_str()]);
                let wanted = ChooserFor::Export { extension: file.extension.clone(), stem: Some(file.stem.clone()) };
                (Chooser::Save, vec![filter], wanted)
            }
            ChosenFor::WrittenAll(_) => (Chooser::Folder, Vec::new(), ChooserFor::ExportFolder),
        };
        let start = self.world.session.read().chooser_start(wanted);
        let file_name = match purpose {
            ChosenFor::File(ChooseFor::ProfileExport) => Some(crate::program::said::PROFILE_NAME.to_owned()),
            ChosenFor::File(_) | ChosenFor::Tool(_) | ChosenFor::Written(_) | ChosenFor::WrittenAll(_) => {
                start.file_name
            }
        };
        self.open_chooser(qymcad_home::FileAsk { chooser, folder: start.folder, file_name, filters }, purpose.clone());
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
    pub(super) fn font(&mut self, asked: crate::ask::FontAsk) {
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
            ChosenFor::File(_) | ChosenFor::Tool(_) | ChosenFor::Written(_) | ChosenFor::WrittenAll(_) => None,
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
                Err(refusal) => self.say(crate::program::said::profile_failed(&refusal), Source::Window),
            },
            ChosenFor::File(ChooseFor::ProfileImport) => match self.world.store.import_profile(&path) {
                Ok(applied) => {
                    self.settings_applied(applied);
                    let phrase = Phrase::new(key!("settings-profile-loaded"));
                    self.say(Notice { tone: qymcad_phrase::Tone::Done, phrase }, Source::Window);
                }
                Err(refusal) => self.say(crate::program::said::profile_failed(&refusal), Source::Window),
            },
            ChosenFor::Tool(into) => self.tool_event(ToolEvent::FileChosen(FileChosen { into, path })),
            ChosenFor::Written(file) => {
                let ask = qymcad_session::BytesExportAsk {
                    bytes: file.bytes,
                    extension: file.extension,
                    kind: file.kind,
                    to: path,
                };
                self.file(FileRequest::ExportFile(ask));
            }
            ChosenFor::WrittenAll(files) => crate::program::replace::written_into(self, files, path),
        }
    }
}
