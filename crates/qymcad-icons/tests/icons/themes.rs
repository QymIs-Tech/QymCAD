//! Themes end to end: every built-in theme admitted by the one validator, a package that reads back as the theme it
//! was made from, packages refused for what is wrong with them, manifests by table, and the cascade and token painting
//! over a shelf of memory themes.

use std::collections::BTreeMap;

use qymcad_home::{Conflict, Resource, ResourceBytes, ResourceId, ResourceShelf, Shelved, Source};
use qymcad_icons::{
    ArchiveProblem, DEFAULT_THEME, IconCascade, IconCategory, IconId, IconManifest, IconSource, IconTheme,
    ManifestField, ManifestFields, ManifestProblem, Readme, ThemeProblem, ThemeText, Trailer, builtin_sources,
    builtin_themes, pack, paint_tokens, resolve, trailer_of, unpack,
};
use qymcad_scheme::{Role, dark, light};

fn icon(fill: &str) -> Vec<u8> {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path fill="{fill}"/></svg>"#).into_bytes()
}

pub(crate) fn manifest_text(id: &str) -> Vec<u8> {
    format!("(id: \"{id}\", name: \"{id}\")").into_bytes()
}

pub(crate) fn theme_files(id: &str, icons: &[IconId]) -> BTreeMap<String, Vec<u8>> {
    theme_drawn(id, icons, &icon("var(--icon-accent, #123456)"))
}

/// The files of a theme of `id` drawing each of `icons` with `svg`.
pub(crate) fn theme_drawn(id: &str, icons: &[IconId], svg: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    files.insert("manifest.ron".to_owned(), manifest_text(id));
    for icon_id in icons {
        files.insert(icon_id.file(), svg.to_vec());
    }
    files
}

#[test]
fn every_icon_has_one_path_that_reads_back_and_a_category() {
    let mut paths = std::collections::BTreeSet::new();
    for id in IconId::ALL {
        assert!(paths.insert(id.path()), "{id:?}: the path is used twice");
        assert_eq!(IconId::from_path(id.path()), Some(*id));
        assert_eq!(IconId::from_path(&format!("{}.svg", id.path())), Some(*id));
        let folder = id.path().split('/').next().unwrap();
        assert_eq!(id.category().folder(), folder, "{id:?}: the category is not the folder");
    }
    assert_eq!(IconId::from_path("sketch/circle_3pt"), None, "a file no tool draws was taken for an icon");
    assert_eq!(IconCategory::ALL.len(), 5);
}

#[test]
fn every_built_in_theme_is_admitted_and_the_default_draws_every_icon() {
    let themes = builtin_themes().expect("a built-in theme was refused");
    assert_eq!(themes.len(), builtin_sources().len());
    assert_eq!(themes[0].manifest().id(), DEFAULT_THEME, "the default theme is not first");
    assert!(themes[0].report().missing.is_empty(), "the default lacks {:?}", themes[0].report().missing);
    for theme in &themes {
        assert!(theme.report().rejected.is_empty(), "{}: {:?}", theme.manifest().id(), theme.report().rejected);
        assert!(theme.pack_icon().is_some(), "{}: no pack icon", theme.manifest().id());
        assert!(matches!(theme.readme_in("ru"), Readme::File(_)), "{}: no Russian README", theme.manifest().id());
    }
    let flat = themes.iter().find(|theme| theme.manifest().id() == "flat").expect("the flat theme");
    assert_eq!(flat.report().extraneous, ["icons/sketch/circle_3pt.svg"], "an extra file vanished in silence");
    for source in builtin_sources() {
        assert!(IconTheme::read(source.bytes).is_ok(), "{}: the shelf would refuse it", source.folder);
    }
}

#[test]
fn a_package_reads_back_as_the_theme_it_was_made_from() {
    let theme = IconTheme::from_files(&theme_files("mine", &[IconId::SketchLine, IconId::PartFillet])).unwrap();
    let bytes = theme.package().unwrap();
    assert_eq!(trailer_of(&bytes), Trailer::Intact);
    let back = IconTheme::read(ResourceBytes::File(bytes.clone())).expect("the package reads back");
    assert_eq!(back, theme);
    assert_eq!(pack(&unpack(&bytes).unwrap()).unwrap(), bytes, "one theme packed to two different packages");
}

