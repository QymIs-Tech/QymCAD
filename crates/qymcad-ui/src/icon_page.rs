//! THE PAGE OF THE ICON THEMES: the cascade of the themes turned on, the first asked first, each moved up, down or
//! turned off; the default theme under them all; the installed themes turned off, each with how it came (a folder, a
//! package, built in) and a conflict of its id when it has one; the files that did not read; and the theme chosen in
//! the lists inspected: its manifest, how many icons of the program it draws, its README or the gallery of its icons
//! painted in the scheme, and, for a folder theme, whether it is watched for changes while it is being drawn. A theme
//! whose id another took first is inspected by its own file: why it is not used, where it is, how to give it an id of
//! its own, and its manifest, as the released manager laid the conflict out.
//!
//! The page answers the new choice of the themes through the settings' one door, or a reload of the themes from the
//! disk.

use crate::glyph_words;
use egui::{RichText, Ui};
use egui_phosphor::regular as ph;
use qymcad_home::{Conflict, ResourceId, ResourceShelf, Shelved, Source};
use qymcad_icons::{DEFAULT_THEME, IconCategory, IconId, IconSource, IconTheme, Readme, ResolvedIcon, paint_tokens};
use qymcad_phrase::{Arg, Notice, Phrase, Tone, key};
use qymcad_scheme::Palette;
use qymcad_settings::{DevWatch, IconChoice};
use qymcad_words::Words;

use crate::icon::{ButtonIcon, ThemeIcon, icon_widget};
use crate::icon_tools::{FolderAsk, FolderTheme, InCascade, PackagerForm, folder_tools};
use crate::voice::NoticeSize;

/// What the person asked of the page of the icon themes.
#[derive(Clone, Debug, PartialEq)]
pub enum IconPageAsk {
    /// The themes turned on, their order, the watched ones: the new value of the setting.
    Choice(IconChoice),
    /// The themes read again from the disk.
    Reload,
    /// A folder theme cleaned or packed.
    Folder(FolderAsk),
}

/// Which view of the theme inspected stands open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconTab {
    /// Its README, or its manifest when it has none.
    #[default]
    Readme,
    /// Its icons.
    Gallery,
}

/// The theme inspected: the one used under its id, or one whose id another took first, known by its file, since the
/// id names the one used.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Inspected {
    /// The theme used under this id.
    Used(ResourceId),
    /// The theme of this file, its id taken by another met before it.
    Shadowed(std::path::PathBuf),
}

/// The page's own state between frames, owned by the caller.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IconPageState {
    inspected: Option<Inspected>,
    tab: IconTab,
    search: String,
    packager: Option<PackagerForm>,
}

/// What the page shows.
pub struct IconPageView<'a> {
    /// Every theme read, built-ins first, and every file that did not read.
    pub themes: &'a ResourceShelf<IconTheme>,
    /// The choice of the settings.
    pub choice: &'a IconChoice,
    /// The scheme the icons of the gallery are painted in.
    pub palette: &'a Palette,
    /// The words of the page.
    pub words: &'a Words,
    /// What the last tool of a folder theme came to.
    pub note: Option<&'a crate::icon_tools::FolderNote>,
}

/// The size of an icon of the gallery, points.
const GALLERY_ICON: f32 = 28.0;

