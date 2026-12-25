//! THE PROGRAM'S OWN WINDOWS besides the settings and the help: the start screen, the ways to support the author, and
//! the question of the name a template is saved under. Each answers requests of the program's type.
//!
//! The start screen comes up by itself only on a blank slate (nothing built, nothing brought in, no file) and goes as
//! soon as the document holds anything, never to come back by itself: a screen over somebody's work is closed without
//! being read. Asked for from the menu, it stands over work until it is closed. The recent files stand on its left,
//! where to begin on its right; the first lesson stands above the help, since "what do I do first" is asked before
//! "how does this work".

use egui_phosphor::regular as ph;
use qymcad_diag::{SupportWay, support_ways};
use qymcad_help::ArticleId;
use qymcad_home::{Folder, ResourceKind, safe_file_stem};
use qymcad_phrase::{Key, key};
use qymcad_session::{FileRequest, NewKind, Slate};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};
use qymcad_ui::glyph_words;

use super::dialogs::{CRASH, MESH_DETAIL, START, SUPPORT, TEMPLATE};
use crate::ask::{Ask, ChooseFor, ExportChoice, FileAsk, Opening};
use crate::program::{Program, StartScreenState};

/// The article of the first lesson.
const FIRST_LESSON: &str = "start/01-first-part";
/// The first page of the help.
const HELP_INDEX: &str = "index";
/// The widest name of a recent file the start screen shows whole, in characters; a longer one is cut, its path whole
/// in the hint: a button grows to its words and a path is longer than any window.
const NAME_CHARS: usize = 34;
/// The width of the column of the recent files, points.
const RECENT_WIDTH: f32 = 300.0;
/// The width of the column of where to begin, points.
const BEGIN_WIDTH: f32 = 240.0;
/// The height of the two columns, points: room for ten recent files.
const COLUMNS_HEIGHT: f32 = 260.0;
/// The side a QR code is shown at, points: half its 328 pixels, a whole number of points a module, so the nearest
/// pixels make modules of one width and a phone reads it.
const CODE_SIDE: f32 = 164.0;

/// The program's own windows.
pub(crate) fn all() -> Vec<Box<dyn Dialog<Ask>>> {
    vec![
        Box::new(StartScreen),
        Box::new(Support { codes: Vec::new() }),
        Box::new(TemplateName { name: None }),
        Box::new(MeshDetailWindow),
        Box::new(CrashNotice),
    ]
}

/// The width of the window that says the last run ended in an error, points.
const CRASH_WIDTH: f32 = 460.0;

/// THE LAST RUN ENDED IN AN ERROR: the reports the start found, by their files with the home folder masked, a button
/// that copies the path and Close. Close and the cross of the title both mark every report seen, so the window is said
/// once whichever way it is closed, and again at the next start when the run ended before it was closed.
struct CrashNotice;

impl Dialog<Ask> for CrashNotice {
    fn id(&self) -> DialogId {
        DialogId::new(CRASH)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        Program::of(view)
            .map(|program| {
                let look = qymcad_ui::look_of(qymcad_phrase::Tone::Warning, &program.world.looks.palette);
                format!("{} {}", look.icon.unwrap_or_default(), program.world.words.say_key(key!("crash-title")))
            })
            .unwrap_or_default()
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(CRASH_WIDTH, 160.0)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let words = &program.world.words;
        if program.hand.crashes.is_empty() {
            return DialogOutcome::Closed(Vec::new());
        }
        ui.add_space(4.0);
        ui.label(words.say_key(key!("crash-what")));
        ui.add_space(8.0);
        let mask = qymcad_diag::HomeMask::of_this_user();
        for report in &program.hand.crashes {
            ui.label(egui::RichText::new(mask.mask(&report.file.to_string_lossy())).monospace().small());
        }
        ui.add_space(10.0);
        let mut close = false;
        let _buttons = ui.horizontal(|ui| {
            if ui.button(glyph_words(ph::COPY, &words.say_key(key!("crash-copy-path")))).clicked()
                && let Some(first) = program.hand.crashes.first()
            {
                ui.ctx().copy_text(first.file.to_string_lossy().into_owned());
            }
            close = ui.button(words.say_key(key!("close"))).clicked();
        });
        if close { DialogOutcome::Closed(vec![Ask::CrashesSeen]) } else { DialogOutcome::Open(Vec::new()) }
    }

