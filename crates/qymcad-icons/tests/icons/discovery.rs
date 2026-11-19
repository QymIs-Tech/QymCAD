//! Every theme on disk or built in is found, valid and complete: the built-in themes name and document themselves in
//! every language and draw every icon of the program through the cascade; the format description lists every icon; a
//! preview is taken only when it is safe and within its size; the person's folder gives its folder and package themes,
//! names the corrupt ones, and keeps two themes of one id both shelved with the later one never drawn; the leftovers
//! of editors and the temporary files of the cleaner are neither read nor touched.

use std::collections::BTreeSet;

use qymcad_home::{Conflict, Home, ResourceShelf, Source};
use qymcad_icons::{
    DEFAULT_THEME, FileFault, IconCascade, IconId, IconManifest, IconSource, IconTheme, MAX_ENTRY_BYTES, PreviewFormat,
    Readme, SvgUse, ThemeProblem, builtin_themes, check_svg, clean_folder, format_readme, package, read_folder,
    resolve,
};
use qymcad_phrase::Said;
use qymcad_scheme::dark;

use crate::kit::{default_built_in, every_file_under, fresh_folder, id, put, themes_folder};
use crate::themes::{manifest_text, named, shelved, theme_files};

/// A good icon of the release's discovery checks.
const LINE: &[u8] = br#"<svg viewBox="0 0 64 64"><line x1="0" y1="0" x2="64" y2="64"/></svg>"#;

