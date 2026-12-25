//! THE PROGRAM'S DIALOGS, hosted by the shell: the question about unsaved work and the offer of an autosave the
//! session raised (modal), the settings drawn from their rows by the interface crate, the help, and what the program
//! is. Each answers requests of the program's type; none changes anything itself.

use egui_phosphor::regular as ph;
use qymcad_diag::{BuildStamp, DiagnosticBlock, OsLine};
use qymcad_help::HelpLanguage;
use qymcad_home::ResourceKind;
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Key, Phrase, Tone, key};
use qymcad_session::{Dialog as SessionDialog, FileRequest, UnsavedAnswer};
use qymcad_settings::{AdapterChoice, FieldId, HelpLanguageChoice, SettingRow, SettingValue, WorkbenchCode};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};
use qymcad_ui::glyph_words;
use qymcad_ui::{NoticeSize, SettingsHost, SettingsView, SettingsWindowState, settings_window};
use qymcad_words::Words;

use crate::ask::{Ask, ChooseFor, FileAsk, LookAsk, Opening};
use crate::program::{BackToNormal, Program};

/// The question about unsaved work.
pub(crate) const UNSAVED: &str = "unsaved";
/// The offer of an autosave of a run that ended without closing.
pub(crate) const RECOVERY: &str = "recovery";
/// The settings.
pub(crate) const SETTINGS: &str = "settings";
/// The help.
pub(crate) const HELP: &str = "help";
/// What the program is.
pub(crate) const ABOUT: &str = "about";
/// The reference of the keys.
/// The start screen.
pub(crate) const START: &str = "start";
/// The ways to support the author.
pub(crate) const SUPPORT: &str = "support";
/// The question before a delete.
pub(crate) const DELETE: &str = "delete";
/// The name of a new template.
pub(crate) const TEMPLATE: &str = "template";
/// The detail a mesh file is written at.
pub(crate) const MESH_DETAIL: &str = "mesh-detail";
/// The properties of the document.
pub(crate) const DOC_PROPS: &str = "doc-props";
/// The parts library.
pub(crate) const LIBRARY: &str = "library";
/// A component saved as a part of the library.
pub(crate) const SAVE_PART: &str = "save-part";
/// The parameters of the document and its named values.
pub(crate) const PARAMS: &str = "params";
/// The window that says the last run ended in an error.
pub(crate) const CRASH: &str = "crash";
/// The errors and warnings of the document.
pub(crate) const FAULTS: &str = "faults";
/// The report of a problem.
pub(crate) const REPORT: &str = "report";
/// The check for a newer version.
pub(crate) const UPDATES: &str = "updates";
/// The question before a tied component is moved by hand.
pub(crate) const UNLINK: &str = "unlink";
/// The question before files of a folder are replaced, or a file of the person's own is deleted.
pub(crate) const HELD: &str = "held-for-a-yes";
/// The question when a step took away the support of a sketch.
pub(crate) const SEAT_LOST: &str = "seat-lost";

/// Every dialog of the program.
pub(crate) fn all() -> Vec<Box<dyn Dialog<Ask>>> {
    let mut all: Vec<Box<dyn Dialog<Ask>>> = vec![
        Box::new(Unsaved),
        Box::new(Recovery),
        Box::new(Settings {
            state: SettingsWindowState::new(egui::Id::new("settings-window")),
            keys: super::hotkeys::Hotkeys::default(),
            asked: 0,
            scheme: qymcad_ui::SchemePageState::default(),
            icons: qymcad_ui::IconPageState::default(),
        }),
        Box::new(super::help::Help::new()),
        Box::new(super::font_window::FontWindow::default()),
        Box::new(About),
        Box::new(super::delete::DeleteQuestion::default()),
        Box::new(super::unlink::UnlinkQuestion),
        Box::new(super::held::HeldQuestion),
        Box::new(super::seat_lost::SeatLostWindow),
        Box::new(super::landing::ImportScaleWindow::default()),
        Box::new(super::params::Parameters::default()),
        Box::new(super::faults::FaultsWindow),
        Box::new(super::report::ReportWindow::default()),
        Box::new(super::updates::UpdatesWindow),
    ];
    all.extend(super::windows::all());
    all.extend(super::doc_window::all());
    all.extend(super::library::all());
    all.extend(super::save_part::all());
    all.extend(super::rescale::all());
    all
}