    fn crossed(&mut self, _view: &dyn PanelView) -> Vec<Ask> {
        vec![Ask::CrashesSeen]
    }
}

/// THE START SCREEN.
struct StartScreen;

/// A button of where to begin: its icon, its words, what it asks.
struct Begin {
    icon: &'static str,
    caption: Key,
    ask: Ask,
}

impl Dialog<Ask> for StartScreen {
    fn id(&self) -> DialogId {
        DialogId::new(START)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::HOUSE, key!("start-title"))
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(RECENT_WIDTH + BEGIN_WIDTH + 40.0, 320.0)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let shown = match program.hand.start {
            StartScreenState::Asked => true,
            StartScreenState::ByItself => world.session.read().slate() == Slate::Blank,
            StartScreenState::Closed => false,
        };
        if !shown {
            return DialogOutcome::Closed(vec![Ask::CloseStart]);
        }
        let words = &world.words;
        let mut asks = Vec::new();
        let _columns = ui.horizontal_top(|ui| {
            // The line between the columns takes the height it is given: given the window's, the screen grew to the
            // height of the program's window and its foot stood past it.
            ui.set_max_height(COLUMNS_HEIGHT);
            let _recent = ui.vertical(|ui| {
                ui.set_width(RECENT_WIDTH);
                ui.strong(words.say_key(key!("start-recent")));
                ui.separator();
                let recent = world.store.machine().recent.files();
                if recent.is_empty() {
                    ui.weak(words.say_key(key!("start-recent-empty")));
                }
                for path in recent {
                    let name = path
                        .file_name()
                        .map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
                    let short: String = if name.chars().count() > NAME_CHARS {
                        format!("{}\u{2026}", name.chars().take(NAME_CHARS - 1).collect::<String>())
                    } else {
                        name
                    };
                    if ui.button(format!("{} {short}", ph::FILE)).on_hover_text(path.display().to_string()).clicked() {
                        asks.push(Ask::OpenRecent(path.clone()));
                    }
                }
            });
            ui.separator();
            let _begin = ui.vertical(|ui| {
                ui.set_width(BEGIN_WIDTH);
                ui.strong(words.say_key(key!("start-begin")));
                ui.separator();
                let new = |kind| Ask::File(FileAsk::Request(FileRequest::New(kind)));
                let buttons = [
                    Begin { icon: ph::CUBE, caption: key!("start-new-part"), ask: new(NewKind::Part) },
                    Begin { icon: ph::PACKAGE, caption: key!("start-new-assembly"), ask: new(NewKind::Assembly) },
                    Begin {
                        icon: ph::FOLDER_OPEN,
                        caption: key!("start-open"),
                        ask: Ask::File(FileAsk::Choose(ChooseFor::Open)),
                    },
                    Begin { icon: ph::CUBE, caption: key!("start-library"), ask: Ask::Open(Opening::Library) },
                ];
                for begin in buttons {
                    if ui.button(format!("{} {}", begin.icon, words.say_key(begin.caption))).clicked() {
                        asks.push(begin.ask);
                    }
                }
                ui.separator();
                let lesson = ui
                    .button(glyph_words(ph::GRADUATION_CAP, &words.say_key(key!("start-first-lesson"))))
                    .on_hover_text(words.say_key(key!("start-first-lesson-hint")));
                if lesson.clicked()
                    && let Some(article) = ArticleId::new(FIRST_LESSON)
                {
                    asks.push(Ask::Open(Opening::Article(article)));
                }
                if ui.button(glyph_words(ph::BOOK_OPEN, &words.say_key(key!("start-help")))).clicked() {
                    asks.push(Ask::Open(Opening::Help));
                }
                if ui.button(glyph_words(ph::KEYBOARD, &words.say_key(key!("start-hotkeys")))).clicked() {
                    asks.push(Ask::Open(Opening::Hotkeys));
                }
                if ui.link(glyph_words(ph::BOOK_OPEN, &words.say_key(key!("start-help-site")))).clicked()
                    && let Some(index) = ArticleId::new(HELP_INDEX)
                {
                    let language = super::dialogs::help_language(program);
                    let url = world.help.site_url(&language, &index).as_str().to_owned();
                    asks.push(Ask::Open(Opening::Page(url)));
                }
            });
        });
        ui.separator();
        let mut close = false;
        let _foot = ui.horizontal(|ui| {
            close = ui.button(words.say_key(key!("start-close"))).clicked();
            ui.weak(words.say_key(key!("start-hint")));
        });
        // What a button of the screen begins takes the person away from it: the screen goes with the click.
        if close || !asks.is_empty() || ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            asks.push(Ask::CloseStart);
            return DialogOutcome::Closed(asks);
        }
        DialogOutcome::Open(asks)
    }
}