#[test]
fn a_package_is_refused_for_what_is_wrong_with_it() {
    let good = pack(&theme_files("mine", &[IconId::SketchLine])).unwrap();
    let mut altered = good.clone();
    altered[10] ^= 0xff;
    assert_eq!(trailer_of(&altered), Trailer::Altered);
    assert_eq!(unpack(&altered), Err(ArchiveProblem::NotSealed));
    let unsealed = good[..good.len() - 40].to_vec();
    assert_eq!(trailer_of(&unsealed), Trailer::Absent);
    assert_eq!(unpack(&unsealed), Err(ArchiveProblem::NotSealed));

    let mut climbing = theme_files("mine", &[IconId::SketchLine]);
    climbing.insert("../outside.svg".to_owned(), icon("#000"));
    assert!(matches!(pack(&climbing), Err(ArchiveProblem::UnsafePath { .. })), "a path out of the theme was packed");

    let mut bomb = theme_files("mine", &[IconId::SketchLine]);
    bomb.insert("README.md".to_owned(), vec![b'a'; 1_500_000]);
    assert!(matches!(pack(&bomb), Err(ArchiveProblem::Bomb { .. })), "a file that inflates 1000:1 was taken");

    let mut dotted = theme_files("mine", &[IconId::SketchLine]);
    dotted.insert("LICENSE..txt".to_owned(), b"ok".to_vec());
    assert!(pack(&dotted).is_ok(), "two dots inside a name are no climb");

    let no_icons = theme_files("mine", &[]);
    assert!(IconTheme::from_files(&no_icons).is_ok(), "a theme of no icon is refused");
    assert_eq!(IconTheme::from_files(&BTreeMap::new()), Err(ThemeProblem::NoManifest));
}

/// Manifest fields and the problem they must be refused with.
pub(crate) struct Refused {
    pub(crate) why: &'static str,
    pub(crate) fields: ManifestFields,
    pub(crate) want: ManifestProblem,
}

pub(crate) fn one_translation(tag: &str, text: ThemeText) -> BTreeMap<String, ThemeText> {
    let mut translations = BTreeMap::new();
    translations.insert(tag.to_owned(), text);
    translations
}

pub(crate) fn named(id: &str) -> ManifestFields {
    ManifestFields { id: id.to_owned(), name: "A theme".to_owned(), ..ManifestFields::default() }
}

#[test]
fn every_wrong_manifest_is_refused_with_its_problem() {
    let rows = [
        Refused { why: "no id", fields: named(""), want: ManifestProblem::Empty { field: ManifestField::Id } },
        Refused { why: "upper case", fields: named("Mine"), want: ManifestProblem::IdCharacters },
        Refused { why: "a climb", fields: named("../x"), want: ManifestProblem::IdCharacters },
        Refused { why: "a dash at the end", fields: named("mine-"), want: ManifestProblem::IdCharacters },
        Refused {
            why: "a long id",
            fields: named(&"a".repeat(65)),
            want: ManifestProblem::TooLong { field: ManifestField::Id, locale: None, limit: 64 },
        },
        Refused {
            why: "no name",
            fields: ManifestFields { name: " ".to_owned(), ..named("mine") },
            want: ManifestProblem::Empty { field: ManifestField::Name },
        },
        Refused {
            why: "a two-line name",
            fields: ManifestFields { name: "a\nb".to_owned(), ..named("mine") },
            want: ManifestProblem::ControlCharacters { field: ManifestField::Name, locale: None },
        },
        Refused {
            why: "stacked marks",
            fields: ManifestFields { author: "a\u{0301}\u{0301}\u{0301}".to_owned(), ..named("mine") },
            want: ManifestProblem::StackedMarks { field: ManifestField::Author, locale: None },
        },
        Refused {
            why: "a bad locale",
            fields: ManifestFields {
                translations: one_translation("not a tag", ThemeText::default()),
                ..named("mine")
            },
            want: ManifestProblem::BadLocale { tag: "not a tag".to_owned() },
        },
    ];
    for row in rows {
        assert_eq!(IconManifest::new(row.fields), Err(row.want), "{}", row.why);
    }
    let multiline = ManifestFields { description: "line one\nline two".to_owned(), ..named("mine") };
    assert!(IconManifest::new(multiline).is_ok(), "a description may have lines");
}

#[test]
fn a_manifest_names_itself_by_the_language_fallback_chain() {
    let manifest = IconManifest::new(ManifestFields {
        translations: one_translation("ru", ThemeText { name: "Своя".to_owned(), description: String::new() }),
        ..named("mine")
    })
    .unwrap();
    assert_eq!(manifest.name_in("ru"), "Своя");
    assert_eq!(manifest.name_in("ru-RU"), "Своя", "the primary language was not tried");
    assert_eq!(manifest.name_in("kk"), "A theme");
    let back = IconManifest::parse(&manifest.to_ron().unwrap()).unwrap();
    assert_eq!(back, manifest);
}

pub(crate) fn shelved(theme: IconTheme, conflict: Conflict) -> Shelved<IconTheme> {
    Shelved { item: theme, source: Source::BuiltIn, conflict }
}

