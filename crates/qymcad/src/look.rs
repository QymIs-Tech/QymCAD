//! THE LOOK OF THE WINDOW: the colour scheme the settings name, the icons of the themes the settings turn on resolved
//! against it, the fonts the toolkit draws with, and the toolkit's look made from the scheme. The one job owned here is
//! the wiring: the scheme crate owns the colours, the icon crate the cascade, the interface crate the conversion into
//! the toolkit's look ([`qymcad_ui::visuals_of`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_home::{BuiltIn, Change, Home, ResourceKind, ResourceName, ResourceShelf, WATCH_PACE, Wake, Watcher};
use qymcad_icons::{IconCascade, IconId, IconTheme, ResolvedIcon, builtin_sources, resolve};
use qymcad_notice::Notice;
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_scheme::{BuiltinScheme, Palette};
use qymcad_settings::{DevWatch, Settings};
use qymcad_tool::IconRef;
use qymcad_ui::{ButtonIcon, ThemeIcon, ToolIcons, visuals_of};

pub(crate) mod schemes;

/// The face the captions over the model are drawn in, as the toolkit names it.
pub(crate) const BOLD_FACE: &str = "label-bold";

/// The colours and the icons of the program.
pub(crate) struct Looks {
    /// The scheme the settings name.
    pub(crate) palette: Palette,
    /// The built-in schemes, in the order of the page.
    built_in: Vec<Palette>,
    /// The person's own schemes.
    schemes: ResourceShelf<Palette>,
    /// Every icon theme: the built-in ones and the person's.
    themes: ResourceShelf<IconTheme>,
    /// The cascade of the icon themes the settings turn on.
    cascade: IconCascade,
    /// Every icon of the program resolved through the cascade of the themes turned on, painted in the scheme.
    icons: BTreeMap<IconId, ResolvedIcon>,
    /// The watcher of the folder of the icon themes: a theme put in or taken out shows in the list by itself, and a
    /// theme the person watches is read again as its author edits it.
    watcher: Watcher,
    /// The window the watcher wakes after a change, known from the first frame on.
    woken: Arc<std::sync::OnceLock<egui::Context>>,
    /// What the last edit of the schemes came to, said on the page of the schemes under its buttons.
    pub(crate) scheme_note: Option<Notice>,
    /// What the last tool of a folder theme came to, said on the page of the icons where the tool stands.
    pub(crate) icon_note: Option<qymcad_ui::FolderNote>,
}

impl Looks {
    /// The look the settings name, read from `home`.
    pub(crate) fn of(home: &Home, settings: &Settings) -> Looks {
        let schemes = ResourceShelf::<Palette>::load(home, &[]);
        let themes = ResourceShelf::<IconTheme>::load(home, &built_in_themes());
        // started with the themes read, so a theme put in from now on is a change it sees; it wakes the window, which
        // drains it only in a frame, and an idle window draws none
        let woken: Arc<std::sync::OnceLock<egui::Context>> = Arc::default();
        let watcher = Watcher::start_waking(home, &[ResourceKind::IconTheme], waking(&woken));
        let mut looks = Looks {
            palette: qymcad_scheme::dark(),
            built_in: qymcad_scheme::builtin(),
            schemes,
            themes,
            cascade: IconCascade::new(&settings.appearance.icons.active),
            icons: BTreeMap::new(),
            watcher,
            woken,
            scheme_note: None,
            icon_note: None,
        };
        looks.follow(settings);
        looks
    }

    /// THE SCHEME FILES OF THE PERSON'S THAT DID NOT READ, each said with its file and why, as the released start said
    /// "Scheme not read": the scheme in force is then a built-in one, as the settings fall back to it.
    pub(crate) fn told(&self) -> Vec<Notice> {
        self.schemes
            .rejected
            .iter()
            .map(|rejected| crate::doors::shelves::rejected_said(rejected, key!("scheme-load-failed")))
            .collect()
    }

    /// Take the scheme and the icon themes the settings name now.
    pub(crate) fn follow(&mut self, settings: &Settings) {
        let id = settings.appearance.scheme.as_str();
        self.palette = BuiltinScheme::of_id(id)
            .map(BuiltinScheme::palette)
            .or_else(|| self.schemes.get(&settings.appearance.scheme).map(|shelved| shelved.item.clone()))
            .unwrap_or_else(qymcad_scheme::dark);
        self.cascade = IconCascade::new(&settings.appearance.icons.active);
        self.paint_icons();
    }

    /// Every icon resolved again through the cascade and painted in the scheme in force: after the scheme or the
    /// themes changed, and after every live edit of a colour, so an icon drawn in the colours of the scheme follows
    /// the draft at once. An icon is loaded under the digest of its bytes, so a repainted one is a new picture: the
    /// pictures loaded before are let go, or every colour passed through while a colour is dragged would stay loaded.
    pub(crate) fn paint_icons(&mut self) {
        let painted: BTreeMap<IconId, ResolvedIcon> =
            IconId::ALL.iter().map(|id| (*id, resolve(&self.cascade, &self.themes, *id, &self.palette))).collect();
        let repainted =
            painted.keys().any(|id| self.icons.get(id).map(|old| &old.svg) != painted.get(id).map(|new| &new.svg));
        if repainted
            && !self.icons.is_empty()
            && let Some(ctx) = self.woken.get()
        {
            ctx.forget_all_images();
        }
        self.icons = painted;
    }

