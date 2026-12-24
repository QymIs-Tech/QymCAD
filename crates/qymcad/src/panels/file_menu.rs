//! THE MENUS OF FILES AND WINDOWS: the File menu (new, from a template, open, the recent files, save, import, the
//! export of the whole document in each format the program writes, the template saved, quit), the panels the person may
//! hide with a tick for each and lay over the view with the mark of layers, and the Windows menu.
//!
//! The recent files are a submenu that always opens: empty, it says so in words and its "clear" stands disabled - a
//! disabled item that says nothing reads as a broken menu. A row shows the file's name, its whole path in the hint:
//! a path is longer than a menu. The export is one item with the formats inside it, the exact ones first and the
//! meshes under a line: one line per format made the File menu a list of exports.

use egui_phosphor::regular as ph;
use qymcad_io::{FORMATS, Writes};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_rebuild::ExportTarget;
use qymcad_session::{ExportAsk, FileRequest, MeshDetail, NewKind, ShownNames, SketchExportAsk};
use qymcad_settings::PanelKey;
use qymcad_shell::{Hiding, LayoutMode, Over, Seen, ShellChange, ShellRequest};
use qymcad_ui::glyph_words;

use super::keys;
use super::menu::{KeyedItem, item, keyed_item};
use crate::ask::{Ask, ChooseFor, ExportChoice, ExportOf, FileAsk, Opening};
use crate::program::keys::{GeneralAction, general_key};
use crate::program::{Program, World};

/// The menu of the document's files, in the order of the released program: the new documents and the templates, the
/// files of the document with the keys of saving beside them, the import with the formats it reads in its hint, the
/// export, the end.
pub(crate) fn file_menu(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let words = &program.world.words;
    qymcad_ui::menu_rows(ui);
    let new = |kind: NewKind| Ask::File(FileAsk::Request(FileRequest::New(kind)));
    item(ui, glyph_words(ph::FILE, &words.say_key(key!("start-new-part"))), new(NewKind::Part), asks);
    item(ui, glyph_words(ph::FILES, &words.say_key(key!("start-new-assembly"))), new(NewKind::Assembly), asks);
    item(
        ui,
        glyph_words(ph::FILE_TEXT, &words.say_key(key!("file-new-from-template"))),
        Ask::File(FileAsk::Choose(ChooseFor::Template)),
        asks,
    );
    let template = ui
        .button(glyph_words(ph::PACKAGE, &words.say_key(key!("file-save-as-template"))))
        .on_hover_text(words.say_key(key!("file-save-as-template-hint")));
    if template.clicked() {
        asks.push(Ask::Open(Opening::SaveTemplate));
        ui.close();
    }
    ui.separator();
    item(
        ui,
        glyph_words(ph::FOLDER_OPEN, &words.say_key(key!("file-open"))),
        Ask::File(FileAsk::Choose(ChooseFor::Open)),
        asks,
    );
    recent_menu(ui, program, asks);
    keyed_item(
        ui,
        KeyedItem {
            label: glyph_words(ph::FLOPPY_DISK, &words.say_key(key!("file-save"))),
            key: general_key(program, GeneralAction::Save),
        },
        Ask::File(FileAsk::Request(FileRequest::Save)),
        asks,
    );
    item(ui, glyph_words(ph::FILE_TEXT, &words.say_key(key!("file-doc-props"))), Ask::Open(Opening::DocProps), asks);
    keyed_item(
        ui,
        KeyedItem {
            label: glyph_words(ph::FLOPPY_DISK, &words.say_key(key!("file-save-as"))),
            key: general_key(program, GeneralAction::SaveAs),
        },
        Ask::File(FileAsk::Choose(ChooseFor::SaveAs)),
        asks,
    );
    ui.separator();
    let read: Vec<&str> = FORMATS.iter().filter(|format| format.reads.is_some()).map(|format| format.name).collect();
    let hint = Phrase::new(key!("file-import-hint")).with("formats", Arg::Text(read.join(", ")));
    let import = ui
        .button(glyph_words(ph::FILE_ARROW_DOWN, &words.say_key(key!("file-import"))))
        .on_hover_text(words.say(&hint));
    if import.clicked() {
        asks.push(Ask::File(FileAsk::Choose(ChooseFor::Import)));
        ui.close();
    }
    ui.separator();
    export_menu(ui, program, ExportOf::Everything, asks);
    ui.separator();
    item(ui, glyph_words(ph::SIGN_OUT, &words.say_key(key!("file-quit"))), Ask::Quit, asks);
}