#[test]
fn the_default_theme_names_and_documents_itself_in_every_language_of_the_program() {
    let themes = builtin_themes().expect("the built-in themes read");
    let default = &themes[0];
    let manifest = default.manifest();
    assert_eq!(manifest.id(), DEFAULT_THEME);
    assert_eq!(manifest.fields().name, "Default");
    let plain = default.readme_in("en");
    assert!(matches!(&plain, Readme::File(text) if text.contains("Default")), "no README of its own: {plain:?}");
    let mut wrong = Vec::new();
    for language in ["kk", "ru", "uk"] {
        if !manifest.fields().translations.contains_key(language) {
            wrong.push(format!("{language}: no translation"));
        }
        if manifest.description_in(language) == manifest.fields().description {
            wrong.push(format!("{language}: the description is not translated"));
        }
        let readme = default.readme_in(language);
        if readme == plain || !matches!(readme, Readme::File(_)) {
            wrong.push(format!("{language}: no README of the language"));
        }
    }
    assert_eq!(default.coverage().present, default.coverage().total, "the default does not draw every icon");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn every_built_in_theme_carries_a_valid_pack_icon_and_only_valid_icons() {
    let mut wrong = Vec::new();
    for theme in builtin_themes().expect("the built-in themes read") {
        let name = theme.manifest().id().to_owned();
        if theme.report().included.is_empty() {
            wrong.push(format!("{name}: draws no icon"));
        }
        match theme.pack_icon() {
            Some(icon) if check_svg(&icon, SvgUse::Icon).is_ok() => {}
            other => wrong.push(format!("{name}: the pack icon {:?}", other.map(|icon| icon.len()))),
        }
        for icon in IconId::ALL {
            if let Some(svg) = theme.svg(*icon)
                && let Err(problem) = check_svg(&svg, SvgUse::Icon)
            {
                wrong.push(format!("{name}: {icon:?} {problem:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn every_icon_of_the_program_is_drawn_by_the_default_theme_through_the_cascade() {
    let shelf = ResourceShelf {
        items: builtin_themes()
            .expect("the built-in themes read")
            .into_iter()
            .map(|theme| shelved(theme, Conflict::None))
            .collect(),
        rejected: Vec::new(),
    };
    let cascade = IconCascade::new(&[]);
    let mut wrong = Vec::new();
    for icon in IconId::ALL {
        let resolved = resolve(&cascade, &shelf, *icon, &dark());
        if resolved.from != IconSource::Theme(id(DEFAULT_THEME)) {
            wrong.push(format!("{icon:?}: from {:?}", resolved.from));
        } else if let Err(problem) = check_svg(&resolved.svg, SvgUse::Icon) {
            wrong.push(format!("{icon:?}: painted, it is refused: {problem:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_format_description_lists_every_icon_of_the_program_and_no_other() {
    let documented: BTreeSet<&str> = format_readme()
        .lines()
        .filter_map(|line| line.trim().strip_prefix("| `"))
        .filter_map(|rest| rest.split_once('`').map(|parts| parts.0))
        .filter_map(|file| file.strip_suffix(".svg"))
        .collect();
    let drawn: BTreeSet<&str> = IconId::ALL.iter().map(|icon| icon.path()).collect();
    let extra: Vec<&&str> = documented.difference(&drawn).collect();
    let missing: Vec<&&str> = drawn.difference(&documented).collect();
    assert!(extra.is_empty(), "the description lists icons the program has not: {extra:?}");
    assert!(missing.is_empty(), "the description lacks icons of the program: {missing:?}");
}

#[test]
fn a_preview_is_taken_only_when_it_is_safe_and_within_its_size() {
    let artwork: &[u8] = br#"<svg viewBox="0 0 120 60"><rect width="120" height="60"/></svg>"#;
    let past = vec![b' '; usize::try_from(MAX_ENTRY_BYTES).unwrap() + 1];
    let with = |name: &str, data: &[u8]| {
        let mut files = theme_files("preview-validation", &[IconId::SketchLine]);
        files.insert(name.to_owned(), data.to_vec());
        IconTheme::from_files(&files).expect("the theme reads")
    };
    let rejected = |theme: &IconTheme, name: &str| theme.report().rejected.iter().any(|file| file.path == name);

    let good = with("preview.svg", artwork);
    assert_eq!(good.preview().map(|preview| preview.format), Some(PreviewFormat::Svg), "non-square artwork");
    assert!(!rejected(&good, "preview.svg"));

    let outside_svg = br#"<svg viewBox="0 0 120 60"><use href="https://example.test/a.svg#shape"/></svg>"#;
    let outside = with("preview.svg", outside_svg);
    assert!(outside.preview().is_none(), "a preview that refers outside was taken");
    assert!(rejected(&outside, "preview.svg"), "an unsafe preview was dropped without a word");

    for name in ["preview.svg", "preview.png"] {
        let big = with(name, &past);
        assert!(big.preview().is_none(), "{name}: a preview past its size was taken");
        let fault = big.report().rejected.iter().find(|file| file.path == name).map(|file| &file.fault);
        assert_eq!(fault, Some(&FileFault::TooBig), "{name}");
    }

    // On a person's shelf an oversized preview costs only the preview, not the theme.
    let root = fresh_folder("preview-shelf");
    let home = Home::under(root);
    let folder = themes_folder(&home).join("previewed");
    put(&folder, "manifest.ron", &manifest_text("previewed"));
    put(&folder, "icons/sketch/line.svg", LINE);
    std::fs::File::create(folder.join("preview.png")).unwrap().set_len(MAX_ENTRY_BYTES + 1).unwrap();
    let shelf = ResourceShelf::<IconTheme>::load(&home, &[]);
    assert!(shelf.rejected.is_empty(), "{:?}", shelf.rejected);
    let theme = &shelf.items.first().expect("the theme is on the shelf").item;
    assert!(theme.preview().is_none());
    assert!(rejected(theme, "preview.png"));

    // The packer reads the same folder as the shelf: the theme is packed, the preview refused in its report.
    let packaged = package(&folder, &IconManifest::new(named("previewed")).unwrap()).expect("the folder packs");
    assert!(packaged.report.rejected.iter().any(|file| file.path == "preview.png" && file.fault == FileFault::TooBig));
}

#[test]
fn a_person_s_folder_gives_its_themes_where_they_lie_and_names_every_one_that_did_not_read() {
    let root = fresh_folder("discover");
    let home = Home::under(root.clone());
    let folder = themes_folder(&home);
    put(&folder.join("theme_a"), "manifest.ron", &manifest_text("theme-a"));
    put(&folder.join("theme_a"), "icons/sketch/line.svg", LINE);
    put(&folder.join("special"), "manifest.ron", &manifest_text("custom-theme"));
    put(&folder.join("special"), "icons/sketch/line.svg", LINE);
    put(&folder.join("empty_theme"), "manifest.ron", &manifest_text("valid-pack"));
    std::fs::create_dir_all(folder.join("empty_theme/icons/sketch")).unwrap();
    put(&folder, "corrupted.qicons", b"not a zip archive at all");
    let source = root.join("source");
    put(&source, "icons/sketch/line.svg", LINE);
    let packaged = package(&source, &IconManifest::new(named("packaged")).unwrap()).unwrap();
    put(&folder, "packaged.qicons", &packaged.bytes);

    let shelf = ResourceShelf::<IconTheme>::load(&home, &[]);
    let source_of = |theme: &str| {
        shelf.items.iter().find(|shelved| shelved.item.manifest().id() == theme).map(|shelved| shelved.source.clone())
    };
    assert_eq!(source_of("theme-a"), Some(Source::User { path: folder.join("theme_a") }));
    assert_eq!(source_of("custom-theme"), Some(Source::User { path: folder.join("special") }), "a folder by any id");
    assert_eq!(source_of("packaged"), Some(Source::User { path: folder.join("packaged.qicons") }));
    let shelved_ids: Vec<&str> = shelf.items.iter().map(|shelved| shelved.item.manifest().id()).collect();
    // A theme of no icon is taken, every icon drawn by the themes below it.
    assert_eq!(source_of("valid-pack"), Some(Source::User { path: folder.join("empty_theme") }));
    assert_eq!(shelved_ids.len(), 4, "{shelved_ids:?}");

    let paths: BTreeSet<_> = shelf.rejected.iter().map(|rejected| rejected.path.clone()).collect();
    assert_eq!(paths, BTreeSet::from([folder.join("corrupted.qicons")]));
    // Only packing a folder of no icon is refused, with the packer's words.
    let empty = package(&folder.join("empty_theme"), &IconManifest::new(named("valid-pack")).unwrap());
    assert_eq!(empty.map(|_| ()).map_err(|refusal| refusal.phrase), Err(ThemeProblem::NoIcons.phrase()));

    let resolved = resolve(&IconCascade::new(&[id("theme-a")]), &shelf, IconId::SketchLine, &dark());
    assert_eq!(resolved.from, IconSource::Theme(id("theme-a")));
}

#[test]
fn two_themes_of_one_id_are_both_shelved_and_only_the_first_is_drawn() {
    let root = fresh_folder("duplicates");
    let home = Home::under(root);
    let folder = themes_folder(&home);
    let first: &[u8] = br#"<svg viewBox="0 0 24 24"><path d="M1 1"/></svg>"#;
    let second: &[u8] = br#"<svg viewBox="0 0 24 24"><path d="M2 2"/></svg>"#;
    put(&folder.join("a-first"), "manifest.ron", br#"(id: "dup-theme-test", name: "First Theme", version: "1.0.0")"#);
    put(&folder.join("a-first"), "icons/sketch/line.svg", first);
    put(&folder.join("b-second"), "manifest.ron", br#"(id: "dup-theme-test", name: "Second Theme", version: "2.0.0")"#);
    put(&folder.join("b-second"), "icons/sketch/line.svg", second);
    put(&folder.join("rogue-default"), "manifest.ron", br#"(id: "default", name: "Fake Default Theme")"#);
    put(&folder.join("rogue-default"), "icons/sketch/line.svg", second);

    let shelf = ResourceShelf::<IconTheme>::load(&home, &[default_built_in()]);
    let conflict_of = |name: &str| {
        let shelved = shelf.items.iter().find(|shelved| shelved.item.manifest().fields().name == name);
        shelved.map(|shelved| shelved.conflict.clone())
    };
    assert_eq!(conflict_of("First Theme"), Some(Conflict::None), "the first met is the one used");
    assert_eq!(
        conflict_of("Second Theme"),
        Some(Conflict::SameIdAsUser { other: folder.join("a-first") }),
        "both are shelved so the person sees the conflict"
    );
    assert_eq!(conflict_of("Fake Default Theme"), Some(Conflict::SameIdAsBuiltIn));

    let duplicated = resolve(&IconCascade::new(&[id("dup-theme-test")]), &shelf, IconId::SketchLine, &dark());
    assert_eq!(duplicated.from, IconSource::Theme(id("dup-theme-test")));
    assert_eq!(&*duplicated.svg, first, "the later theme of one id was drawn");
    let default = resolve(&IconCascade::new(&[]), &shelf, IconId::SketchLine, &dark());
    assert_ne!(&*default.svg, second, "a theme of the person's took the place of the default");
}

#[test]
fn the_leftovers_of_editors_are_not_read_into_a_theme() {
    let root = fresh_folder("leftovers");
    let kept = ["README.md", "icons/sketch/line.svg", "LICENSE..txt"];
    let leftovers = [
        ".line.svg.swp",
        "~notes.md",
        "README.md~",
        "stray_marker.tmp",
        "backup.bak",
        "line.svg.qymcad-999-0.tmp",
        "icons/sketch/line.svg.qymcad-1-0.tmp",
        "icons/sketch/.hidden.svg",
    ];
    for path in kept.iter().chain(&leftovers) {
        put(&root, path, LINE);
    }
    let read: BTreeSet<String> = read_folder(&root).expect("the folder reads").into_keys().collect();
    let want: BTreeSet<String> = kept.iter().map(|path| (*path).to_owned()).collect();
    assert_eq!(read, want, "a leftover was read, or a file of the theme was taken for one");
}

#[test]
fn reading_and_cleaning_a_folder_leave_its_temporary_files_where_they_lie() {
    let root = fresh_folder("temporary");
    put(&root, "manifest.ron", &manifest_text("test-tmp-cleanup"));
    put(
        &root,
        "icons/sketch/line.svg",
        br#"<svg viewBox="0 0 24 24"><metadata>inkscape junk</metadata><circle cx="12" cy="12" r="10"/></svg>"#,
    );
    put(&root, "icons/sketch/circle.svg", LINE);
    let pid = std::process::id();
    let other = if pid == 888 { 889 } else { 888 };
    let temporary = [
        format!("icons/sketch/line.svg.qymcad-{pid}-0.tmp"),
        format!("icon.svg.qymcad-{other}-0.tmp"),
        "icons/sketch/stray_marker.tmp".to_owned(),
    ];
    for path in &temporary {
        put(&root, path, b"residual data");
    }
    let before = every_file_under(&root);

    let theme = IconTheme::from_files(&read_folder(&root).unwrap()).unwrap();
    assert_eq!(theme.report().rejected.len(), 1, "the icon with metadata is rejected before cleaning");
    assert_eq!(every_file_under(&root), before, "reading the folder touched its files");

    let report = clean_folder(&root).expect("the folder is cleaned");
    assert_eq!(report.cleaned, ["icons/sketch/line.svg"]);
    assert_eq!(every_file_under(&root), before, "the cleaner removed a file or left one of its own");
    for path in &temporary {
        assert_eq!(std::fs::read(root.join(path)).unwrap(), b"residual data", "{path} was changed");
    }
}
