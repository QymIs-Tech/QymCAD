//! A theme packs, verifies and loads, and every limit of a package and of a manifest holds: a folder through a sealed
//! package and back with its pack icon, the report of what went in, where a theme on a shelf came from, the trailer
//! altered after packing, an archive without the trailer, a decompression bomb of zeros, of a comment and at the ratio
//! boundary, a path that climbs, a package past its size, and every field of a manifest at and past its limit.
//!
//! The trailer check of `qymcad-ui-state/src/icons/sha256.rs` (1) is held by
//! `tests/themes.rs::a_package_is_refused_for_what_is_wrong_with_it`.

use qymcad_home::{Home, Resource, ResourceBytes, ResourceShelf, Source};
use qymcad_icons::{
    ArchiveProblem, DEFAULT_THEME, FileFault, IconId, IconManifest, IconTheme, MAX_AUTHOR_CHARS, MAX_DESCRIPTION_CHARS,
    MAX_ID_CHARS, MAX_LICENSE_CHARS, MAX_NAME_CHARS, MAX_PACKAGE_BYTES, MAX_VERSION_CHARS, ManifestField,
    ManifestFields, ManifestProblem, SvgFault, ThemeProblem, ThemeText, Trailer, package, read_folder, trailer_of,
    unpack,
};
use qymcad_phrase::Said;
use zip::CompressionMethod;

use crate::generated::sealed;
use crate::kit::{RawEntry, default_built_in, fresh_folder, put, raw_zip, themes_folder};
use crate::themes::{Refused, named, one_translation, theme_files};

/// A good icon of the release's checks, without a namespace on its root.
const LINE: &[u8] = br#"<svg viewBox="0 0 64 64"><line x1="0" y1="0" x2="64" y2="64"/></svg>"#;
/// A good pack icon.
const PACK_ICON: &[u8] = br#"<svg viewBox="0 0 64 64"><circle cx="32" cy="32" r="20"/></svg>"#;
/// The stacked marks every free-text field of a manifest is checked with: three combining marks in a row.
const STACKED: &str = "T\u{0300}\u{0301}\u{0302}est";

/// A checked manifest of `id`.
fn manifest(id: &str) -> IconManifest {
    IconManifest::new(named(id)).expect("the manifest is good")
}

/// A theme folder at `root` with a manifest of `id` and one good icon.
fn a_folder(root: &std::path::Path, id: &str) {
    put(root, "manifest.ron", manifest(id).to_ron().expect("the manifest is written").as_bytes());
    put(root, "icons/sketch/line.svg", LINE);
}

#[test]
fn a_folder_packs_with_its_pack_icon_and_reads_back_from_the_package() {
    let root = fresh_folder("pack-and-read");
    a_folder(&root, "test-pack");
    put(&root, "icon.svg", PACK_ICON);
    let from_folder = IconTheme::from_files(&read_folder(&root).unwrap()).expect("the folder reads");
    assert_eq!(from_folder.pack_icon().as_deref(), Some(PACK_ICON));

    let packaged = package(&root, &manifest("test-pack")).expect("the folder packs");
    assert_eq!(packaged.report.included, [IconId::SketchLine]);
    assert!(packaged.report.rejected.is_empty(), "{:?}", packaged.report.rejected);
    assert!(packaged.report.extraneous.is_empty(), "{:?}", packaged.report.extraneous);
    assert_eq!(packaged.report.missing.len(), IconId::ALL.len() - 1);

    let back = IconTheme::read(ResourceBytes::File(packaged.bytes)).expect("the package reads");
    assert_eq!(back.manifest().id(), "test-pack");
    assert_eq!(back.coverage().present, 1);
    assert_eq!(back.pack_icon().as_deref(), Some(PACK_ICON), "the pack icon beside the manifest was not packed");
    assert_eq!(back.svg(IconId::SketchLine).as_deref(), Some(LINE));
    assert_eq!(back.svg(IconId::SketchCircle), None);
}