/// The recent files, the freshest first.
fn recent_menu(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let words = &program.world.words;
    let recent = program.world.store.machine().recent.files();
    let _recent = ui.menu_button(glyph_words(ph::CLOCK_COUNTER_CLOCKWISE, &words.say_key(key!("file-recent"))), |ui| {
        qymcad_ui::menu_rows(ui);
        if recent.is_empty() {
            ui.weak(words.say_key(key!("file-recent-empty")));
        }
        for path in recent {
            let name =
                path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
            if ui.button(name).on_hover_text(path.display().to_string()).clicked() {
                asks.push(Ask::OpenRecent(path.clone()));
                ui.close();
            }
        }
        ui.separator();
        let clear = egui::Button::new(glyph_words(ph::TRASH, &words.say_key(key!("file-recent-clear"))));
        if ui.add_enabled(!recent.is_empty(), clear).clicked() {
            asks.push(Ask::ClearRecent);
            ui.close();
        }
    });
}

/// The export of the whole document, or of one component from the menu of its row: every format the program writes
/// bodies in, the exact ones first.
pub(crate) fn export_menu(ui: &mut egui::Ui, program: &Program, of: ExportOf, asks: &mut Vec<Ask>) {
    let words = &program.world.words;
    // the File menu speaks of the whole document, the menu of a row of that component, as the released menus did
    let whole = match of {
        ExportOf::Component(_) => Whole::Component,
        ExportOf::Everything | ExportOf::Sketch(_) => Whole::Document,
    };
    let title = match whole {
        Whole::Component => key!("act-export"),
        Whole::Document => key!("file-export"),
    };
    let _export = ui.menu_button(glyph_words(ph::EXPORT, &words.say_key(title)), |ui| {
        qymcad_ui::menu_rows(ui);
        for writes in [Writes::Exact, Writes::Mesh] {
            if writes == Writes::Mesh {
                ui.separator();
            }
            for format in FORMATS.iter().filter(|format| format.writes == Some(writes)) {
                let caption = Phrase::new(key!("file-export-as")).with("format", Arg::Text(format.name.to_owned()));
                let mut button = ui.button(words.say(&caption));
                if let Some(hint) = export_hint(format.extensions.first().copied().unwrap_or_default(), whole) {
                    button = button.on_hover_text(words.say_key(hint));
                }
                if button.clicked() {
                    let choice = ExportChoice { of, format: format.id, detail: MeshDetail::AsShown };
                    // a mesh file asks its detail first, as the released export asked it before the file
                    let asked = if writes == Writes::Mesh {
                        Ask::MeshDetail(choice)
                    } else {
                        Ask::File(FileAsk::Choose(ChooseFor::Export(choice)))
                    };
                    asks.push(asked);
                    ui.close();
                }
            }
        }
    });
}

/// THE REQUEST OF AN EXPORT CHOSEN, its file answered: a sketch's drawing, or the bodies of a component or of the
/// whole document with the components named as the tree shows them.
pub(crate) fn export_request(world: &World, choice: ExportChoice, to: std::path::PathBuf) -> FileRequest {
    let ExportChoice { of, format, detail } = choice;
    let target = match of {
        ExportOf::Sketch(sketch) => {
            return FileRequest::ExportSketch(SketchExportAsk { sketch, format, to });
        }
        ExportOf::Component(component) => ExportTarget::Component(component),
        ExportOf::Everything => ExportTarget::Everything,
    };
    let words = &world.words;
    let names = ShownNames::of(&world.session.read().doc(), &|name| words.name(name));
    FileRequest::Export(ExportAsk { target, format, to, names, detail })
}

/// The hint of an export by the extension its format writes first; none for a format with no hint of its own.
fn export_hint(extension: &str, whole: Whole) -> Option<Key> {
    let hints = EXPORT_HINTS.iter().find(|hints| hints.extensions.contains(&extension))?;
    Some(match whole {
        Whole::Document => hints.document,
        Whole::Component => hints.component,
    })
}

/// What an export writes: the whole document, or one component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Whole {
    /// The whole document, from the File menu.
    Document,
    /// The component of the row.
    Component,
}