/// Draws the page of the icon themes; answers what the person asked.
pub fn icon_page(ui: &mut Ui, view: &IconPageView<'_>, state: &mut IconPageState) -> Option<IconPageAsk> {
    let words = view.words;
    let mut asked = None;
    ui.label(RichText::new(words.say_key(key!("settings-icon-themes-desc"))).small().weak());
    ui.add_space(4.0);
    ui.label(RichText::new(words.say_key(key!("icontheme-mgr-active-cascade"))).strong());
    ui.label(RichText::new(words.say_key(key!("settings-icon-themes-priority-hint"))).small().weak());
    let active: Vec<&ResourceId> = view.choice.active.iter().filter(|id| id.as_str() != DEFAULT_THEME).collect();
    for (place, id) in active.iter().enumerate() {
        let _row = ui.horizontal(|ui| {
            inspect_button(ui, view, state, Inspected::Used((*id).clone()));
            let up = ui.add_enabled(place > 0, egui::Button::new(ph::ARROW_UP).small());
            if up.on_hover_text(words.say_key(key!("icontheme-mgr-move-up"))).clicked() {
                asked = Some(IconPageAsk::Choice(moved(view.choice, id, Move::Up)));
            }
            let down = ui.add_enabled(place + 1 < active.len(), egui::Button::new(ph::ARROW_DOWN).small());
            if down.on_hover_text(words.say_key(key!("icontheme-mgr-move-down"))).clicked() {
                asked = Some(IconPageAsk::Choice(moved(view.choice, id, Move::Down)));
            }
            let off = ui.add(egui::Button::new(ph::MINUS).small());
            if off.on_hover_text(words.say_key(key!("icontheme-mgr-deactivate-btn"))).clicked() {
                asked = Some(IconPageAsk::Choice(turned(view.choice, id, Turn::Off)));
            }
        });
    }
    let _base = ui.horizontal(|ui| {
        if let Some(base) = ResourceId::new(DEFAULT_THEME) {
            inspect_button(ui, view, state, Inspected::Used(base));
        }
        ui.weak(glyph_words(ph::HEXAGON, &words.say_key(key!("pl-builtin"))));
    });
    ui.add_space(6.0);
    ui.label(RichText::new(words.say_key(key!("icontheme-mgr-available-themes"))).strong());
    let available: Vec<&Shelved<IconTheme>> = view
        .themes
        .items
        .iter()
        .filter(|shelved| {
            let id = shelved.item.manifest().resource_id();
            id.as_str() != DEFAULT_THEME && !view.choice.active.contains(id)
        })
        .collect();
    if available.is_empty() {
        ui.label(RichText::new(words.say_key(key!("settings-icon-themes-none-available"))).weak());
    }
    for shelved in available {
        let id = shelved.item.manifest().resource_id();
        let _row = ui.horizontal(|ui| {
            // a theme whose id was taken comes from a file: the built-ins are met first and never lose their id
            let target = match (&shelved.conflict, shelved.source.path()) {
                (Conflict::SameIdAsBuiltIn | Conflict::SameIdAsUser { .. }, Some(path)) => {
                    Inspected::Shadowed(path.to_path_buf())
                }
                (Conflict::None, _) | (Conflict::SameIdAsBuiltIn | Conflict::SameIdAsUser { .. }, None) => {
                    Inspected::Used(id.clone())
                }
            };
            inspect_button(ui, view, state, target);
            ui.label(RichText::new(words.say_key(format_key(&shelved.source))).small().weak());
            if shelved.conflict == Conflict::None {
                let on = ui
                    .add(egui::Button::new(glyph_words(ph::PLUS, &words.say_key(key!("icontheme-mgr-activate-btn")))));
                if on.clicked() {
                    state.inspected = Some(Inspected::Used(id.clone()));
                    asked = Some(IconPageAsk::Choice(turned(view.choice, id, Turn::On)));
                }
            } else {
                let conflict = Notice { tone: Tone::Error, phrase: Phrase::new(key!("icontheme-mgr-conflict-badge")) };
                let _said = crate::voice::say(ui, &conflict, NoticeSize::Small, view.palette, words);
            }
        });
    }
    if !view.themes.rejected.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new(words.say_key(key!("icontheme-mgr-rejected-title"))).strong());
        for rejected in &view.themes.rejected {
            ui.label(RichText::new(format!("{}: {}", rejected.path.display(), words.say(&rejected.why))).small());
        }
    }
    ui.separator();
    asked.or_else(|| inspected(ui, view, state))
}

/// The name of a theme as a button that inspects it, lit while it is inspected.
fn inspect_button(ui: &mut Ui, view: &IconPageView<'_>, state: &mut IconPageState, target: Inspected) {
    let language = view.words.language().as_str();
    let name = match (shelved_of(view.themes, &target), &target) {
        (Some(shelved), _) => shelved.item.manifest().name_in(language).to_owned(),
        (None, Inspected::Used(id)) => id.as_str().to_owned(),
        (None, Inspected::Shadowed(path)) => path.display().to_string(),
    };
    let lit = state.inspected.as_ref() == Some(&target);
    if ui.selectable_label(lit, name).clicked() {
        state.inspected = Some(target);
    }
}