    /// Every icon theme read, the built-in ones first, and every file that did not read.
    pub(crate) fn themes(&self) -> &ResourceShelf<IconTheme> {
        &self.themes
    }

    /// THE ICON THEMES READ AGAIN from `home` and the icons resolved again, as the settings name them: a theme its
    /// author changed on the disk is drawn as it is now.
    pub(crate) fn reload_themes(&mut self, home: &Home, settings: &Settings) {
        self.themes = ResourceShelf::<IconTheme>::load(home, &built_in_themes());
        self.follow(settings);
    }

    /// THE ICON THEMES READ AGAIN WHEN THE FOLDER OF THE THEMES CHANGED ON THE DISK, as the released program found the
    /// themes on a thread of its own and its manager re-read a watched theme. The folder is looked at once a second on
    /// the watcher's thread ([`qymcad_home::Watcher`], by the content of each theme), which wakes the window after a
    /// change. A theme put in or taken out reads the themes again whatever the settings, and so does an edit of a theme
    /// not drawn (one still being copied in, file by file, or not turned on); an edit of a theme turned on only while
    /// the settings watch it, so a theme in use is not read again under the person unasked. Whether it did: the
    /// window is drawn again then. While a theme is watched, the next look is asked for a pace later as well.
    pub(crate) fn themes_reread(&mut self, home: &Home, settings: &Settings, ctx: &egui::Context) -> bool {
        let _known = self.woken.get_or_init(|| ctx.clone());
        let icons = &settings.appearance.icons;
        let watching = icons.watch == DevWatch::On && !icons.watched.is_empty();
        if watching {
            ctx.request_repaint_after(WATCH_PACE);
        }
        let drawn_unwatched: Vec<&std::path::Path> = icons
            .active
            .iter()
            .filter(|id| !(watching && icons.watched.contains(id)))
            .filter_map(|id| self.themes.get(id)?.source.path())
            .collect();
        let touched = self.watcher.drain().iter().any(|event| match event.change {
            Change::Added | Change::Removed => true,
            Change::Edited => !drawn_unwatched.iter().any(|folder| event.path.starts_with(folder)),
        });
        if touched {
            self.reload_themes(home, settings);
        }
        touched
    }

    /// What wakes the window from another thread, once its first frame made it known: a watcher of other folders
    /// wakes it as the watcher of the themes does.
    pub(crate) fn waker(&self) -> Box<Wake> {
        waking(&self.woken)
    }

    /// The fingerprint of the look, with the interface scale: the toolkit is given a new look only when it changes.
    pub(crate) fn shown(&self, settings: &Settings) -> Shown {
        Shown { palette: self.palette.fingerprint(), scale: settings.appearance.ui_scale.0.to_bits() }
    }
}

/// The wake of the window `woken` holds: a repaint asked once it is known, nothing before.
fn waking(woken: &Arc<std::sync::OnceLock<egui::Context>>) -> Box<Wake> {
    let wakes = Arc::clone(woken);
    Box::new(move || {
        if let Some(ctx) = wakes.get() {
            ctx.request_repaint();
        }
    })
}

impl ToolIcons for Looks {
    fn themed(&self, icon: &IconRef) -> Option<ButtonIcon<'_>> {
        match icon {
            IconRef::Builtin(id) => {
                self.icons.get(id).map(|resolved| ButtonIcon::Theme(ThemeIcon { id: *id, icon: resolved }))
            }
            // A plugin's icons come through its registration; a glyph is the trait's own
            IconRef::Plugin(_) | IconRef::Glyph(_) => None,
        }
    }
}

/// The icon themes compiled into the program, as the shelf reads them.
fn built_in_themes() -> Vec<BuiltIn> {
    builtin_sources()
        .into_iter()
        .filter_map(|theme| ResourceName::new(theme.folder).map(|name| BuiltIn { name, bytes: theme.bytes }))
        .collect()
}

/// What the toolkit was last given: the look of a scheme and an interface scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    palette: u64,
    scale: u64,
}

/// GIVE THE TOOLKIT THE LOOK: the visuals of the scheme and the interface scale. The scheme is given to the toolkit's
/// light theme and its dark one alike: the toolkit follows the system's theme and keeps visuals per theme, and given
/// to the theme standing at the start alone, a desktop turned light later gave the window the toolkit's own light look.
pub(crate) fn show(ctx: &egui::Context, looks: &Looks, settings: &Settings) {
    let visuals = visuals_of(&looks.palette);
    ctx.set_visuals_of(egui::Theme::Light, visuals.clone());
    ctx.set_visuals_of(egui::Theme::Dark, visuals);
    // The toolkit's zoom is f32; the setting is judged to 0.5 .. 3.0 by its row.
    let zoom = qymcad_math::single(settings.appearance.ui_scale.0);
    ctx.set_zoom_factor(zoom);
}