/// The hints of a format exported: of the File menu, and of the menu of a component's row.
struct ExportHints {
    /// The extensions of the format.
    extensions: &'static [&'static str],
    /// Its hint in the File menu.
    document: Key,
    /// Its hint on a component.
    component: Key,
}

/// The hints of every format written, as the released export menus said them.
const EXPORT_HINTS: [ExportHints; 8] = [
    ExportHints {
        extensions: &["step"],
        document: key!("menu-export-step-hint"),
        component: key!("tree-export-step-hint"),
    },
    ExportHints {
        extensions: &["iges", "igs"],
        document: key!("menu-export-iges-hint"),
        component: key!("tree-export-iges-hint"),
    },
    ExportHints {
        extensions: &["stl"],
        document: key!("menu-export-stl-hint"),
        component: key!("tree-export-stl-hint"),
    },
    ExportHints {
        extensions: &["obj"],
        document: key!("menu-export-obj-hint"),
        component: key!("tree-export-obj-hint"),
    },
    ExportHints {
        extensions: &["ply"],
        document: key!("menu-export-ply-hint"),
        component: key!("tree-export-ply-hint"),
    },
    ExportHints {
        extensions: &["glb"],
        document: key!("menu-export-glb-hint"),
        component: key!("tree-export-glb-hint"),
    },
    ExportHints {
        extensions: &["3mf"],
        document: key!("menu-export-3mf-hint"),
        component: key!("tree-export-3mf-hint"),
    },
    ExportHints {
        extensions: &["amf"],
        document: key!("menu-export-amf-hint"),
        component: key!("tree-export-amf-hint"),
    },
];

/// THE PANELS OF THE WINDOW in the menu: the program's, the CAD workbenches' and the plugins', each with its tick and,
/// at the top or the bottom, its mark of layers ([`panel_ticks`]); the panels of an add-on of the program are ticked on
/// its own page of the settings.
pub(crate) fn panels_menu(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let words = &program.world.words;
    let _panels = ui.menu_button(glyph_words(ph::SIDEBAR, &words.say_key(key!("menu-panels"))), |ui| {
        qymcad_ui::menu_rows(ui);
        panel_ticks(ui, program, &Ticked::Program, asks);
        ui.separator();
        asks.extend(layout_editing(ui, program));
    });
}

/// Whose panels a list of ticks holds.
pub(crate) enum Ticked {
    /// The program's, the CAD workbenches' and the plugins'.
    Program,
    /// One add-on's.
    AddOn(qymcad_tool::WorkbenchId),
}

/// THE TICKS OF THE PANELS of `whose`: every movable place of the layout whose hiding is allowed, shown or hidden in
/// the window by its tick, and beside a panel at the top or the bottom that stands in no window of its own the mark of
/// layers that lays it over the view; a panel that may not hide is named without a tick for its mark alone. The one
/// list of the menu of the panels, of the page of the panels and of the page of an add-on.
pub(crate) fn panel_ticks(ui: &mut egui::Ui, program: &Program, whose: &Ticked, asks: &mut Vec<Ask>) {
    let add_ons = crate::registry::with_own_places(&program.world.registry);
    for key in program.hand.layout.movable() {
        let listed = match whose {
            Ticked::Program => !add_ons.iter().any(|add_on| super::bench::declared_by(key, add_on)),
            Ticked::AddOn(add_on) => super::bench::declared_by(key, add_on),
        };
        if listed {
            asks.extend(panel_row(ui, program, key));
        }
    }
}

/// THE ROW OF THE PANEL `key` in [`panel_ticks`]: its tick when it may hide, else its name, and its mark of layers
/// when it [`may_lie_over`] the view; no row for a panel that has neither.
fn panel_row(ui: &mut egui::Ui, program: &Program, key: &PanelKey) -> Vec<Ask> {
    let layout = &program.hand.layout;
    let hides = layout.registered(key).is_some_and(|place| place.hiding() != Hiding::Refused);
    let over = may_lie_over(program, key);
    let mut asks = Vec::new();
    if !(hides || over) {
        return asks;
    }
    let name = panel_name(program, key);
    let _row = ui.horizontal(|ui| {
        if hides {
            // a panel folded into its button is shown, folded
            let mut ticked = layout.place_of(key).is_some_and(|place| place.seen != Seen::Hidden);
            if ui.checkbox(&mut ticked, &name).changed() {
                let seen = if ticked { Seen::Shown } else { Seen::Hidden };
                asks.push(Ask::Shell(ShellRequest::Layout(ShellChange::Seen { key: key.clone(), seen })));
            }
        } else {
            let _name = ui.label(&name);
        }
        if over {
            asks.extend(over_switch(ui, program, key, &name));
        }
    });
    asks
}