/// THE QUESTION ABOUT UNSAVED WORK: save, leave it, or stay.
struct Unsaved;

impl Dialog<Ask> for Unsaved {
    fn id(&self) -> DialogId {
        DialogId::new(UNSAVED)
    }

    fn modality(&self) -> Modality {
        Modality::Modal
    }

    fn title(&self, view: &dyn PanelView) -> String {
        Program::of(view).map(|program| program.world.words.say_key(key!("nav-unsaved-title"))).unwrap_or_default()
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let words = &program.world.words;
        ui.label(words.say_key(key!("nav-unsaved-text")));
        let mut answer = None;
        let _row = ui.horizontal(|ui| {
            if ui.button(glyph_words(ph::FLOPPY_DISK, &words.say_key(key!("file-save")))).clicked() {
                answer = Some(UnsavedAnswer::Save);
            }
            if ui.button(words.say_key(key!("nav-dont-save"))).clicked() {
                answer = Some(UnsavedAnswer::Discard);
            }
            if ui.button(words.say_key(key!("nav-cancel"))).clicked() {
                answer = Some(UnsavedAnswer::Cancel);
            }
        });
        // Esc is Cancel, as the released question took it: the work stays open and unsaved
        if answer.is_none() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            answer = Some(UnsavedAnswer::Cancel);
        }
        match answer {
            Some(answer) => DialogOutcome::Closed(vec![Ask::Unsaved(answer)]),
            None => DialogOutcome::Open(Vec::new()),
        }
    }
}

/// THE OFFER OF AN AUTOSAVE: open it, or let it go.
struct Recovery;

impl Dialog<Ask> for Recovery {
    fn id(&self) -> DialogId {
        DialogId::new(RECOVERY)
    }

    fn modality(&self) -> Modality {
        Modality::Modal
    }

    fn title(&self, view: &dyn PanelView) -> String {
        Program::of(view).map(|program| program.world.words.say_key(key!("recovery-title"))).unwrap_or_default()
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let words = &program.world.words;
        let read = program.world.session.read();
        let offer = read.dialogs().iter().find_map(|dialog| match dialog {
            SessionDialog::Recovery(offer) => Some(offer.clone()),
            SessionDialog::Unsaved(_) | SessionDialog::SeatLost(_) => None,
        });
        let Some(offer) = offer else { return DialogOutcome::Closed(Vec::new()) };
        let path = offer.manifest.document.as_ref().map_or_else(|| offer.file(), Clone::clone);
        ui.label(words.say(&Phrase::new(key!("recovery-offer")).with("path", Arg::path(&path))));
        let mut asked = None;
        let _row = ui.horizontal(|ui| {
            if ui.button(words.say_key(key!("recovery-open"))).clicked() {
                asked = Some(FileRequest::Recover(offer.clone()));
            }
            if ui.button(words.say_key(key!("recovery-discard"))).clicked() {
                asked = Some(FileRequest::DiscardRecovery(offer.clone()));
            }
        });
        match asked {
            Some(request) => DialogOutcome::Closed(vec![Ask::File(FileAsk::Request(request))]),
            None => DialogOutcome::Open(Vec::new()),
        }
    }
}

/// THE SETTINGS, drawn from their rows.
struct Settings {
    state: SettingsWindowState,
    /// The page of the keys and what it waits for.
    keys: super::hotkeys::Hotkeys,
    /// The number of the last asking for a page ([`crate::program::SettingsAsked`]) the window followed; 0 before any,
    /// the first asking being 1.
    asked: u64,
    /// The page of the colour schemes: its editor open or not, the name being typed.
    scheme: qymcad_ui::SchemePageState,
    /// The page of the icon themes: the theme inspected, its tab, the search of its gallery.
    icons: qymcad_ui::IconPageState,
}