/// The theme on the shelf `target` names: the first met under its id, or the one of its file whose id was taken.
fn shelved_of<'a>(themes: &'a ResourceShelf<IconTheme>, target: &Inspected) -> Option<&'a Shelved<IconTheme>> {
    themes.items.iter().find(|shelved| match target {
        Inspected::Used(id) => shelved.conflict == Conflict::None && shelved.item.manifest().resource_id() == id,
        Inspected::Shadowed(path) => shelved.conflict != Conflict::None && shelved.source.path() == Some(path),
    })
}

/// The catalogue key of how a theme came: from a folder, a package, or built in.
fn format_key(source: &Source) -> qymcad_phrase::Key {
    match source {
        Source::BuiltIn => key!("bundle-format-embedded"),
        Source::User { path } | Source::Portable { path } if path.is_dir() => key!("bundle-format-folder"),
        Source::User { .. } | Source::Portable { .. } => key!("bundle-format-package"),
    }
}

/// THE THEME INSPECTED: its manifest, how much it draws, a folder theme watched or not, and its README or gallery.
fn inspected(ui: &mut Ui, view: &IconPageView<'_>, state: &mut IconPageState) -> Option<IconPageAsk> {
    let words = view.words;
    let Some(shelved) = state.inspected.as_ref().and_then(|target| shelved_of(view.themes, target)) else {
        ui.label(RichText::new(words.say_key(key!("icontheme-mgr-no-pack-selected"))).weak());
        return None;
    };
    if shelved.conflict != Conflict::None {
        conflict(ui, view, shelved);
        return None;
    }
    let mut asked = None;
    let theme = &shelved.item;
    let manifest = theme.manifest();
    let language = words.language().as_str();
    ui.label(RichText::new(manifest.name_in(language)).strong());
    ui.label(RichText::new(manifest.description_in(language)).small());
    manifest_lines(ui, words, theme);
    let coverage = theme.coverage();
    let percent = coverage.present.saturating_mul(100).checked_div(coverage.total).unwrap_or(0);
    let total = Phrase::new(key!("icontheme-mgr-total-icons"))
        .with("count", Arg::Text(coverage.present.to_string()))
        .with("total", Arg::Text(coverage.total.to_string()))
        .with("percent", Arg::Text(percent.to_string()));
    ui.label(RichText::new(words.say(&total)).small());
    let _checked = crate::voice::say(ui, &checked(theme), NoticeSize::Small, view.palette, words);
    if let Source::User { path } | Source::Portable { path } = &shelved.source {
        if path.is_dir() {
            let id = manifest.resource_id();
            let mut watched = view.choice.watched.contains(id);
            if ui.checkbox(&mut watched, words.say_key(key!("icontheme-mgr-watch-this-pack"))).changed() {
                let watch = if watched { DevWatch::On } else { DevWatch::Off };
                asked = Some(IconPageAsk::Choice(watched_as(view.choice, id, watch)));
            }
            if ui.button(glyph_words(ph::ARROW_CLOCKWISE, &words.say_key(key!("settings-icon-reload-now")))).clicked() {
                asked = Some(IconPageAsk::Reload);
            }
            let cascade = if view.choice.active.contains(id) { InCascade::On } else { InCascade::Off };
            let folder = FolderTheme { words, theme, folder: path, cascade, note: view.note, palette: view.palette };
            if let Some(tool) = folder_tools(ui, &folder, &mut state.packager) {
                asked = Some(IconPageAsk::Folder(tool));
            }
        } else {
            ui.label(RichText::new(words.say_key(key!("settings-icon-watch-folder-only"))).small().weak());
        }
    }
    let _tabs = ui.horizontal(|ui| {
        let _readme =
            ui.selectable_value(&mut state.tab, IconTab::Readme, words.say_key(key!("icontheme-mgr-tab-readme")));
        let _gallery =
            ui.selectable_value(&mut state.tab, IconTab::Gallery, words.say_key(key!("icontheme-mgr-tab-gallery")));
    });
    match state.tab {
        IconTab::Readme => match theme.readme_in(language) {
            Readme::File(text) => {
                ui.label(RichText::new(text).small());
            }
            Readme::FromManifest => {
                ui.label(RichText::new(manifest.description_in(language)).small());
            }
        },
        IconTab::Gallery => gallery(ui, view, theme, &mut state.search),
    }
    asked
}