/// Whether the panel `key` may lie over the view: it stands at the top or the bottom, in no window of its own.
fn may_lie_over(program: &Program, key: &PanelKey) -> bool {
    program.hand.layout.place_of(key).is_some_and(|place| !place.edge.upright() && place.float.is_none())
}

/// THE MARK OF LAYERS of the panel `key` named `name`, which [`may_lie_over`] the view: pressed, the panel lies over
/// the view, or beside it again.
fn over_switch(ui: &mut egui::Ui, program: &Program, key: &PanelKey, name: &str) -> Option<Ask> {
    let on = program.hand.layout.place_of(key)?.over == Over::Over;
    let hint = if on { key!("settings-layout-beside") } else { key!("settings-layout-over") };
    let said = program.world.words.say(&Phrase::new(hint).with("name", Arg::Text(name.to_owned())));
    let mark = ui.add(egui::Button::new(ph::STACK_SIMPLE).small().frame(false).selected(on)).on_hover_text(said);
    if !mark.clicked() {
        return None;
    }
    let over = if on { Over::Beside } else { Over::Over };
    Some(Ask::Shell(ShellRequest::Layout(ShellChange::Over { key: key.clone(), over })))
}

/// "EDIT THE LAYOUT" AND "RESTORE THE DEFAULT LAYOUT", in the menu of the panels and on the page of the panels alike:
/// the tick opens the layout to be changed by hand in the window and fixes it again; the button puts back the places
/// and the look of the bars.
pub(crate) fn layout_editing(ui: &mut egui::Ui, program: &Program) -> Vec<Ask> {
    let words = &program.world.words;
    let mut asks = Vec::new();
    let editing = program.hand.layout.mode() == LayoutMode::Editing;
    let mut ticked = editing;
    let edit = ui
        .checkbox(&mut ticked, words.say_key(key!("layout-edit")))
        .on_hover_text(words.say_key(key!("layout-edit-hint")));
    if edit.changed() {
        let mode = if ticked { LayoutMode::Editing } else { LayoutMode::Fixed };
        asks.push(Ask::Shell(ShellRequest::LayoutMode(mode)));
    }
    if ui.button(words.say_key(key!("settings-layout-reset"))).clicked() {
        asks.push(Ask::Settings(qymcad_ui::SettingsAsk::Reset(qymcad_settings::PageId::Panels)));
    }
    asks
}

/// The words of a panel: the program's own by its key, a workbench's by the title it declared.
pub(crate) fn panel_name(program: &Program, key: &PanelKey) -> String {
    let words = &program.world.words;
    let own = match key.0.as_str() {
        keys::MENU => Some(key!("panel-menubar")),
        keys::PATH => Some(key!("panel-toolbar")),
        keys::COMMAND => Some(key!("panel-command-bar")),
        keys::STATUS => Some(key!("panel-status")),
        keys::TOOLS => Some(key!("panel-wbtools")),
        keys::TREE => Some(key!("panel-tree")),
        keys::PROPS => Some(key!("panel-props")),
        keys::VIEW => Some(key!("panel-viewport")),
        _ => None,
    };
    if let Some(own) = own {
        return words.say_key(own);
    }
    program
        .world
        .registry
        .panels()
        .iter()
        .find(|owned| super::bench::panel_key(&owned.bench, &owned.item.key) == *key)
        .map_or_else(|| key.0.clone(), |owned| words.say(&Phrase::of_key(owned.item.title.clone())))
}

/// THE WINDOWS OF THE PROGRAM.
pub(crate) fn windows_menu(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let words = &program.world.words;
    qymcad_ui::menu_rows(ui);
    item(ui, glyph_words(ph::GEAR, &words.say_key(key!("win-settings"))), Ask::Toggle(Opening::Settings), asks);
    item(ui, glyph_words(ph::PACKAGE, &words.say_key(key!("win-parts-library"))), Ask::Toggle(Opening::Library), asks);
    item(ui, glyph_words(ph::HOUSE, &words.say_key(key!("win-start"))), Ask::Open(Opening::Start), asks);
}