impl Dialog<Ask> for Settings {
    fn id(&self) -> DialogId {
        DialogId::new(SETTINGS)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::GEAR, key!("win-settings"))
    }

    /// Wide enough for the list of pages, the column of names and a control: 760 x 560.
    fn size(&self) -> egui::Vec2 {
        egui::vec2(760.0, 560.0)
    }

    // the rows lay themselves out by the width they are given: the window keeps its own
    fn width(&self) -> qymcad_shell::DialogWidth {
        qymcad_shell::DialogWidth::Kept
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let help_languages: Vec<qymcad_phrase::LanguageCode> =
            world.help.languages().iter().map(|language| language.code().clone()).collect();
        let rows = shown_rows(world);
        let shown = SettingsView {
            rows: &rows,
            store: &world.store,
            words: &world.words,
            palette: &world.looks.palette,
            help_languages: &help_languages,
            card: world.drawing.card(),
            samples: world.drawing.samples(),
        };
        if let Some(page) = &program.hand.settings_page
            && page.number != self.asked
        {
            self.asked = page.number;
            self.state.show_page(page.page.clone(), page.group);
        }
        let mut host = SectionNames {
            program,
            keys: &mut self.keys,
            scheme: &mut self.scheme,
            icons: &mut self.icons,
            asks: Vec::new(),
        };
        let asks = settings_window(ui, &shown, &mut self.state, &mut host);
        let mut all: Vec<Ask> = asks.into_iter().map(Ask::Settings).collect();
        all.extend(host.asks);
        DialogOutcome::Open(all)
    }
}

/// THE ROWS THE SETTINGS WINDOW SHOWS, in the order of the store: every row but the check of updates where this copy
/// cannot ask, as the menu item of the check stands only there (released).
pub(crate) fn shown_rows(world: &crate::program::World) -> Vec<SettingRow> {
    let rows = world.store.rows().iter();
    rows.filter(|row| row.field != FieldId::UpdateEvery || world.updates.offered()).cloned().collect()
}

/// What the settings window asks the program: the name of a workbench's section, the rows it draws by a panel of
/// their own, and the folder of the settings file shown.
struct SectionNames<'a> {
    program: &'a Program,
    /// The page of the keys.
    keys: &'a mut super::hotkeys::Hotkeys,
    /// The page of the colour schemes.
    scheme: &'a mut qymcad_ui::SchemePageState,
    /// The page of the icon themes.
    icons: &'a mut qymcad_ui::IconPageState,
    /// What the panels asked of the program beyond a changed value.
    asks: Vec<Ask>,
}

