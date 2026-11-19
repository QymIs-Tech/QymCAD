//! "REPORT A PROBLEM" (Help menu): what the person writes, what goes with it, and where it is sent.
//!
//! There is no network here: sending straight to a tracker would need a token in the binary of an open program. The
//! program does the half a person cannot - it gathers the files into one folder of the home and fills the issue form
//! in advance through the address ([`qymcad_diag::issue_url`]); the folder is opened, ready to drag from.
//!
//! THE DOCUMENT IS NEVER ATTACHED BY DEFAULT: an issue is public for ever and a model is the person's own work, so its
//! tick is theirs to make, with the consequence written beside it. The picture of the window is asked of the system
//! when the files are gathered and written into the folder when it comes, a frame or more later.

use egui_phosphor::regular as ph;
use qymcad_diag::{
    Attachment, BuildStamp, CrashReport, DiagnosticBlock, OsLine, ProblemDraft, ReportFolder, ReportSources, UrlBudget,
    collect_report, issue_url,
};
use qymcad_notice::Notice;
use qymcad_phrase::{Key, Phrase, Tone, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};
use qymcad_ui::glyph_words;
use qymcad_ui::{NoticeSize, say as voice};

use super::dialogs::REPORT;
use crate::ask::{Ask, Opening};
use crate::program::Program;

/// The width the window opens at, points, as the released window's.
const WINDOW_WIDTH: f32 = 540.0;
/// The rows of the field of what happened and of the steps.
const LONG_ROWS: usize = 3;
/// The rows of the field of what was expected.
const SHORT_ROWS: usize = 2;
/// The name of the picture of the window in the folder of the report.
const PICTURE: &str = "window.png";

/// A FIELD OF THE REPORT: its caption, the example under it while it is empty, and its rows.
struct ReportField {
    caption: Key,
    hint: Option<Key>,
    rows: usize,
}

/// The fields of the report, in the order of the draft: what happened, what was expected, how to repeat it.
const FIELDS: [ReportField; 3] = [
    ReportField { caption: key!("report-what"), hint: Some(key!("report-what-hint")), rows: LONG_ROWS },
    ReportField { caption: key!("report-expected"), hint: None, rows: SHORT_ROWS },
    ReportField { caption: key!("report-steps"), hint: Some(key!("report-steps-hint")), rows: LONG_ROWS },
];

/// A TICK OF WHAT TRAVELS WITH THE REPORT: the attachment and its words.
struct AttachTick {
    attachment: Attachment,
    caption: Key,
}

/// The ticks of the attachments, as the released window listed them.
const TICKS: [AttachTick; 4] = [
    AttachTick { attachment: Attachment::Environment, caption: key!("report-attach-env") },
    AttachTick { attachment: Attachment::Screenshot, caption: key!("report-attach-shot") },
    AttachTick { attachment: Attachment::LastCrash, caption: key!("report-attach-crash") },
    AttachTick { attachment: Attachment::Document, caption: key!("report-attach-doc") },
];

/// THE WINDOW OF A REPORT: the draft typed, the folder last gathered, whether a picture of the window is awaited.
#[derive(Default)]
pub(crate) struct ReportWindow {
    draft: ProblemDraft,
    gathered: Option<ReportFolder>,
    picture: Picture,
}

/// Whether a picture of the window is on its way to the folder of the report.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Picture {
    /// None is awaited.
    #[default]
    None,
    /// Asked of the system, not come yet.
    Awaited,
}