#[test]
fn the_cascade_gives_the_first_theme_that_draws_and_skips_a_conflict() {
    let default = IconTheme::from_files(&theme_files(DEFAULT_THEME, IconId::ALL)).unwrap();
    let mine = IconTheme::from_files(&theme_files("mine", &[IconId::SketchLine])).unwrap();
    let rival = IconTheme::from_files(&theme_files("rival", &[IconId::SketchLine, IconId::PartBox])).unwrap();
    let shelf = ResourceShelf {
        items: vec![
            shelved(mine, Conflict::None),
            shelved(rival, Conflict::SameIdAsBuiltIn),
            shelved(default, Conflict::None),
        ],
        rejected: Vec::new(),
    };
    let id = |text: &str| ResourceId::new(text).unwrap();
    let cascade = IconCascade::new(&[id("rival"), id("mine"), id(DEFAULT_THEME), id("mine")]);
    assert_eq!(
        cascade.themes(),
        [id("rival"), id("mine"), id(DEFAULT_THEME)],
        "the default must close the cascade once"
    );
    assert_eq!(resolve(&cascade, &shelf, IconId::SketchLine, &dark()).from, IconSource::Theme(id("mine")));
    assert_eq!(resolve(&cascade, &shelf, IconId::PartBox, &dark()).from, IconSource::Theme(id(DEFAULT_THEME)));
    let empty = ResourceShelf { items: Vec::new(), rejected: Vec::new() };
    assert_eq!(resolve(&cascade, &empty, IconId::PartBox, &dark()).from, IconSource::Fallback);
}

/// An SVG fragment and what painting must make of it in the light scheme.
struct Paint {
    before: &'static str,
    after: String,
}

#[test]
fn tokens_and_current_colour_are_painted_only_where_they_are_colours() {
    let palette = light();
    let hex = |role: Role| {
        let colour = palette.colour(role);
        format!("#{:02X}{:02X}{:02X}", colour.r, colour.g, colour.b)
    };
    let rows = [
        Paint { before: r#"fill="var(--icon-accent, #000)""#, after: format!(r#"fill="{}""#, hex(Role::IconAccent)) },
        Paint { before: r#"fill="var(--icon-magic, #ABCDEF)""#, after: r##"fill="#ABCDEF""##.to_owned() },
        Paint {
            before: r#"fill="var(--icon-magic, var(--icon-stroke, #000))""#,
            after: format!(r#"fill="{}""#, hex(Role::IconStroke)),
        },
        Paint { before: r#"stroke="currentColor""#, after: format!(r#"stroke="{}""#, hex(Role::IconStroke)) },
        Paint { before: "style=\"fill: currentColor;\"", after: format!("style=\"fill: {};\"", hex(Role::IconStroke)) },
        Paint { before: r#"id="currentColor""#, after: r#"id="currentColor""#.to_owned() },
        Paint { before: r#"class="no-currentColorful""#, after: r#"class="no-currentColorful""#.to_owned() },
    ];
    for row in rows {
        let painted = String::from_utf8(paint_tokens(row.before.as_bytes(), &palette)).unwrap();
        assert_eq!(painted, row.after, "{}", row.before);
    }
}

#[test]
fn a_folder_is_cleaned_and_packaged_through_the_same_rules() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("qymcad-checks")
        .join(format!("icons-folder-{}", std::process::id()));
    let _fresh = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("icons/sketch")).unwrap();
    let junk = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" inkscape:version="1"><path/></svg>"#;
    std::fs::write(root.join("icons/sketch/line.svg"), junk).unwrap();
    std::fs::write(root.join("notes.txt"), "mine").unwrap();
    std::fs::write(root.join(".line.svg.swp"), "editor").unwrap();

    let cleaned = qymcad_icons::clean_folder(&root).unwrap();
    assert_eq!(cleaned.cleaned, ["icons/sketch/line.svg"]);
    assert!(cleaned.failed.is_empty(), "a folder of writable files cleans without a failure");
    let after = std::fs::read(root.join("icons/sketch/line.svg")).unwrap();
    assert!(qymcad_icons::check_svg(&after, qymcad_icons::SvgUse::Icon).is_ok(), "the cleaned file is still refused");

    let manifest = IconManifest::new(named("mine")).unwrap();
    let packaged = qymcad_icons::package(&root, &manifest).unwrap();
    assert_eq!(packaged.report.extraneous, ["notes.txt"], "the leftover of an editor was packaged or reported");
    let back = IconTheme::read(ResourceBytes::File(packaged.bytes)).unwrap();
    assert_eq!(back.manifest(), &manifest, "the typed manifest did not go into the package");
    assert!(back.svg(IconId::SketchLine).is_some());
}