impl SettingsHost for SectionNames<'_> {
    fn caution(&self, bench: &WorkbenchCode) -> Option<Phrase> {
        let own = self.program.world.registry.add_ons().iter().find(|add_on| add_on.id.settings_code() == bench)?;
        own.caution.clone().map(Phrase::of_key)
    }

    fn section_name(&self, bench: &WorkbenchCode) -> Phrase {
        let registry = &self.program.world.registry;
        let titled = registry.settings().iter().find(|owned| owned.bench.settings_code() == bench);
        if let Some(owned) = titled {
            return Phrase::of_key(owned.item.title.clone());
        }
        // a workbench that declares no section of its own (an add-on whose page holds only the ticks of its panels)
        // is named by its head
        registry
            .benches()
            .find(|owned| owned.id().settings_code() == bench)
            .map_or_else(|| Phrase::new(key!("menu-settings")), |owned| Phrase::of_key(owned.head().name))
    }

    fn fill(&mut self, ui: &mut egui::Ui, row: &SettingRow, value: &SettingValue) -> Option<SettingValue> {
        let words = &self.program.world.words;
        match (&row.field, value) {
            (FieldId::Scheme, SettingValue::Resource(_)) => {
                let folder = ResourceFolder { kind: ResourceKind::Scheme, words: key!("settings-open-schemes") };
                self.asks.extend(folder_button(ui, &self.program.world.words, folder));
                let looks = &self.program.world.looks;
                let schemes = looks.schemes();
                let note = looks.scheme_note.as_ref();
                let view = qymcad_ui::SchemePageView { schemes: &schemes, shown: &looks.palette, words, note };
                let edits = qymcad_ui::scheme_page(ui, &view, self.scheme);
                self.asks.extend(edits.into_iter().map(|edit| Ask::Look(LookAsk::Scheme(edit))));
                None
            }
            (FieldId::Icons, SettingValue::Icons(choice)) => {
                let looks = &self.program.world.looks;
                let note = looks.icon_note.as_ref();
                let view =
                    qymcad_ui::IconPageView { themes: looks.themes(), choice, palette: &looks.palette, words, note };
                let asked = qymcad_ui::icon_page(ui, &view, self.icons);
                // under the page: over it the button moved the rows of the theme inspected
                let folder = ResourceFolder { kind: ResourceKind::IconTheme, words: key!("settings-open-icon-themes") };
                self.asks.extend(folder_button(ui, &self.program.world.words, folder));
                match asked? {
                    qymcad_ui::IconPageAsk::Choice(choice) => Some(SettingValue::Icons(choice)),
                    qymcad_ui::IconPageAsk::Reload => {
                        self.asks.push(Ask::Look(LookAsk::Icons(crate::ask::IconsAsk::Reload)));
                        None
                    }
                    qymcad_ui::IconPageAsk::Folder(asked) => {
                        self.asks.push(Ask::Look(LookAsk::Icons(crate::ask::IconsAsk::Folder(Box::new(asked)))));
                        None
                    }
                }
            }
            (FieldId::Places, _) => {
                // the panels of the window ticked, shown or hidden, a bar at the top or the bottom laid over the view;
                // "Edit the layout" moves them in the window itself, "Restore the default layout" puts back the places
                // and the look of the bars - every row of the page but the buttons of the bars, which have their own
                // button
                let program = self.program;
                super::file_menu::panel_ticks(ui, program, &super::file_menu::Ticked::Program, &mut self.asks);
                let editing = ui.horizontal(|ui| super::file_menu::layout_editing(ui, program)).inner;
                self.asks.extend(editing);
                None
            }
            (FieldId::BarSets, SettingValue::BarSets(sets)) => super::bar_buttons::bar_buttons(ui, self.program, sets),
            (FieldId::AddOns, SettingValue::AddOns(states)) => super::add_ons::switches(ui, self.program, states),
            (FieldId::AddOnPlaces(add_on), _) => {
                let program = self.program;
                if let Some(row) = program.world.registry.add_ons().iter().find(|row| row.id.settings_code() == add_on)
                {
                    let whose = super::file_menu::Ticked::AddOn(row.id.clone());
                    super::file_menu::panel_ticks(ui, program, &whose, &mut self.asks);
                }
                None
            }
            (FieldId::Adapter, SettingValue::Adapter(current)) => self.adapter(ui, current),
            (FieldId::Hotkeys, _) => {
                let asks = self.keys.page(ui, &self.program.world);
                self.asks.extend(asks);
                None
            }
            (FieldId::Profile, _) => {
                let _row = ui.horizontal(|ui| {
                    if ui.button(glyph_words(ph::EXPORT, &words.say_key(key!("settings-profile-export")))).clicked() {
                        self.asks.push(Ask::File(FileAsk::Choose(ChooseFor::ProfileExport)));
                    }
                    if ui
                        .button(glyph_words(ph::FOLDER_OPEN, &words.say_key(key!("settings-profile-import"))))
                        .clicked()
                    {
                        self.asks.push(Ask::File(FileAsk::Choose(ChooseFor::ProfileImport)));
                    }
                });
                None
            }
            _ => None,
        }
    }

    fn show_folder(&mut self) {
        let file = self.program.world.store.file();
        let folder = file.parent().map_or_else(|| file.clone(), std::path::Path::to_path_buf);
        self.asks.push(Ask::Open(Opening::Folder(folder)));
    }
}