/// WHAT THE CHECK OF A THEME'S ICONS FOUND, said before anything can be done about it: how many icon files of the
/// theme were refused (their faults on each icon of the gallery), or that every one passed.
fn checked(theme: &IconTheme) -> Notice {
    let icon = |path: &str| IconId::ALL.iter().any(|id| id.file() == path);
    let refused = theme.report().rejected.iter().filter(|rejected| icon(&rejected.path)).count();
    if refused == 0 {
        Notice { tone: Tone::Done, phrase: Phrase::new(key!("icontheme-mgr-hygiene-clean")) }
    } else {
        let phrase = Phrase::new(key!("icontheme-mgr-hygiene-warning")).with("count", Arg::Text(refused.to_string()));
        Notice { tone: Tone::Warning, phrase }
    }
}

/// The lines of a theme's manifest: its id, version, author and licence.
fn manifest_lines(ui: &mut Ui, words: &Words, theme: &IconTheme) {
    let manifest = theme.manifest();
    let fields = manifest.fields();
    let meta = |name: qymcad_phrase::Key, value: &str| {
        words.say(&Phrase::new(name).with("value", Arg::Text(value.to_owned())))
    };
    ui.label(RichText::new(meta(key!("icontheme-mgr-meta-id"), manifest.id())).small().weak());
    ui.label(RichText::new(meta(key!("icontheme-mgr-meta-version"), &fields.version)).small().weak());
    ui.label(RichText::new(meta(key!("icontheme-mgr-meta-author"), &fields.author)).small().weak());
    ui.label(RichText::new(meta(key!("icontheme-mgr-meta-license"), &fields.license)).small().weak());
}

/// A THEME WHOSE ID ANOTHER TOOK FIRST: that it is not used and why (the id of the default theme, or of a theme met
/// before it), the file it came from, how to give it an id of its own (in the manifest of a folder, or of the package
/// unpacked), and its manifest.
fn conflict(ui: &mut Ui, view: &IconPageView<'_>, shelved: &Shelved<IconTheme>) {
    let words = view.words;
    let manifest = shelved.item.manifest();
    let id = Arg::Text(manifest.id().to_owned());
    ui.label(RichText::new(manifest.name_in(words.language().as_str())).strong());
    let title = Notice { tone: Tone::Error, phrase: Phrase::new(key!("icontheme-mgr-conflict-title")) };
    let _title = crate::voice::say(ui, &title, NoticeSize::Line, view.palette, words);
    // the words of the reserved id name the default theme; another built-in taken is an id met before, as released
    let why = if shelved.conflict == Conflict::SameIdAsBuiltIn && manifest.id() == DEFAULT_THEME {
        key!("icontheme-mgr-conflict-default-desc")
    } else {
        key!("icontheme-mgr-conflict-desc")
    };
    ui.label(words.say(&Phrase::new(why).with("id", id.clone())));
    let path = shelved.source.path();
    if let Some(path) = path {
        let source = format!("{}: {}", words.say_key(key!("icontheme-mgr-conflict-path-label")), path.display());
        ui.label(RichText::new(source).small().monospace().weak());
    }
    ui.add_space(6.0);
    ui.label(RichText::new(words.say_key(key!("icontheme-mgr-conflict-fix-title"))).strong());
    let fix = if path.is_some_and(std::path::Path::is_dir) {
        key!("icontheme-mgr-conflict-fix-folder")
    } else {
        key!("icontheme-mgr-conflict-fix-archive")
    };
    ui.label(words.say(&Phrase::new(fix).with("id", id)));
    ui.add_space(6.0);
    ui.label(RichText::new(words.say_key(key!("icontheme-mgr-meta-title"))).strong());
    manifest_lines(ui, words, &shelved.item);
}

