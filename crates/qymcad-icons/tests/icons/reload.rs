//! A theme edited on disk reads again as edited: each edit of the release's live-watch checks is made in a person's
//! folder, the survey of the folders sees the theme changed, and the shelf read again draws what is on the disk now -
//! an edited icon, a removed one from the default, an added one back, six edits in a row, a renamed theme, a file
//! caught empty mid-write and then whole, and a theme whose id changed under the cascade that still names the old id.
//!
//! The watcher thread and the toolkit's image loaders of the same file are not the icons crate's:
//! `qymcad-home/tests/watcher.rs` holds the thread.

use std::path::{Path, PathBuf};

use qymcad_home::{Change, Home, ResourceKind, ResourceShelf, Survey};
use qymcad_icons::{DEFAULT_THEME, IconCascade, IconId, IconSource, IconTheme, ResolvedIcon, resolve};
use qymcad_scheme::dark;

use crate::kit::{default_built_in, fresh_folder, id, put, themes_folder};

/// The icon a watched theme starts with.
const INITIAL: &[u8] = br#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="10"/></svg>"#;
/// The same icon edited.
const UPDATED: &[u8] = br#"<svg viewBox="0 0 24 24"><rect width="24" height="24"/></svg>"#;

/// The id and the name a manifest of the watched theme is written with.
struct Named {
    id: &'static str,
    name: &'static str,
}

/// The manifest of the watched theme.
fn manifest(named: &Named) -> Vec<u8> {
    let Named { id, name } = named;
    format!("(id: \"{id}\", name: \"{name}\", version: \"1.0.0\", author: \"Dev\", license: \"MIT\")").into_bytes()
}

/// A home with one watched theme folder, and what the checks look at in it.
struct Watched {
    home: Home,
    theme: PathBuf,
    seen: Survey,
}

impl Watched {
    /// The home and its theme folder, surveyed once.
    fn new(name: &str) -> Watched {
        let home = Home::under(fresh_folder(name));
        let theme = themes_folder(&home).join("watch_theme");
        put(&theme, "manifest.ron", &manifest(&Named { id: "watch-theme", name: "Watch Theme" }));
        put(&theme, "icons/sketch/line.svg", INITIAL);
        // A second icon keeps the theme a theme while its first one is removed.
        put(&theme, "icons/sketch/circle.svg", INITIAL);
        let seen = Survey::of(&home, &[ResourceKind::IconTheme]);
        Watched { home, theme, seen }
    }

    /// Whether the survey since the last one sees the theme folder edited.
    fn changed(&mut self) -> bool {
        let now = Survey::of(&self.home, &[ResourceKind::IconTheme]);
        let events = self.seen.changes_to(&now);
        self.seen = now;
        events.iter().any(|event| event.path == self.theme && event.change == Change::Edited)
    }

    /// The shelf read again, as the program reads it on a change.
    fn shelf(&self) -> ResourceShelf<IconTheme> {
        ResourceShelf::<IconTheme>::load(&self.home, &[default_built_in()])
    }

    /// The icon the cascade gives from the shelf read again.
    fn drawn(&self, cascade: &IconCascade, icon: IconId) -> ResolvedIcon {
        resolve(cascade, &self.shelf(), icon, &dark())
    }

    /// The path of a file of the theme.
    fn file(&self, path: &str) -> PathBuf {
        self.theme.join(path)
    }
}