/// A button that shows the person's folder of a kind of resource: the kind and the words of the button.
#[derive(Clone, Copy)]
pub(super) struct ResourceFolder {
    /// What is kept in it.
    pub(super) kind: ResourceKind,
    /// The words of the button.
    pub(super) words: Key,
}

/// The button that shows the person's `folder`, where a scheme, a theme or a part of their own is put: what it asks
/// when pressed - the folder is made where it is missing and the system shows it.
pub(super) fn folder_button(ui: &mut egui::Ui, words: &Words, folder: ResourceFolder) -> Option<Ask> {
    let pressed = ui.button(glyph_words(ph::FOLDER_OPEN, &words.say_key(folder.words))).clicked();
    pressed.then(|| Ask::Open(Opening::Resources(folder.kind)))
}

impl SectionNames<'_> {
    /// WHAT DRAWS AND WHAT TO DRAW WITH: who draws the 3D view this run; the adapter for the starts to come, chosen by
    /// the program or named among those the machine offered, with the word that it takes effect at the next start;
    /// after a start that died drawing, the step the program took down and the way back to drawing as usual.
    /// Reported behaviour: on some cards the bodies were not drawn, or the program died at the start, and which card
    /// drew was said nowhere but in a report.
    fn adapter(&mut self, ui: &mut egui::Ui, current: &AdapterChoice) -> Option<SettingValue> {
        let world = &self.program.world;
        let words = &world.words;
        ui.label(egui::RichText::new(words.say(&world.drawing.said())).small());
        let auto = words.say_key(key!("settings-graphics-adapter-auto"));
        let offers = world.lifecycle.block().offers;
        let line = |offer: &qymcad_diag::AdapterOffer| format!("{:?}/{:?} {}", offer.backend, offer.kind, offer.name);
        // The pick reads as its line of the list: the same words before and after the click.
        let shown = match current {
            AdapterChoice::Automatic => auto.clone(),
            AdapterChoice::Named(pick) => offers
                .iter()
                .find(|offer| offer.name == pick.name && offer.backend == pick.backend)
                .map_or_else(|| format!("{:?} {}", pick.backend, pick.name), line),
        };
        let mut picked = None;
        let _row = ui.horizontal(|ui| {
            ui.label(words.say_key(key!("settings-graphics-adapter")));
            let _list =
                egui::ComboBox::from_id_salt("settings-graphics-adapter").selected_text(shown).show_ui(ui, |ui| {
                    let automatic = *current == AdapterChoice::Automatic;
                    if ui.selectable_label(automatic, &auto).clicked() && !automatic {
                        picked = Some(SettingValue::Adapter(AdapterChoice::Automatic));
                    }
                    for offer in &offers {
                        let pick = offer.pick();
                        let lit = *current == AdapterChoice::Named(pick.clone());
                        if ui.selectable_label(lit, line(offer)).clicked() && !lit {
                            picked = Some(SettingValue::Adapter(AdapterChoice::Named(pick)));
                        }
                    }
                });
        });
        ui.label(egui::RichText::new(words.say_key(key!("settings-graphics-next-start"))).weak().small());
        let step = world.drawing.plan.as_ref().map(|plan| plan.step).and_then(qymcad_settings::GraphicsStep::key);
        if let Some(step) = step {
            ui.label(egui::RichText::new(words.say_key(step)).small());
            match self.program.hand.back_to_normal {
                BackToNormal::Asked => {
                    ui.label(
                        egui::RichText::new(words.say_key(key!("settings-graphics-normal-next-start"))).weak().small(),
                    );
                }
                BackToNormal::NotAsked => {
                    if ui.button(words.say_key(key!("settings-graphics-back-to-normal"))).clicked() {
                        self.asks.push(Ask::GraphicsBackToNormal);
                    }
                }
            }
        }
        picked
    }
}

