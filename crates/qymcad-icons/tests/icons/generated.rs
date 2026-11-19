//! The readers of what a person brings, over generated inputs: SVGs put together from good and forbidden pieces and
//! raw bytes, packages altered at any byte, sealed archives of any bytes, file maps with names that climb or stay,
//! manifests of any text, and cascades over shelves with themes removed, switched off and in conflict. Each reader
//! answers or refuses and never panics; the cleaner is a fixed point the checker passes; a package reads back as the
//! files it was made from; the cascade gives each icon from the first theme that is on the shelf, untroubled and
//! drawing it.

use std::collections::BTreeMap;

use proptest::prelude::*;
use qymcad_home::{Conflict, ResourceId, ResourceShelf, Shelved, Source};
use qymcad_icons::{
    ArchiveProblem, DEFAULT_THEME, IconCascade, IconId, IconManifest, IconSource, IconTheme, MAX_ENTRY_BYTES,
    ManifestFields, SvgUse, check_svg, clean_svg, pack, resolve, unpack,
};
use qymcad_scheme::dark;
use sha2::{Digest, Sha256};

/// Attributes of the root, good and forbidden.
const ROOT_ATTRIBUTES: [&str; 8] = [
    r#"viewBox="0 0 8 8""#,
    r#"viewBox="0 0 16 8""#,
    r#"onload="x()""#,
    r#"xml:base="http://x/""#,
    r#"inkscape:version="1""#,
    r#"xmlns:sodipodi="x""#,
    r#"style="fill: var(--icon-stroke, #000)""#,
    r#"fill="var(--icon-magic)""#,
];

/// Children of the root, good and forbidden.
const CHILDREN: [&str; 14] = [
    r#"<path d="M0 0L8 8" stroke="var(--icon-stroke, #000)"/>"#,
    r##"<use href="#a"/>"##,
    r#"<use href="http://x/y.svg#a"/>"#,
    "<script>x()</script>",
    r##"<image href="#a"/>"##,
    r#"<rect fill="url(data:image/png;base64,AA)"/>"#,
    "<ns1:junk/>",
    r#"<style>@import "x.css";</style>"#,
    r#"<a href="javascript:x()"/>"#,
    "<metadata><rdf:RDF/></metadata>",
    r#"<g onclick="y()"><path d="M1 1"/></g>"#,
    "<!-- a comment -->",
    "<![CDATA[ text ]]>",
    r#"<path fill="var(icon-stroke, #000)"/>"#,
];

/// What may stand before the root.
const PROLOGUES: [&str; 4] =
    ["", r#"<?xml version="1.0"?>"#, r#"<!DOCTYPE svg [<!ENTITY a "b">]>"#, "<!-- before the root -->"];

/// An SVG put together from the pieces.
fn assembled() -> impl Strategy<Value = Vec<u8>> {
    (
        prop::sample::select(PROLOGUES.to_vec()),
        prop::collection::vec(prop::sample::select(ROOT_ATTRIBUTES.to_vec()), 0..4),
        prop::collection::vec(prop::sample::select(CHILDREN.to_vec()), 0..6),
        prop::bool::ANY,
    )
        .prop_map(|(prologue, attributes, children, closed)| {
            let mut seen = Vec::new();
            let attributes: Vec<&str> = attributes
                .into_iter()
                .filter(|attribute| {
                    let name = attribute.split('=').next().unwrap_or_default();
                    let fresh = !seen.contains(&name);
                    seen.push(name);
                    fresh
                })
                .collect();
            let close = if closed { "</svg>" } else { "" };
            format!(
                r#"{prologue}<svg xmlns="http://www.w3.org/2000/svg" {}>{}{close}"#,
                attributes.join(" "),
                children.concat()
            )
            .into_bytes()
        })
}

/// An SVG of pieces, or bytes of any kind.
fn any_svg() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![4 => assembled(), 1 => prop::collection::vec(any::<u8>(), 0..256)]
}

/// One segment of a path inside a package.
fn segment() -> impl Strategy<Value = String> {
    prop_oneof![
        6 => "[a-z]{1,4}(\\.[a-z]{1,3})?",
        1 => Just("..".to_owned()),
        1 => Just(".".to_owned()),
        1 => Just("a\\b".to_owned()),
        1 => Just("c:".to_owned()),
        1 => Just("a..b".to_owned()),
    ]
}

/// A path inside a package, sometimes absolute.
fn package_path() -> impl Strategy<Value = String> {
    (prop::collection::vec(segment(), 1..4), prop::bool::weighted(0.1)).prop_map(|(segments, absolute)| {
        let joined = segments.join("/");
        if absolute { format!("/{joined}") } else { joined }
    })
}

/// Whether a path stays inside the theme: not absolute, no `..` or `.` segment, no backslash, no drive.
fn stays_inside(path: &str) -> bool {
    !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains(':')
        && path.split('/').all(|part| part != ".." && part != ".")
}