/// THE WAYS TO SUPPORT THE AUTHOR: a word of thanks, then each way of the resource in a column of its own - its QR
/// code over its link. The code keeps its white ground in every scheme: a phone reads dark modules on light.
struct Support {
    /// The pictures of the codes, made once.
    codes: Vec<Option<egui::TextureHandle>>,
}

impl Dialog<Ask> for Support {
    fn id(&self) -> DialogId {
        DialogId::new(SUPPORT)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::HEART, key!("win-support"))
    }

    fn size(&self) -> egui::Vec2 {
        let ways = support_ways().iter().map(|_| CODE_SIDE + 24.0).sum();
        egui::vec2(ways, CODE_SIDE + 160.0)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let words = &program.world.words;
        let ways = support_ways();
        if self.codes.len() != ways.len() {
            self.codes = ways.iter().map(|way| code_texture(ui.ctx(), way)).collect();
        }
        ui.label(words.say_key(key!("support-intro")));
        ui.weak(words.say_key(key!("support-scan")));
        ui.add_space(8.0);
        let mut asks = Vec::new();
        let _ways = ui.horizontal_top(|ui| {
            for (way, code) in ways.iter().zip(&self.codes) {
                let layout = egui::Layout::top_down(egui::Align::Center);
                let _column =
                    ui.allocate_ui_with_layout(egui::vec2(CODE_SIDE + 16.0, CODE_SIDE + 40.0), layout, |ui| {
                        if let Some(texture) = code {
                            let _picture = ui.add(egui::Image::new((texture.id(), egui::vec2(CODE_SIDE, CODE_SIDE))));
                        }
                        if ui.link(&way.label).on_hover_text(&way.url).clicked() {
                            asks.push(Ask::Open(Opening::Page(way.url.clone())));
                        }
                    });
            }
        });
        ui.add_space(8.0);
        let closed = ui.vertical_centered(|ui| ui.button(words.say_key(key!("close"))).clicked()).inner;
        if closed { DialogOutcome::Closed(asks) } else { DialogOutcome::Open(asks) }
    }
}

/// The picture of a way's QR code as a texture of the toolkit, its pixels kept sharp; none when it does not read.
fn code_texture(ctx: &egui::Context, way: &SupportWay) -> Option<egui::TextureHandle> {
    super::picture::png_texture(ctx, &format!("support-{}", way.qr), way.picture()?, egui::TextureOptions::NEAREST)
}

/// THE NAME A TEMPLATE IS SAVED UNDER: the document's title offered, the file written into the folder of templates.
struct TemplateName {
    /// What is typed; `None` until the window first opens and offers the document's name.
    name: Option<String>,
}

impl Dialog<Ask> for TemplateName {
    fn id(&self) -> DialogId {
        DialogId::new(TEMPLATE)
    }