/// INSTALL THE FONTS: the toolkit's own, the icon font of the interface, and a bold face for the captions drawn over
/// the model, where a thin face is lost against the geometry; then the loaders of the icon themes' pictures.
pub(crate) fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    fonts.font_data.insert(BOLD_FACE.to_owned(), Arc::new(egui::FontData::from_static(qymcad_fonts::LABEL_FONT)));
    fonts.families.insert(egui::FontFamily::Name(BOLD_FACE.into()), vec![BOLD_FACE.to_owned()]);
    ctx.set_fonts(fonts);
    qymcad_ui::install_loaders(ctx);
    // THE SIZE OF A HINT, as the released program set it (`look.rs`): 11 points against a body of 12.5, 0.88 of it;
    // the toolkit's own 9 points were 0.72 of it and unreadable at every scale. Both themes: the toolkit keeps a style
    // per theme. Reported behaviour: the hints of the settings, and everywhere, were very small.
    ctx.all_styles_mut(|style| {
        if let Some(small) = style.text_styles.get_mut(&egui::TextStyle::Small) {
            small.size = HINT_SIZE;
        }
    });
}

/// The size of the words of a hint, points.
const HINT_SIZE: f32 = 11.0;

/// THE ICON THEMES ASKED FROM THE PAGE OF THE LOOK: read again from the disk and said so, or a tool of a folder theme
/// run, its note kept under the page and the themes read again.
pub(crate) fn icons_asked(world: &mut crate::program::World, asked: &crate::ask::IconsAsk) {
    let home = world.session.read().home().clone();
    let settings = world.store.settings().clone();
    match asked {
        crate::ask::IconsAsk::Reload => {
            world.looks.reload_themes(&home, &settings);
            let phrase = Phrase::new(key!("icontheme-mgr-reloaded"));
            let notice = Notice { tone: Tone::Done, phrase };
            world.session.say(notice, qymcad_notice::Source::Window);
        }
        crate::ask::IconsAsk::Folder(folder) => {
            let note = icon_folder(folder);
            world.looks.reload_themes(&home, &settings);
            world.looks.icon_note = Some(note);
        }
    }
}

/// WHAT A TOOL OF A FOLDER THEME CAME TO: its SVG files cleaned in place ([`qymcad_icons::clean_folder`]: how many
/// were cleaned and how many need repair by hand, and those files), or the folder packed under the manifest the author
/// filled in and written to the package file ([`qymcad_icons::package`]: how many icons it holds and where it is).
fn icon_folder(asked: &qymcad_ui::FolderAsk) -> qymcad_ui::FolderNote {
    use qymcad_phrase::{Arg, Phrase, Tone, key};
    use qymcad_ui::{FolderNote, FolderTool};
    let notice = |tone, phrase| Notice { tone, phrase };
    let refused = |refusal: qymcad_home::Refusal| notice(refusal.tone, refusal.phrase);
    match asked {
        qymcad_ui::FolderAsk::Clean(folder) => {
            let (notice, repair) = match qymcad_icons::clean_folder(folder) {
                Ok(report) if report.cleaned.is_empty() && report.failed.is_empty() => {
                    (notice(Tone::Info, Phrase::new(key!("icontheme-mgr-clean-none"))), Vec::new())
                }
                Ok(report) => {
                    let summary = Phrase::new(key!("icontheme-mgr-clean-summary"))
                        .with("count", Arg::count(report.cleaned.len()))
                        .with("failed", Arg::count(report.failed.len()));
                    let tone = if report.failed.is_empty() { Tone::Done } else { Tone::Warning };
                    (notice(tone, summary), report.failed)
                }
                Err(refusal) => (refused(refusal), Vec::new()),
            };
            FolderNote { folder: folder.clone(), tool: FolderTool::Clean, notice, repair }
        }
        qymcad_ui::FolderAsk::Package(package) => {
            let said = packed(package);
            FolderNote { folder: package.folder.clone(), tool: FolderTool::Package, notice: said, repair: Vec::new() }
        }
    }
}

/// The folder packed under the manifest the author filled in and written to the package file, or why not.
fn packed(package: &qymcad_ui::PackageAsk) -> Notice {
    use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
    let notice = |tone, phrase| Notice { tone, phrase };
    let refused = |refusal: qymcad_home::Refusal| notice(refusal.tone, refusal.phrase);
    let manifest = match qymcad_icons::IconManifest::new(package.fields.clone()) {
        Ok(manifest) => manifest,
        Err(problem) => return notice(Tone::Refusal, problem.phrase()),
    };
    if package.output.as_os_str().is_empty() {
        return notice(Tone::Refusal, Phrase::new(key!("icontheme-packager-output-empty")));
    }
    match qymcad_icons::package(&package.folder, &manifest) {
        Ok(packaged) => match qymcad_home::write_atomically(&package.output, &packaged.bytes) {
            Ok(()) => notice(
                Tone::Done,
                Phrase::new(key!("icontheme-packager-success"))
                    .with("count", Arg::count(packaged.report.included.len()))
                    .with("path", Arg::path(&package.output)),
            ),
            Err(refusal) => refused(refusal),
        },
        Err(refusal) => refused(refusal),
    }
}