/// The bytes followed by the trailer a package is sealed with: SHA-256, version 1, `QCAD`.
pub(crate) fn sealed(mut bytes: Vec<u8>) -> Vec<u8> {
    let sum = Sha256::digest(&bytes);
    bytes.extend_from_slice(&sum);
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(b"QCAD");
    bytes
}

/// A small good theme's files.
fn small_theme() -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    files.insert("manifest.ron".to_owned(), br#"(id: "mine", name: "mine")"#.to_vec());
    files.insert(
        IconId::SketchLine.file(),
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path/></svg>"#.to_vec(),
    );
    files
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    #[test]
    fn the_cleaner_is_a_fixed_point_the_checker_passes_on_any_svg(svg in any_svg()) {
        let checked = check_svg(&svg, SvgUse::Icon);
        match clean_svg(&svg) {
            Ok(cleaned) => {
                prop_assert!(
                    check_svg(&cleaned, SvgUse::Icon).is_ok(),
                    "the cleaner returned a file the checker refuses: {}",
                    String::from_utf8_lossy(&cleaned)
                );
                prop_assert_eq!(clean_svg(&cleaned).ok(), Some(cleaned.clone()), "cleaning twice is not cleaning once");
                if checked.is_ok() {
                    prop_assert!(
                        check_svg(&svg, SvgUse::Artwork).is_ok(),
                        "an icon the checker passes is refused as artwork"
                    );
                }
            }
            Err(_) => prop_assert!(checked.is_err(), "the cleaner refused a file the checker passes"),
        }
    }

    #[test]
    fn a_package_altered_at_any_byte_is_refused_as_not_sealed(at in any::<prop::sample::Index>(), flip in 1u8..=255) {
        let mut bytes = pack(&small_theme()).unwrap();
        let index = at.index(bytes.len());
        bytes[index] ^= flip;
        prop_assert_eq!(unpack(&bytes), Err(ArchiveProblem::NotSealed), "byte {} of {}", index, bytes.len());
    }

    #[test]
    fn a_sealed_archive_of_any_bytes_is_read_or_refused_and_only_paths_inside_are_read(
        noise in prop::collection::vec(any::<u8>(), 0..512),
        at in any::<prop::sample::Index>(),
        flip in 1u8..=255,
    ) {
        for bytes in [noise.clone(), {
            let mut archive = pack(&small_theme()).unwrap();
            archive.truncate(archive.len() - 40);
            let index = at.index(archive.len());
            archive[index] ^= flip;
            archive
        }] {
            if let Ok(files) = unpack(&sealed(bytes)) {
                prop_assert!(files.keys().all(|path| stays_inside(path)), "{:?}", files.keys());
                prop_assert!(files.values().all(|data| u64::try_from(data.len()).unwrap() <= MAX_ENTRY_BYTES));
            }
        }
    }

    #[test]
    fn a_map_of_files_packs_and_reads_back_whole_or_is_refused_for_its_first_path_that_climbs(
        files in prop::collection::btree_map(package_path(), prop::collection::vec(any::<u8>(), 0..64), 1..6),
    ) {
        let first_out = files.keys().find(|path| !stays_inside(path)).cloned();
        match (pack(&files), first_out) {
            (Ok(bytes), None) => prop_assert_eq!(unpack(&bytes).unwrap(), files),
            (Err(ArchiveProblem::UnsafePath { path }), Some(out)) => prop_assert_eq!(path, out),
            (got, out) => prop_assert!(false, "packed {:?} for the first climbing path {:?}", got.map(|b| b.len()), out),
        }
    }

    #[test]
    fn a_manifest_of_any_fields_is_made_or_refused_and_a_made_one_reads_back_as_itself(
        id in "[a-z0-9_-]{0,70}|\\PC{0,8}",
        name in "\\PC{0,90}",
        author in "\\PC{0,20}",
        version in "[0-9.]{0,12}",
        text in "\\PC{0,200}",
    ) {
        let fields = ManifestFields { id, name, author, version, ..ManifestFields::default() };
        if let Ok(manifest) = IconManifest::new(fields) {
            let back = IconManifest::parse(&manifest.to_ron().unwrap()).unwrap();
            prop_assert_eq!(back, manifest);
        }
        let _either = IconManifest::parse(&text);
    }
}

/// How a theme of the generated shelf stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    /// On the shelf, alone with its id.
    Shelved,
    /// On the shelf, its id met before.
    InConflict,
    /// Removed from the disk: in the person's list, not on the shelf.
    Removed,
}

/// The icons the cascade checks are about.
const ASKED: [IconId; 4] = [IconId::SketchLine, IconId::PartFillet, IconId::PartBox, IconId::SketchCircle];

/// A theme of `id` drawing `icons` with a small path.
fn theme(id: &str, icons: &[IconId]) -> IconTheme {
    let svg: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path/></svg>"#;
    IconTheme::from_files(&crate::themes::theme_drawn(id, icons, svg)).expect("the theme reads")
}