/// THE ICONS OF A THEME by category, painted in the scheme, those it does not draw named under them; a search by the
/// file of an icon narrows them.
fn gallery(ui: &mut Ui, view: &IconPageView<'_>, theme: &IconTheme, search: &mut String) {
    let words = view.words;
    let _search =
        ui.add(egui::TextEdit::singleline(search).hint_text(words.say_key(key!("icontheme-mgr-search-icons"))));
    let wanted = search.trim().to_lowercase();
    let shown: Vec<IconId> = IconId::ALL
        .iter()
        .copied()
        .filter(|id| wanted.is_empty() || id.file().to_lowercase().contains(&wanted))
        .collect();
    if shown.is_empty() {
        ui.label(RichText::new(words.say_key(key!("icontheme-mgr-no-icons-found"))).weak());
        return;
    }
    for category in IconCategory::ALL {
        let of_category: Vec<IconId> = shown.iter().copied().filter(|id| id.category() == *category).collect();
        if of_category.is_empty() {
            continue;
        }
        ui.label(RichText::new(words.say_key(category_key(*category))).small().strong());
        let _icons = ui.horizontal_wrapped(|ui| {
            for id in of_category {
                // every icon says the file it is in the theme, as a person looks for it in the folder
                let file = id.file();
                let refused = theme.report().rejected.iter().find(|rejected| rejected.path == file);
                if let Some(svg) = theme.svg(id) {
                    let painted = ResolvedIcon {
                        svg: paint_tokens(&svg, view.palette).into(),
                        from: IconSource::Theme(theme.manifest().resource_id().clone()),
                    };
                    let shown = icon_widget(ui, ButtonIcon::Theme(ThemeIcon { id, icon: &painted }), GALLERY_ICON);
                    let _hover = shown.on_hover_text(file);
                } else if let Some(refused) = refused {
                    let look = crate::look_of(Tone::Warning, view.palette);
                    let mark = RichText::new(look.icon.unwrap_or(ph::WARNING)).size(GALLERY_ICON);
                    let mark = look.colour.map_or(mark.clone(), |colour| mark.color(colour));
                    let why = words.say(&qymcad_phrase::Said::phrase(&refused.fault));
                    let said = format!("{}: {why}\n{file}", words.say_key(key!("icontheme-mgr-gallery-invalid")));
                    let _hover = ui.label(mark).on_hover_text(said);
                } else {
                    let missing = ui.label(RichText::new(ph::SQUARE).size(GALLERY_ICON).weak());
                    let said = format!("{}\n{file}", words.say_key(key!("icontheme-mgr-gallery-missing")));
                    let _hover = missing.on_hover_text(said);
                }
            }
        });
    }
}

/// The catalogue key of a category's caption in the gallery.
fn category_key(category: IconCategory) -> qymcad_phrase::Key {
    match category {
        IconCategory::Sketch => key!("icontheme-mgr-filter-sketch"),
        IconCategory::Constraint => key!("icontheme-mgr-filter-constraint"),
        IconCategory::Datum => key!("icontheme-mgr-filter-datum"),
        IconCategory::Part => key!("icontheme-mgr-filter-part"),
        IconCategory::Assembly => key!("icontheme-mgr-filter-assembly"),
    }
}

/// A move of a theme in the cascade.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Move {
    Up,
    Down,
}

/// The choice with `id` moved one place up or down the cascade.
fn moved(choice: &IconChoice, id: &ResourceId, step: Move) -> IconChoice {
    let mut next = choice.clone();
    if let Some(place) = next.active.iter().position(|active| active == id) {
        let other = match step {
            Move::Up => place.checked_sub(1),
            Move::Down => place.checked_add(1).filter(|other| *other < next.active.len()),
        };
        if let Some(other) = other {
            next.active.swap(place, other);
        }
    }
    next
}

/// Which way a theme is turned: out of the cascade or into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    /// Out of the cascade, among the installed themes turned off.
    Off,
    /// Last of the themes turned on, over the default one, as the released manager did.
    On,
}

/// The two lists of a choice a turn moves a theme between.
struct Lists<'a> {
    from: &'a mut Vec<ResourceId>,
    to: &'a mut Vec<ResourceId>,
}

/// The choice with `id` turned `turn`.
fn turned(choice: &IconChoice, id: &ResourceId, turn: Turn) -> IconChoice {
    let mut next = choice.clone();
    let IconChoice { active, inactive, .. } = &mut next;
    let Lists { from, to } = match turn {
        Turn::Off => Lists { from: active, to: inactive },
        Turn::On => Lists { from: inactive, to: active },
    };
    from.retain(|other| other != id);
    if !to.contains(id) {
        to.push(id.clone());
    }
    next
}

/// The choice with the folder theme `id` watched (`On`) or not; watching is on while any theme is watched.
fn watched_as(choice: &IconChoice, id: &ResourceId, watched: DevWatch) -> IconChoice {
    let mut next = choice.clone();
    next.watched.retain(|other| other != id);
    if watched == DevWatch::On {
        next.watched.push(id.clone());
    }
    next.watch = if next.watched.is_empty() { DevWatch::Off } else { DevWatch::On };
    next
}
