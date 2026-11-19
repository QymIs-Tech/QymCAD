//! THE TOOLS OF AN ICON THEME'S AUTHOR on the page of the icon themes, for a theme read from a folder: its SVG files
//! cleaned in place, and the folder packed into a `.qicons` package under a manifest the author fills in, as the
//! released manager and packager did. The page only asks; the program does the work on the disk
//! ([`qymcad_icons::clean_folder`], [`qymcad_icons::package`]); what came of it is said where the released manager said
//! it ([`FolderNote`]).

use crate::glyph_words;
use std::path::{Path, PathBuf};

use egui::{RichText, Ui};
use egui_phosphor::regular as ph;
use qymcad_icons::{CleanFailure, IconTheme, ManifestFields};
use qymcad_notice::Notice;
use qymcad_phrase::{Key, key};
use qymcad_scheme::Palette;
use qymcad_words::Words;

use crate::voice::{NoticeSize, say as voice};

/// The extension of a package of an icon theme.
const PACKAGE_EXTENSION: &str = "qicons";

/// A folder packed into a package.
#[derive(Clone, Debug, PartialEq)]
pub struct PackageAsk {
    /// The folder of the theme.
    pub folder: PathBuf,
    /// The manifest the author filled in.
    pub fields: ManifestFields,
    /// The package written.
    pub output: PathBuf,
}

/// What the author asked of a folder theme.
#[derive(Clone, Debug, PartialEq)]
pub enum FolderAsk {
    /// Every SVG of the folder cleaned in place.
    Clean(PathBuf),
    /// The folder packed.
    Package(PackageAsk),
}

/// Which tool of a folder theme a note is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderTool {
    /// "Clean all icon SVGs".
    Clean,
    /// "Build" in the form of the packager.
    Package,
}

/// WHAT A TOOL OF A FOLDER THEME CAME TO, said where the released manager said it: the cleaning under the tools of the
/// theme, the files that need repair by hand in a fold under it; the packing inside the form of the packager, above
/// its buttons. Not on the line of messages: the released window said neither there.
#[derive(Clone, Debug, PartialEq)]
pub struct FolderNote {
    /// The folder of the theme the tool worked on.
    pub folder: PathBuf,
    /// The tool.
    pub tool: FolderTool,
    /// What it came to.
    pub notice: Notice,
    /// The files the cleaning could not mend, each with what is still wrong.
    pub repair: Vec<CleanFailure>,
}

/// The form of the packager while it stands open: the manifest's fields as typed and the file of the package.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackagerForm {
    fields: ManifestFields,
    output: String,
}

/// A line of the form: its words and the text typed.
struct FormLine<'a> {
    label: Key,
    text: &'a mut String,
}

/// Whether a theme stands in the cascade of the themes turned on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InCascade {
    /// Turned on.
    On,
    /// Turned off.
    Off,
}

/// A folder theme as its tools see it.
pub(crate) struct FolderTheme<'a> {
    /// The words of the page.
    pub(crate) words: &'a Words,
    /// The theme.
    pub(crate) theme: &'a IconTheme,
    /// The folder it was read from.
    pub(crate) folder: &'a Path,
    /// Whether it is turned on.
    pub(crate) cascade: InCascade,
    /// What the last tool of a folder theme came to.
    pub(crate) note: Option<&'a FolderNote>,
    /// The colours the note is said in.
    pub(crate) palette: &'a Palette,
}

/// THE TOOLS OF A FOLDER THEME: "Clean all icon SVGs" while it holds a file that does not pass, "Package" while it is
/// turned on (as the released manager offered it), and the form of the packager.
pub(crate) fn folder_tools(ui: &mut Ui, view: &FolderTheme<'_>, form: &mut Option<PackagerForm>) -> Option<FolderAsk> {
    let FolderTheme { words, theme, folder, cascade, note, palette } = *view;
    let note_of = |tool| note.filter(|note| note.tool == tool && note.folder == folder);
    let say = |key| words.say_key(key);
    let mut asked = None;
    let _row = ui.horizontal(|ui| {
        let dirty = !theme.report().rejected.is_empty();
        if dirty && ui.button(glyph_words(ph::BROOM, &say(key!("icontheme-mgr-clean-all")))).clicked() {
            asked = Some(FolderAsk::Clean(folder.to_path_buf()));
        }
        if cascade == InCascade::On
            && form.is_none()
            && ui.button(glyph_words(ph::PACKAGE, &say(key!("settings-icon-package-btn")))).clicked()
        {
            let output = folder.with_extension(PACKAGE_EXTENSION).display().to_string();
            *form = Some(PackagerForm { fields: theme.manifest().fields().clone(), output });
        }
    });
    if let Some(note) = note_of(FolderTool::Clean) {
        let _said = voice(ui, &note.notice, NoticeSize::Small, palette, words);
        if !note.repair.is_empty() {
            let _fold = egui::CollapsingHeader::new(say(key!("icontheme-mgr-clean-details"))).show(ui, |ui| {
                for failure in &note.repair {
                    let line =
                        format!("{}: {}", failure.path, words.say(&qymcad_phrase::Said::phrase(&failure.problem)));
                    let _line = ui.add(egui::Label::new(RichText::new(line).small().monospace()).wrap());
                }
            });
        }
    }
    let Some(open) = form.as_mut() else { return asked };
    ui.separator();
    ui.label(RichText::new(say(key!("icontheme-packager-title"))).strong());
    ui.label(RichText::new(say(key!("icontheme-packager-desc"))).small().weak());
    let _grid = egui::Grid::new("icon theme packager").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        let fields = &mut open.fields;
        let lines = [
            FormLine { label: key!("icontheme-packager-field-id"), text: &mut fields.id },
            FormLine { label: key!("icontheme-packager-field-name"), text: &mut fields.name },
            FormLine { label: key!("icontheme-packager-field-version"), text: &mut fields.version },
            FormLine { label: key!("icontheme-packager-field-author"), text: &mut fields.author },
            FormLine { label: key!("icontheme-packager-field-license"), text: &mut fields.license },
            FormLine { label: key!("icontheme-packager-field-desc"), text: &mut fields.description },
            FormLine { label: key!("icontheme-packager-field-output"), text: &mut open.output },
        ];
        for line in lines {
            ui.label(say(line.label));
            let _field = ui.text_edit_singleline(line.text);
            ui.end_row();
        }
    });
    if let Some(note) = note_of(FolderTool::Package) {
        let _said = voice(ui, &note.notice, NoticeSize::Small, palette, words);
    }
    let mut close = false;
    let _buttons = ui.horizontal(|ui| {
        if ui.button(say(key!("icontheme-packager-build-btn"))).clicked() {
            asked = Some(FolderAsk::Package(PackageAsk {
                folder: folder.to_path_buf(),
                fields: trimmed(&open.fields),
                output: PathBuf::from(open.output.trim()),
            }));
        }
        close = ui.button(say(key!("nav-cancel"))).clicked();
    });
    if close {
        *form = None;
    }
    asked
}

/// The fields with the spaces at their ends taken off, as the released packager took them.
fn trimmed(fields: &ManifestFields) -> ManifestFields {
    ManifestFields {
        id: fields.id.trim().to_owned(),
        name: fields.name.trim().to_owned(),
        version: fields.version.trim().to_owned(),
        author: fields.author.trim().to_owned(),
        license: fields.license.trim().to_owned(),
        description: fields.description.trim().to_owned(),
        translations: fields.translations.clone(),
    }
}