/// What the shelf read again must draw for the line icon after an edit.
enum Drawn {
    /// The watched theme's icon, these bytes.
    Watched(&'static [u8]),
    /// The default theme's.
    Default,
}

/// An edit of the watched theme and what is drawn after it.
struct Edit {
    why: &'static str,
    content: Option<&'static [u8]>,
    path: &'static str,
    want: Drawn,
}

/// Make an edit on the disk: write the file, or remove it.
fn make(theme: &Path, edit: &Edit) {
    match edit.content {
        Some(bytes) => put(theme, edit.path, bytes),
        None => std::fs::remove_file(theme.join(edit.path)).expect("the file is removed"),
    }
}

#[test]
fn every_edit_of_a_watched_theme_is_seen_and_drawn_after_the_shelf_is_read_again() {
    let mut watched = Watched::new("reload");
    let cascade = IconCascade::new(&[id("watch-theme")]);
    let first = watched.drawn(&cascade, IconId::SketchLine);
    assert_eq!(first.from, IconSource::Theme(id("watch-theme")));
    assert_eq!(&*first.svg, INITIAL);
    assert!(!watched.changed(), "a survey without an edit saw a change");

    let line = "icons/sketch/line.svg";
    let edits = [
        Edit { why: "the icon edited", path: line, content: Some(UPDATED), want: Drawn::Watched(UPDATED) },
        Edit { why: "the icon removed", path: line, content: None, want: Drawn::Default },
        Edit { why: "the icon added back", path: line, content: Some(INITIAL), want: Drawn::Watched(INITIAL) },
        Edit { why: "the icon caught empty mid-write", path: line, content: Some(b""), want: Drawn::Default },
        Edit { why: "the icon written whole", path: line, content: Some(UPDATED), want: Drawn::Watched(UPDATED) },
    ];
    let mut wrong = Vec::new();
    for edit in &edits {
        make(&watched.theme, edit);
        if !watched.changed() {
            wrong.push(format!("{}: the survey saw no change", edit.why));
        }
        let drawn = watched.drawn(&cascade, IconId::SketchLine);
        let right = match edit.want {
            Drawn::Watched(bytes) => drawn.from == IconSource::Theme(id("watch-theme")) && &*drawn.svg == bytes,
            Drawn::Default => drawn.from == IconSource::Theme(id(DEFAULT_THEME)),
        };
        if !right {
            wrong.push(format!("{}: drawn from {:?}", edit.why, drawn.from));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn six_edits_in_a_row_are_each_seen_and_drawn() {
    let mut watched = Watched::new("six-edits");
    let cascade = IconCascade::new(&[id("watch-theme")]);
    let mut wrong = Vec::new();
    for edit in 1..=6 {
        let content = format!(r#"<svg viewBox="0 0 24 24"><path d="M0 0 L{0} {0}"/></svg>"#, edit * 10);
        let icon = if edit % 2 == 1 { IconId::SketchLine } else { IconId::SketchCircle };
        std::fs::write(watched.file(&icon.file()), &content).unwrap();
        if !watched.changed() {
            wrong.push(format!("edit {edit}: the survey saw no change"));
        }
        let drawn = watched.drawn(&cascade, icon);
        if &*drawn.svg != content.as_bytes() {
            wrong.push(format!("edit {edit}: {icon:?} drawn from {:?} is not the edited file", drawn.from));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_renamed_theme_is_read_under_its_new_name_and_stays_in_the_cascade() {
    let mut watched = Watched::new("renamed");
    put(&watched.theme, "manifest.ron", &manifest(&Named { id: "watch-theme", name: "Watch Theme Updated" }));
    assert!(watched.changed(), "the survey saw no change of the manifest");
    let shelf = watched.shelf();
    let theme = shelf.get(&id("watch-theme")).expect("the theme is still on the shelf");
    assert_eq!(theme.item.manifest().fields().name, "Watch Theme Updated");
    let cascade = IconCascade::new(&[id("watch-theme")]);
    assert_eq!(watched.drawn(&cascade, IconId::SketchLine).from, IconSource::Theme(id("watch-theme")));
}

#[test]
fn a_theme_whose_id_changed_is_drawn_from_no_more_and_the_new_id_waits_to_be_activated() {
    let mut watched = Watched::new("id-changed");
    let old = IconCascade::new(&[id("watch-theme")]);
    assert_eq!(watched.drawn(&old, IconId::SketchLine).from, IconSource::Theme(id("watch-theme")));

    put(&watched.theme, "manifest.ron", &manifest(&Named { id: "watched-new", name: "Watched Theme" }));
    assert!(watched.changed(), "the survey saw no change of the id");
    let shelf = watched.shelf();
    assert!(shelf.get(&id("watch-theme")).is_none(), "the old id stayed on the shelf");
    assert!(shelf.get(&id("watched-new")).is_some(), "the new id was not found");
    assert_eq!(watched.drawn(&old, IconId::SketchLine).from, IconSource::Theme(id(DEFAULT_THEME)));

    put(&watched.theme, "icons/sketch/line.svg", UPDATED);
    assert!(watched.changed());
    assert_eq!(
        watched.drawn(&old, IconId::SketchLine).from,
        IconSource::Theme(id(DEFAULT_THEME)),
        "a theme under a new id was drawn before it was activated"
    );
    let new = IconCascade::new(&[id("watched-new")]);
    assert_eq!(&*watched.drawn(&new, IconId::SketchLine).svg, UPDATED);
}