#[test]
fn a_package_holds_only_what_the_validator_took_and_reports_the_rest() {
    let root = fresh_folder("problematic");
    put(&root, "icons/sketch/line.svg", LINE);
    put(&root, "icons/sketch/circle.svg", br#"<svg viewBox="0 0 100 50"><circle cx="50" cy="25" r="20"/></svg>"#);
    put(&root, "icons/sketch/notes.txt", b"some notes");
    put(&root, "icons/sketch/unknown_extra_icon.svg", LINE);
    put(&root, "notes.md", b"pack notes");

    let packaged = package(&root, &manifest("validation-test-pack")).expect("the folder packs");
    let report = &packaged.report;
    assert_eq!(report.included, [IconId::SketchLine], "only the valid icon is included");
    assert_eq!(report.rejected.len(), 1, "{:?}", report.rejected);
    assert_eq!(report.rejected[0].path, "icons/sketch/circle.svg");
    assert!(
        matches!(&report.rejected[0].fault, FileFault::Svg(problem) if problem.fault == SvgFault::NotSquare),
        "{:?}",
        report.rejected[0].fault
    );
    assert_eq!(report.extraneous, ["icons/sketch/notes.txt", "icons/sketch/unknown_extra_icon.svg", "notes.md"]);

    let back = IconTheme::read(ResourceBytes::File(packaged.bytes)).expect("the package reads");
    assert_eq!(back.coverage().present, 1);
    assert!(back.svg(IconId::SketchLine).is_some());
    assert!(back.svg(IconId::SketchCircle).is_none(), "a rejected icon went into the package");
}

#[test]
fn a_theme_on_the_shelf_is_told_built_in_folder_or_sealed_package_by_where_it_lies() {
    let root = fresh_folder("sources");
    let home = Home::under(root.clone());
    let folder = themes_folder(&home);
    let theme_folder = folder.join("folder-theme");
    a_folder(&theme_folder, "folder-theme");
    let packaged = package(&theme_folder, &manifest("packaged-theme")).expect("the folder packs");
    assert_eq!(trailer_of(&packaged.bytes), Trailer::Intact, "a package is sealed by its checksum");
    std::fs::write(folder.join("packaged.qicons"), &packaged.bytes).unwrap();

    let shelf = ResourceShelf::<IconTheme>::load(&home, &[default_built_in()]);
    assert!(shelf.rejected.is_empty(), "{:?}", shelf.rejected);
    let source_of = |id: &str| {
        shelf.items.iter().find(|shelved| shelved.item.manifest().id() == id).map(|shelved| shelved.source.clone())
    };
    assert_eq!(source_of(DEFAULT_THEME), Some(Source::BuiltIn));
    assert_eq!(source_of("folder-theme"), Some(Source::User { path: theme_folder }), "a folder is a folder");
    assert_eq!(source_of("packaged-theme"), Some(Source::User { path: folder.join("packaged.qicons") }));
}

#[test]
fn a_package_altered_after_packing_is_refused_and_a_theme_read_before_keeps_its_icons() {
    let theme = IconTheme::from_files(&theme_files("tamper-test", &[IconId::SketchLine])).unwrap();
    let bytes = theme.package().unwrap();
    let read = IconTheme::read(ResourceBytes::File(bytes.clone())).expect("the package reads cleanly");
    assert_eq!(trailer_of(&bytes), Trailer::Intact);

    // The first byte of the digest: the archive stays a valid ZIP, only the seal says it was touched.
    let mut altered = bytes.clone();
    let digest_at = altered.len() - 40;
    altered[digest_at] ^= 0xff;
    assert_eq!(trailer_of(&altered), Trailer::Altered);
    assert_eq!(unpack(&altered), Err(ArchiveProblem::NotSealed));
    assert!(IconTheme::read(ResourceBytes::File(altered.clone())).is_err(), "an altered package was read");
    assert_eq!(read.svg(IconId::SketchLine), theme.svg(IconId::SketchLine), "a theme read before lost its icon");

    let root = fresh_folder("altered");
    let home = Home::under(root);
    std::fs::create_dir_all(themes_folder(&home)).unwrap();
    std::fs::write(themes_folder(&home).join("changed.qicons"), &altered).unwrap();
    let shelf = ResourceShelf::<IconTheme>::load(&home, &[]);
    assert!(shelf.items.is_empty(), "an altered package went on the shelf");
    assert_eq!(shelf.rejected.len(), 1);
    assert_eq!(shelf.rejected[0].why, ThemeProblem::Archive(ArchiveProblem::NotSealed).phrase());
}

#[test]
fn an_archive_without_the_trailer_is_refused_before_its_zip_is_read() {
    let svg = br#"<svg viewBox="0 0 32 32"><circle cx="16" cy="16" r="10"/></svg>"#;
    let deflated = CompressionMethod::Deflated;
    let no_manifest = raw_zip(&[RawEntry { path: "icons/sketch/circle.svg", data: svg, method: deflated }]);
    let with_manifest = raw_zip(&[
        RawEntry { path: "manifest.ron", data: br#"(id: "manual-pack", name: "Manual Pack")"#, method: deflated },
        RawEntry { path: "icons/sketch/circle.svg", data: svg, method: deflated },
    ]);
    for bytes in [&no_manifest, &with_manifest] {
        assert_eq!(trailer_of(bytes), Trailer::Absent);
        assert_eq!(unpack(bytes), Err(ArchiveProblem::NotSealed), "a plain ZIP was taken for a package");
    }

    let root = fresh_folder("plain-zip");
    let home = Home::under(root);
    let folder = themes_folder(&home);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("renamed-zip.qicons"), &with_manifest).unwrap();
    let sealed_good = IconTheme::from_files(&theme_files("zip-named", &[IconId::SketchLine])).unwrap().package();
    std::fs::write(folder.join("my-cool-pack.zip"), sealed_good.unwrap()).unwrap();
    let shelf = ResourceShelf::<IconTheme>::load(&home, &[]);
    assert!(shelf.items.is_empty(), "a renamed ZIP or a file of another extension went on the shelf");
    let why = |name: &str| {
        shelf.rejected.iter().find(|rejected| rejected.path == folder.join(name)).map(|rejected| rejected.why.clone())
    };
    assert_eq!(shelf.rejected.len(), 2, "{:?}", shelf.rejected);
    assert_eq!(why("renamed-zip.qicons"), Some(ThemeProblem::Archive(ArchiveProblem::NotSealed).phrase()));
    // A sealed theme under `.zip` is refused with the extension it wants, not passed over in silence.
    let zipped = why("my-cool-pack.zip");
    assert_eq!(zipped.as_ref().map(|why| why.key.text()), Some("home-wrong-extension"), "{zipped:?}");
}

#[test]
fn a_file_that_inflates_past_the_ratio_is_refused_as_a_bomb_wherever_it_comes_from() {
    // 500 KiB of zeros deflates to about 500 bytes: 1000:1 against the 250:1 a file may inflate.
    let zeros = vec![0u8; 500 * 1024];
    let deflated = CompressionMethod::Deflated;
    let bomb = sealed(raw_zip(&[RawEntry { path: "icons/sketch/line.svg", data: &zeros, method: deflated }]));
    assert_eq!(unpack(&bomb), Err(ArchiveProblem::Bomb { path: "icons/sketch/line.svg".to_owned() }));

    // An icon the checker passes, 120 KiB of one letter in a comment: the packager refuses to write it.
    let root = fresh_folder("bomb-pack");
    let mut comment = b"<svg viewBox=\"0 0 24 24\"><!--".to_vec();
    comment.extend(std::iter::repeat_n(b'A', 120 * 1024));
    comment.extend_from_slice(b"--><path d=\"M0 0h24v24z\"/></svg>");
    put(&root, "icons/sketch/line.svg", &comment);
    let refused = package(&root, &manifest("bomb-pack")).expect_err("a package that inflates 250:1 was made");
    let said = ThemeProblem::Archive(ArchiveProblem::Bomb { path: "icons/sketch/line.svg".to_owned() });
    assert_eq!(refused.phrase, said.phrase());

    // The directory says 75 001 bytes packed into 300: 250.003:1, past the ratio by less than one in an integer
    // division; the reader must not truncate it to 250.
    let mut archive =
        raw_zip(&[RawEntry { path: "icon.svg", data: b"<svg></svg>", method: CompressionMethod::Stored }]);
    let header = archive.windows(4).position(|window| window == b"PK\x01\x02".as_slice()).expect("a central header");
    archive[header + 20..header + 24].copy_from_slice(&300u32.to_le_bytes());
    archive[header + 24..header + 28].copy_from_slice(&75_001u32.to_le_bytes());
    assert_eq!(unpack(&sealed(archive)), Err(ArchiveProblem::Bomb { path: "icon.svg".to_owned() }));
}

#[test]
fn a_path_that_climbs_out_of_the_theme_is_refused_in_a_sealed_package() {
    let stored = CompressionMethod::Stored;
    let slip = sealed(raw_zip(&[RawEntry { path: "../../etc/passwd", data: b"malicious", method: stored }]));
    assert_eq!(unpack(&slip), Err(ArchiveProblem::UnsafePath { path: "../../etc/passwd".to_owned() }));
}

#[test]
fn a_package_past_the_largest_is_refused_without_being_read() {
    let size = usize::try_from(MAX_PACKAGE_BYTES).unwrap() + 1024 * 1024;
    assert_eq!(unpack(&vec![0u8; size]), Err(ArchiveProblem::TooBig));

    // A sparse file of 17 MiB on the shelf: refused by its size before a byte of it is read.
    let root = fresh_folder("oversized");
    let home = Home::under(root);
    std::fs::create_dir_all(themes_folder(&home)).unwrap();
    let path = themes_folder(&home).join("oversized.qicons");
    std::fs::File::create(&path).unwrap().set_len(17 * 1024 * 1024).unwrap();
    let shelf = ResourceShelf::<IconTheme>::load(&home, &[]);
    assert!(shelf.items.is_empty());
    assert_eq!(shelf.rejected.len(), 1, "{:?}", shelf.rejected);
    assert_eq!(shelf.rejected[0].path, path);
}

#[test]
fn a_theme_read_from_a_package_keeps_its_icons_when_the_file_is_gone() {
    let root = fresh_folder("in-memory");
    let home = Home::under(root.clone());
    let source = root.join("source");
    a_folder(&source, "archive-mem-pack");
    put(&source, "icon.svg", PACK_ICON);
    let packaged = package(&source, &manifest("archive-mem-pack")).unwrap();
    let path = themes_folder(&home).join("archive-mem-pack.qicons");
    std::fs::create_dir_all(themes_folder(&home)).unwrap();
    std::fs::write(&path, &packaged.bytes).unwrap();

    let shelf = ResourceShelf::<IconTheme>::load(&home, &[]);
    std::fs::remove_file(&path).unwrap();
    let theme = &shelf.items.first().expect("the package is on the shelf").item;
    assert_eq!(theme.svg(IconId::SketchLine).as_deref(), Some(LINE), "the icon was read from the gone file");
    assert_eq!(theme.pack_icon().as_deref(), Some(PACK_ICON));
}

#[test]
fn an_icon_that_is_no_svg_is_rejected_at_reading_and_not_counted_as_drawn() {
    let mut files = theme_files("lightweight-presence", &[IconId::SketchCircle]);
    files.insert(IconId::SketchLine.file(), b"not an svg".to_vec());
    let theme = IconTheme::from_files(&files).unwrap();
    assert_eq!(theme.svg(IconId::SketchLine), None);
    assert_eq!(theme.coverage().present, 1, "the invalid file was counted as drawn");
    assert!(theme.report().rejected.iter().any(|rejected| rejected.path == IconId::SketchLine.file()));
}

#[test]
fn a_folder_whose_manifest_is_past_a_limit_is_refused_with_that_field() {
    let root = fresh_folder("long-description");
    let home = Home::under(root);
    let theme_folder = themes_folder(&home).join("pack");
    let long = "x".repeat(MAX_DESCRIPTION_CHARS + 10);
    let text = format!("(id: \"valid-theme\", name: \"Valid Theme\", description: \"{long}\")");
    put(&theme_folder, "manifest.ron", text.as_bytes());
    put(&theme_folder, "icons/sketch/line.svg", LINE);

    let past = too_long(ManifestField::Description, None, MAX_DESCRIPTION_CHARS);
    let read = IconTheme::from_files(&read_folder(&theme_folder).unwrap());
    assert_eq!(read, Err(ThemeProblem::Manifest(past.clone())));
    let shelf = ResourceShelf::<IconTheme>::load(&home, &[]);
    assert_eq!(shelf.rejected.len(), 1, "{:?}", shelf.rejected);
    assert_eq!(shelf.rejected[0].path, theme_folder);
    assert_eq!(shelf.rejected[0].why, past.phrase());
}

/// The fields of the release's manifest checks before one of them is spoiled.
fn base() -> ManifestFields {
    ManifestFields {
        name: "Theme".to_owned(),
        version: "1.0".to_owned(),
        author: "Author".to_owned(),
        license: "MIT".to_owned(),
        description: "Desc".to_owned(),
        ..named("valid-id")
    }
}

/// The base fields with one translation into German.
fn german(text: ThemeText) -> ManifestFields {
    ManifestFields { translations: one_translation("de", text), ..base() }
}

/// The German text of the release's translation checks before one of its fields is spoiled.
fn plain_text() -> ThemeText {
    ThemeText { name: "Name".to_owned(), description: "Desc".to_owned() }
}

/// A problem of a field past its length.
fn too_long(field: ManifestField, locale: Option<&str>, limit: usize) -> ManifestProblem {
    ManifestProblem::TooLong { field, locale: locale.map(str::to_owned), limit }
}

/// A problem of a field with stacked marks.
fn stacked(field: ManifestField, locale: Option<&str>) -> ManifestProblem {
    ManifestProblem::StackedMarks { field, locale: locale.map(str::to_owned) }
}

#[expect(clippy::too_many_lines, reason = "one table: a row per case of the release's manifest checks")]
fn refused_rows() -> Vec<Refused> {
    let id = |text: &str| ManifestFields { id: text.to_owned(), ..base() };
    let with = |edit: fn(&mut ManifestFields)| {
        let mut fields = base();
        edit(&mut fields);
        fields
    };
    let control = |locale: Option<&str>| ManifestProblem::ControlCharacters {
        field: ManifestField::Name,
        locale: locale.map(str::to_owned),
    };
    vec![
        Refused { why: "an empty id", fields: id(""), want: ManifestProblem::Empty { field: ManifestField::Id } },
        Refused {
            why: "an id past its length",
            fields: id(&"a".repeat(MAX_ID_CHARS + 1)),
            want: too_long(ManifestField::Id, None, MAX_ID_CHARS),
        },
        Refused { why: "upper case", fields: id("Upper-Case"), want: ManifestProblem::IdCharacters },
        Refused { why: "spaces", fields: id("has spaces"), want: ManifestProblem::IdCharacters },
        Refused { why: "a climb", fields: id("../traversal"), want: ManifestProblem::IdCharacters },
        Refused { why: "a leading dash", fields: id("-starts-with-hyphen"), want: ManifestProblem::IdCharacters },
        Refused { why: "a trailing dash", fields: id("ends-with-hyphen-"), want: ManifestProblem::IdCharacters },
        Refused { why: "a leading underscore", fields: id("_underscore_start"), want: ManifestProblem::IdCharacters },
        Refused {
            why: "an empty name",
            fields: with(|fields| fields.name = String::new()),
            want: ManifestProblem::Empty { field: ManifestField::Name },
        },
        Refused {
            why: "a blank name",
            fields: with(|fields| "   ".clone_into(&mut fields.name)),
            want: ManifestProblem::Empty { field: ManifestField::Name },
        },
        Refused {
            why: "a name past its length",
            fields: with(|fields| fields.name = "a".repeat(MAX_NAME_CHARS + 1)),
            want: too_long(ManifestField::Name, None, MAX_NAME_CHARS),
        },
        Refused {
            why: "a name of ten repeats, the packager's case",
            fields: with(|fields| fields.name = "Oversized Theme Name ".repeat(10)),
            want: too_long(ManifestField::Name, None, MAX_NAME_CHARS),
        },
        Refused {
            why: "a name of two lines",
            fields: with(|fields| "First Line\nSecond Line".clone_into(&mut fields.name)),
            want: control(None),
        },
        Refused {
            why: "a version past its length",
            fields: with(|fields| fields.version = "v".repeat(MAX_VERSION_CHARS + 1)),
            want: too_long(ManifestField::Version, None, MAX_VERSION_CHARS),
        },
        Refused {
            why: "an author past its length",
            fields: with(|fields| fields.author = "a".repeat(MAX_AUTHOR_CHARS + 1)),
            want: too_long(ManifestField::Author, None, MAX_AUTHOR_CHARS),
        },
        Refused {
            why: "a licence past its length",
            fields: with(|fields| fields.license = "l".repeat(MAX_LICENSE_CHARS + 1)),
            want: too_long(ManifestField::License, None, MAX_LICENSE_CHARS),
        },
        Refused {
            why: "a description past its length",
            fields: with(|fields| fields.description = "d".repeat(MAX_DESCRIPTION_CHARS + 1)),
            want: too_long(ManifestField::Description, None, MAX_DESCRIPTION_CHARS),
        },
        Refused {
            why: "a language tag past its length",
            fields: ManifestFields { translations: one_translation("too_long_locale_tag", plain_text()), ..base() },
            want: ManifestProblem::BadLocale { tag: "too_long_locale_tag".to_owned() },
        },
        Refused {
            why: "a language tag that is none",
            fields: ManifestFields { translations: one_translation("bad-lang!#", plain_text()), ..base() },
            want: ManifestProblem::BadLocale { tag: "bad-lang!#".to_owned() },
        },
        Refused {
            why: "a translated name past its length",
            fields: german(ThemeText { name: "n".repeat(MAX_NAME_CHARS + 1), ..plain_text() }),
            want: too_long(ManifestField::Name, Some("de"), MAX_NAME_CHARS),
        },
        Refused {
            why: "a translated name of two lines",
            fields: german(ThemeText { name: "Line1\nLine2".to_owned(), ..plain_text() }),
            want: control(Some("de")),
        },
        Refused {
            why: "a translated description past its length",
            fields: german(ThemeText { description: "d".repeat(MAX_DESCRIPTION_CHARS + 1), ..plain_text() }),
            want: too_long(ManifestField::Description, Some("de"), MAX_DESCRIPTION_CHARS),
        },
        Refused {
            why: "stacked marks in the name",
            fields: with(|fields| STACKED.clone_into(&mut fields.name)),
            want: stacked(ManifestField::Name, None),
        },
        Refused {
            why: "stacked marks in the version",
            fields: with(|fields| STACKED.clone_into(&mut fields.version)),
            want: stacked(ManifestField::Version, None),
        },
        Refused {
            why: "stacked marks in the author",
            fields: with(|fields| STACKED.clone_into(&mut fields.author)),
            want: stacked(ManifestField::Author, None),
        },
        Refused {
            why: "stacked marks in the licence",
            fields: with(|fields| STACKED.clone_into(&mut fields.license)),
            want: stacked(ManifestField::License, None),
        },
        Refused {
            why: "stacked marks in the description",
            fields: with(|fields| STACKED.clone_into(&mut fields.description)),
            want: stacked(ManifestField::Description, None),
        },
        Refused {
            why: "stacked marks in a translated name",
            fields: german(ThemeText { name: STACKED.to_owned(), description: "Beschreibung".to_owned() }),
            want: stacked(ManifestField::Name, Some("de")),
        },
        Refused {
            why: "stacked marks in a translated description",
            fields: german(ThemeText { description: STACKED.to_owned(), ..plain_text() }),
            want: stacked(ManifestField::Description, Some("de")),
        },
    ]
}

#[test]
fn every_manifest_field_past_its_rule_is_refused_with_its_field_and_language() {
    let mut wrong = Vec::new();
    for row in refused_rows() {
        let got = IconManifest::new(row.fields).err();
        if got.as_ref() != Some(&row.want) {
            wrong.push(format!("{}: {got:?}, wanted {:?}", row.why, row.want));
        }
    }
    let valid = ManifestFields {
        id: "valid-theme-123".to_owned(),
        name: "Valid Theme Name".to_owned(),
        version: "1.0.0".to_owned(),
        author: "Author Person".to_owned(),
        license: "MIT".to_owned(),
        description: "A valid short description of this theme.".to_owned(),
        translations: one_translation(
            "de",
            ThemeText { name: "Deutsches Thema".to_owned(), description: "Kurze Beschreibung".to_owned() },
        ),
    };
    if let Err(problem) = IconManifest::new(valid) {
        wrong.push(format!("a valid manifest with a translation: {problem:?}"));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A text put into the name of a manifest and whether it stacks marks.
struct Marks {
    why: &'static str,
    want: Option<ManifestProblem>,
    text: &'static str,
}

#[test]
fn natural_text_is_taken_and_stacked_marks_are_refused() {
    let refused = || Some(stacked(ManifestField::Name, None));
    let rows = [
        Marks { why: "plain Latin", text: "QymCAD Default Theme", want: None },
        Marks {
            why: "Ukrainian",
            text: "\u{0421}\u{0442}\u{0430}\u{043d}\u{0434}\u{0430}\u{0440}\u{0442}\u{043d}\u{0456} \u{0456}\u{043a}\u{043e}\u{043d}\u{043a}\u{0438}",
            want: None,
        },
        Marks { why: "a precomposed accent", text: "Caf\u{00E9} au lait", want: None },
        Marks { why: "a decomposed accent", text: "Cafe\u{0301}", want: None },
        Marks { why: "Vietnamese", text: "Ti\u{1EBF}ng Vi\u{1EC7}t", want: None },
        Marks {
            why: "stacked over every letter",
            text: "H\u{0338}\u{030C}\u{0320}e\u{0337}\u{035D}\u{035A}l\u{0338}\u{034C}\u{0345}l\u{0337}\u{0306}\u{035A}o\u{0334}\u{0343}\u{0359}",
            want: refused(),
        },
        Marks {
            why: "stacked capitals",
            text: "Z\u{0335}\u{0352}\u{0330}A\u{0338}\u{034A}\u{031C}L\u{0334}\u{035D}\u{0347}G\u{0338}\u{0340}\u{034E}O\u{0337}\u{0360}\u{0359}",
            want: refused(),
        },
        Marks { why: "three marks in a row", text: STACKED, want: refused() },
        Marks { why: "a mark first", text: "\u{0300}LeadingMark", want: refused() },
        Marks {
            why: "a mark over every letter",
            text: "Z\u{0337}a\u{0337}l\u{0337}g\u{0337}o\u{0337}",
            want: refused(),
        },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let got = IconManifest::new(ManifestFields { name: row.text.to_owned(), ..base() }).err();
        if got != row.want {
            wrong.push(format!("{}: {got:?}", row.why));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