/// A theme of the person's: how it stands and which of [`ASKED`] it draws.
#[derive(Clone, Debug)]
struct PersonTheme {
    standing: Standing,
    draws: Vec<bool>,
}

/// A theme of the person's, generated.
fn person_theme() -> impl Strategy<Value = PersonTheme> {
    (
        prop::sample::select(vec![Standing::Shelved, Standing::InConflict, Standing::Removed]),
        prop::collection::vec(prop::bool::ANY, ASKED.len()),
    )
        .prop_map(|drawn| PersonTheme { standing: drawn.0, draws: drawn.1 })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    #[test]
    fn every_icon_comes_from_the_first_active_theme_on_the_shelf_that_draws_it_and_never_from_one_off_or_gone(
        themes in prop::collection::vec(person_theme(), 1..5),
        active in prop::collection::vec(0usize..6, 0..7),
    ) {
        let ids: Vec<String> = (0..themes.len()).map(|n| format!("theme-{n}")).collect();
        let id = |text: &str| ResourceId::new(text).unwrap();
        let mut items = vec![Shelved { item: theme(DEFAULT_THEME, IconId::ALL), source: Source::BuiltIn, conflict: Conflict::None }];
        for (n, PersonTheme { standing, draws }) in themes.iter().enumerate() {
            // A theme draws at least one icon to be a theme: one the checks do not ask about.
            let mut icons: Vec<IconId> = ASKED.iter().zip(draws).filter(|(_, d)| **d).map(|(icon, _)| *icon).collect();
            icons.extend(IconId::ALL.iter().find(|icon| !ASKED.contains(icon)));
            let conflict = match standing {
                Standing::Shelved => Conflict::None,
                Standing::InConflict => Conflict::SameIdAsBuiltIn,
                Standing::Removed => continue,
            };
            items.push(Shelved { item: theme(&ids[n], &icons), source: Source::BuiltIn, conflict });
        }
        let shelf = ResourceShelf { items, rejected: Vec::new() };
        // Indices past the themes name the default, which the list may hold and the cascade drops.
        let listed: Vec<ResourceId> =
            active.iter().map(|n| ids.get(*n).map_or_else(|| id(DEFAULT_THEME), |name| id(name))).collect();
        let cascade = IconCascade::new(&listed);
        let mut want_order: Vec<ResourceId> = Vec::new();
        for listed_id in &listed {
            if listed_id.as_str() != DEFAULT_THEME && !want_order.contains(listed_id) {
                want_order.push(listed_id.clone());
            }
        }
        prop_assert_eq!(cascade.active(), want_order.as_slice());
        prop_assert_eq!(cascade.themes().last(), Some(&id(DEFAULT_THEME)));
        for (k, icon) in ASKED.iter().enumerate() {
            let giver = want_order.iter().find(|wanted| {
                let n = ids.iter().position(|name| name == wanted.as_str()).unwrap();
                themes[n].standing == Standing::Shelved && themes[n].draws[k]
            });
            let want = IconSource::Theme(giver.cloned().unwrap_or_else(|| id(DEFAULT_THEME)));
            prop_assert_eq!(&resolve(&cascade, &shelf, *icon, &dark()).from, &want, "{:?}", icon);
        }
    }
}

/// What packing a theme with a file answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Packed {
    /// Taken.
    Taken,
    /// Refused as a file that inflates past the ratio a file may.
    Bomb,
    /// Refused as a file larger than the largest entry.
    TooBig,
}

/// A file put into a theme and what packing it answers.
struct PackRow {
    why: &'static str,
    data: Vec<u8>,
    answer: Packed,
}

#[test]
fn a_file_is_judged_by_its_ratio_only_past_its_size_floor_and_refused_past_the_largest_entry() {
    /// Bytes no deflate shrinks: a linear congruential stream.
    fn noise(len: usize) -> Vec<u8> {
        let mut state = 0x2545_f491_u32;
        (0..len)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                state.to_le_bytes()[3]
            })
            .collect()
    }
    let floor = 64 * 1024;
    let largest = usize::try_from(MAX_ENTRY_BYTES).unwrap();
    let rows = [
        PackRow { why: "repeated text at the floor", data: vec![b'a'; floor], answer: Packed::Taken },
        PackRow { why: "repeated text one past the floor", data: vec![b'a'; floor + 1], answer: Packed::Bomb },
        PackRow { why: "noise at the largest entry", data: noise(largest), answer: Packed::Taken },
        PackRow { why: "noise one past the largest entry", data: noise(largest + 1), answer: Packed::TooBig },
    ];
    for row in rows {
        let mut files = small_theme();
        files.insert("README.md".to_owned(), row.data);
        let answer = match pack(&files) {
            Ok(_) => Packed::Taken,
            Err(ArchiveProblem::Bomb { .. }) => Packed::Bomb,
            Err(ArchiveProblem::EntryTooBig { .. }) => Packed::TooBig,
            Err(other) => panic!("{}: {other:?}", row.why),
        };
        assert_eq!(answer, row.answer, "{}", row.why);
    }
}