impl Dialog<Ask> for ReportWindow {
    fn id(&self) -> DialogId {
        DialogId::new(REPORT)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::BUG, key!("report-title"))
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(WINDOW_WIDTH, 0.0)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let mut asks: Vec<Ask> = self.take_picture(ui).into_iter().collect();
        let world = &program.world;
        let words = &world.words;
        ui.label(words.say_key(key!("report-intro")));
        ui.add_space(8.0);
        let ProblemDraft { what, expected, steps, attach } = &mut self.draft;
        for (field, text) in FIELDS.iter().zip([what, expected, steps]) {
            ui.label(words.say_key(field.caption));
            let mut field_drawn = egui::TextEdit::multiline(text).desired_rows(field.rows).desired_width(f32::INFINITY);
            if let Some(hint) = field.hint {
                field_drawn = field_drawn.hint_text(words.say_key(hint));
            }
            let _field = ui.add(field_drawn);
            ui.add_space(6.0);
        }
        ui.separator();
        ui.label(egui::RichText::new(words.say_key(key!("report-attach"))).strong());
        let read = world.session.read();
        let document = read.file().path.clone();
        for tick in &TICKS {
            let attachment = tick.attachment;
            let caption = tick.caption;
            let mut ticked = attach.contains(&attachment);
            let can = attachment != Attachment::Document || document.is_some();
            if ui.add_enabled(can, egui::Checkbox::new(&mut ticked, words.say_key(caption))).changed() {
                let _changed = if ticked { attach.insert(attachment) } else { attach.remove(&attachment) };
            }
        }
        // the document is the person's own work and the tracker is public for ever: the consequence is written where
        // the tick is made
        if document.is_none() {
            ui.label(egui::RichText::new(words.say_key(key!("report-doc-unsaved"))).weak().small());
        } else if attach.contains(&Attachment::Document) {
            let public = Notice { tone: Tone::Warning, phrase: Phrase::new(key!("report-doc-public")) };
            let _public = voice(ui, &public, NoticeSize::Line, &world.looks.palette, words);
        }
        ui.add_space(10.0);
        let ready = !self.draft.what.trim().is_empty();
        let block = DiagnosticBlock::new(BuildStamp::of_this_build(), OsLine::of_this_machine());
        let mut gather = false;
        let mut form = false;
        let _buttons = ui.horizontal(|ui| {
            let need = words.say_key(key!("report-need-what"));
            let collect = egui::Button::new(glyph_words(ph::FOLDER_OPEN, &words.say_key(key!("report-collect"))));
            gather = ui.add_enabled(ready, collect).on_disabled_hover_text(need.as_str()).clicked();
            let open = egui::Button::new(glyph_words(ph::ARROW_SQUARE_OUT, &words.say_key(key!("report-open-form"))));
            form = ui.add_enabled(ready, open).on_disabled_hover_text(need).clicked();
        });
        if gather {
            let home = read.home();
            let sources = ReportSources {
                screenshot: None,
                last_crash: CrashReport::newest(home).map(|report| report.file),
                document: document.clone(),
            };
            // the picture of the window comes from the system a frame or more later: it is written into the folder when
            // it comes, and is not counted missing meanwhile
            let mut gathered_now = self.draft.clone();
            let picture = gathered_now.attach.remove(&Attachment::Screenshot);
            match collect_report(home, &gathered_now, &block, &sources) {
                Ok(folder) => {
                    if picture {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                        self.picture = Picture::Awaited;
                    }
                    asks.push(Ask::Open(Opening::Folder(folder.folder.clone())));
                    asks.extend(
                        folder
                            .missing
                            .iter()
                            .map(|phrase| Ask::Say(Notice { tone: Tone::Warning, phrase: phrase.clone() })),
                    );
                    self.gathered = Some(folder);
                }
                Err(refusal) => asks.push(Ask::Say(Notice::of(&refusal))),
            }
        }
        if form {
            asks.push(Ask::Open(Opening::Page(issue_url(&self.draft, &block, UrlBudget::default()).0)));
        }
        if let Some(gathered) = &self.gathered {
            ui.separator();
            ui.label(words.say_key(key!("report-collected")));
            let shown = gathered.folder.display().to_string();
            ui.label(egui::RichText::new(shown.as_str()).monospace().small());
            if ui.button(glyph_words(ph::COPY, &words.say_key(key!("report-copy-path")))).clicked() {
                ui.ctx().copy_text(shown);
            }
        }
        DialogOutcome::Open(asks)
    }
}

impl ReportWindow {
    /// THE PICTURE OF THE WINDOW CAME BACK: written into the folder last gathered. Read every frame the window is
    /// drawn; does nothing until it has come. A picture that could not be written is said.
    fn take_picture(&mut self, ui: &egui::Ui) -> Option<Ask> {
        if self.picture != Picture::Awaited {
            return None;
        }
        let Some(folder) = self.gathered.as_ref().map(|gathered| gathered.folder.clone()) else {
            self.picture = Picture::None;
            return None;
        };
        let shot = ui.input(|input| {
            input.events.iter().find_map(|event| {
                if let egui::Event::Screenshot { image, .. } = event {
                    Some(std::sync::Arc::clone(image))
                } else {
                    None
                }
            })
        });
        let image = shot?;
        self.picture = Picture::None;
        let [width, height] = image.size;
        let size = qymcad_raster::PixelSize {
            width: u32::try_from(width).unwrap_or(0),
            height: u32::try_from(height).unwrap_or(0),
        };
        // egui's colours are premultiplied, as the picture holds them; the one encoder writes them straight
        let pixels = image
            .pixels
            .iter()
            .map(|pixel| {
                let [r, g, b, a] = pixel.to_array();
                qymcad_raster::Rgba8 { r, g, b, a }
            })
            .collect();
        let png = qymcad_raster::Picture::new(size, pixels).and_then(|picture| picture.png());
        let written = png.is_ok_and(|bytes| qymcad_home::write_atomically(&folder.join(PICTURE), &bytes).is_ok());
        let missing = Phrase::new(key!("report-missing-screenshot"));
        (!written).then_some(Ask::Say(Notice { tone: Tone::Warning, phrase: missing }))
    }
}