    fn modality(&self) -> Modality {
        Modality::Modal
    }

    fn title(&self, view: &dyn PanelView) -> String {
        Program::of(view).map(|program| program.world.words.say_key(key!("file-save-as-template"))).unwrap_or_default()
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let words = &world.words;
        let read = world.session.read();
        // the document's title offered, as the released window offered `meta.title`
        let first = self.name.is_none();
        let name = self.name.get_or_insert_with(|| read.doc().meta().title.clone());
        ui.label(words.say_key(key!("tpl-name")));
        let field = ui.text_edit_singleline(name);
        if first {
            field.request_focus();
        }
        ui.weak(words.say_key(key!("tpl-hint")));
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let mut saved = false;
        let mut cancelled = ui.input(|input| input.key_pressed(egui::Key::Escape));
        let stem = safe_file_stem(name.trim());
        // Yes stands greyed while no name is typed, as released: a template with no name has no file to go to
        let named = !stem.as_str().is_empty();
        let _row = ui.horizontal(|ui| {
            saved = ui.add_enabled(named, egui::Button::new(words.say_key(key!("confirm-yes")))).clicked();
            cancelled |= ui.button(words.say_key(key!("confirm-no"))).clicked();
        });
        if (saved || entered) && named {
            let folder = read.home().folder(Folder::Resource(ResourceKind::Template));
            let path = qymcad_io::named_for(&folder.join(stem.as_str()), qymcad_io::FormatId::Qcad);
            self.name = None;
            return DialogOutcome::Closed(vec![Ask::File(FileAsk::Request(FileRequest::SaveTemplate(path)))]);
        }
        if cancelled {
            self.name = None;
            return DialogOutcome::Closed(Vec::new());
        }
        DialogOutcome::Open(Vec::new())
    }
}

/// The width of a button of a detail of a mesh file, points: the released window's.
const DETAIL_WIDTH: f32 = 260.0;
/// The height of a button of a detail of a mesh file, points.
const DETAIL_HEIGHT: f32 = 24.0;

/// THE DETAIL A MESH FILE IS WRITTEN AT, asked before its file as the released export asked it: a button for each
/// detail ([`qymcad_session::MESH_PRESETS`]), the file chooser opened at the one pressed; Cancel or Esc writes nothing.
struct MeshDetailWindow;

impl Dialog<Ask> for MeshDetailWindow {
    fn id(&self) -> DialogId {
        DialogId::new(MESH_DETAIL)
    }

    fn modality(&self) -> Modality {
        Modality::Modal
    }

    fn title(&self, view: &dyn PanelView) -> String {
        let Some(program) = Program::of(view) else { return String::new() };
        let name = program.hand.mesh_export.map_or("", |choice| choice.format.format().name);
        let title =
            qymcad_phrase::Phrase::new(key!("mesh-title")).with("format", qymcad_phrase::Arg::Text(name.to_owned()));
        program.world.words.say(&title)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let Some(choice) = program.hand.mesh_export else { return DialogOutcome::Closed(Vec::new()) };
        let words = &program.world.words;
        ui.label(words.say_key(key!("stl-detail")));
        ui.add_space(4.0);
        for preset in qymcad_session::MESH_PRESETS {
            let button = egui::Button::new(words.say_key(preset.words));
            if ui.add_sized([DETAIL_WIDTH, DETAIL_HEIGHT], button).clicked() {
                let chosen =
                    ExportChoice { detail: qymcad_session::MeshDetail::Deflection(preset.deflection), ..choice };
                return DialogOutcome::Closed(vec![Ask::File(FileAsk::Choose(ChooseFor::Export(chosen)))]);
            }
        }
        ui.add_space(6.0);
        let escaped = ui.input(|input| input.key_pressed(egui::Key::Escape));
        if ui.button(words.say_key(key!("nav-cancel"))).clicked() || escaped {
            return DialogOutcome::Closed(Vec::new());
        }
        DialogOutcome::Open(Vec::new())
    }
}