/// The language the help is read in: the one the settings choose for it, else the interface's.
pub(crate) fn help_language(program: &Program) -> HelpLanguage {
    help_language_of(&program.world)
}

/// The language the help is read in, by the owners of the program alone.
pub(crate) fn help_language_of(world: &crate::program::World) -> HelpLanguage {
    let wish = match &world.store.settings().general.help_language {
        HelpLanguageChoice::AsInterface => world.words.language().clone(),
        HelpLanguageChoice::Chosen(code) => code.clone(),
    };
    world.help.language(&[wish])
}

/// WHAT THE PROGRAM IS, and which build runs.
struct About;

impl Dialog<Ask> for About {
    fn id(&self) -> DialogId {
        DialogId::new(ABOUT)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::INFO, key!("win-about"))
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(420.0, 440.0)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let words = &world.words;
        let mut asks = Vec::new();
        ui.add_space(4.0);
        ui.label(egui::RichText::new(words.say_key(key!("app-name"))).size(22.0).strong());
        ui.label(egui::RichText::new(words.say_key(key!("about-tagline"))).italics());
        ui.add_space(6.0);
        // Which build runs is the first question of any report: the button hands the whole block over, ready to paste.
        let _build = ui.horizontal(|ui| {
            ui.label(words.say_key(key!("about-build")));
            let stamp = BuildStamp::of_this_build();
            ui.label(egui::RichText::new(stamp.line()).monospace());
            if ui.small_button(ph::COPY).on_hover_text(words.say_key(key!("about-copy-hint"))).clicked() {
                let block = DiagnosticBlock::new(stamp, OsLine::of_this_machine());
                ui.ctx().copy_text(block.text());
            }
        });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
        ui.label(words.say_key(key!("about-what")));
        ui.add_space(10.0);
        let warning = Notice { tone: Tone::Warning, phrase: Phrase::new(key!("about-develop-warning")) };
        let _warned = qymcad_ui::say(ui, &warning, NoticeSize::Line, &world.looks.palette, words);
        for caution in world.registry.add_ons().iter().filter_map(|add_on| add_on.caution.clone()) {
            ui.add_space(6.0);
            let warning = Notice { tone: Tone::Warning, phrase: Phrase::of_key(caution) };
            let _warned = qymcad_ui::say(ui, &warning, NoticeSize::Line, &world.looks.palette, words);
        }
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(8.0);
        let _site = ui.horizontal(|ui| {
            ui.label(words.say_key(key!("about-site")));
            if ui.link(SITE_NAME).clicked() {
                asks.push(Ask::Open(Opening::Page(SITE_URL.to_owned())));
            }
        });
        let _author = ui.horizontal(|ui| {
            ui.label(words.say_key(key!("about-author")));
            ui.strong(words.say_key(key!("about-author-name")));
            if ui.button(glyph_words(ph::HEART, &words.say_key(key!("about-support")))).clicked() {
                asks.push(Ask::Open(Opening::Support));
            }
        });
        let _licence = ui.horizontal(|ui| {
            ui.label(words.say_key(key!("about-license")));
            if ui.link(LICENCE_NAME).clicked() {
                asks.push(Ask::Open(Opening::Page(LICENCE_URL.to_owned())));
            }
        });
        ui.label(egui::RichText::new(words.say_key(key!("about-no-warranty"))).weak().small());
        ui.add_space(8.0);
        let closed = ui.vertical_centered(|ui| ui.button(words.say_key(key!("close"))).clicked()).inner;
        if closed { DialogOutcome::Closed(asks) } else { DialogOutcome::Open(asks) }
    }
}

/// The site of the program, as shown and as followed.
const SITE_NAME: &str = "cad.qymis.tech";
/// The address of the site.
const SITE_URL: &str = "https://cad.qymis.tech";
/// The licence the program comes under, as shown.
const LICENCE_NAME: &str = "AGPL-3.0-or-later";
/// The text of the licence.
const LICENCE_URL: &str = "https://www.gnu.org/licenses/agpl-3.0.html";
