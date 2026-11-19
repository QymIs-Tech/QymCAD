//! Every icon resolves through the cascade, by the release's inputs: each theme falls through to the next and finally
//! to the default; an icon that is missing, no SVG or past its size is never drawn from a theme; a theme without a
//! pack icon or with an unsafe one has none; the pack icon and every colour token of the program are painted in the
//! colours of the scheme, in the one `#RRGGBB` form; every icon has a bare path and a file under the icons folder.

use qymcad_home::{Conflict, ResourceShelf};
use qymcad_icons::{
    Coverage, DEFAULT_THEME, FileFault, ICONS_FOLDER, IconCascade, IconId, IconSource, IconTheme, SvgFault, SvgUse,
    builtin_themes, paint_tokens, read_folder, resolve,
};
use qymcad_scheme::{Role, dark, light};

use crate::kit::{fresh_folder, id, put};
use crate::themes::{manifest_text, shelved, theme_drawn, theme_files};

/// The icon of the release's cascade checks: a line, no colour token.
const SAMPLE: &[u8] = br#"<svg viewBox="0 0 64 64"><line x1="0" y1="0" x2="64" y2="64"/></svg>"#;

/// A theme of `id` drawing `icons` with [`SAMPLE`].
fn sample_theme(id: &str, icons: &[IconId]) -> IconTheme {
    IconTheme::from_files(&theme_drawn(id, icons, SAMPLE)).expect("the theme reads")
}

#[test]
fn every_icon_path_is_bare_and_its_file_lies_in_the_icons_folder() {
    let mut wrong = Vec::new();
    for icon in IconId::ALL {
        let path = icon.path();
        if path.is_empty() || std::path::Path::new(path).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
        {
            wrong.push(format!("{icon:?}: the path {path:?} is empty or carries the extension"));
        }
        if icon.file() != format!("{ICONS_FOLDER}/{path}.svg") {
            wrong.push(format!("{icon:?}: the file {} is not under the icons folder", icon.file()));
        }
    }
    assert_eq!(IconId::SketchBreak.path(), "sketch/break", "the break icon lost its generated path");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn each_theme_of_the_cascade_falls_through_to_the_next_and_last_to_the_default() {
    let shelf = ResourceShelf {
        items: vec![
            shelved(sample_theme("pack-a", &[IconId::SketchLine]), Conflict::None),
            shelved(sample_theme("pack-b", &[IconId::SketchRect]), Conflict::None),
            shelved(IconTheme::from_files(&theme_files(DEFAULT_THEME, IconId::ALL)).unwrap(), Conflict::None),
        ],
        rejected: Vec::new(),
    };
    let both = IconCascade::new(&[id("pack-a"), id("pack-b")]);
    let from = |cascade: &IconCascade, icon: IconId| resolve(cascade, &shelf, icon, &dark()).from;
    assert_eq!(from(&both, IconId::SketchLine), IconSource::Theme(id("pack-a")));
    assert_eq!(from(&both, IconId::SketchRect), IconSource::Theme(id("pack-b")), "pack-a did not fall through");
    assert_eq!(from(&both, IconId::PartExtrude), IconSource::Theme(id(DEFAULT_THEME)), "the default did not close it");
    assert_eq!(from(&IconCascade::new(&[]), IconId::SketchLine), IconSource::Theme(id(DEFAULT_THEME)));

    let custom = ResourceShelf {
        items: vec![shelved(sample_theme("pack-custom", &[IconId::SketchLine]), Conflict::None)],
        rejected: Vec::new(),
    };
    let resolved = resolve(&IconCascade::new(&[id("pack-custom")]), &custom, IconId::SketchLine, &dark());
    assert_eq!(resolved.from, IconSource::Theme(id("pack-custom")));
    assert_eq!(&*resolved.svg, SAMPLE, "an icon without tokens was changed on its way through the cascade");
}

#[test]
fn an_icon_that_is_no_svg_or_past_its_size_is_never_drawn_from_its_theme() {
    let root = fresh_folder("bad-icons");
    put(&root, "manifest.ron", &manifest_text("invalid-svg-theme"));
    put(&root, "icons/sketch/line.svg", b"not SVG at all");
    put(&root, "icons/sketch/rect.svg", SAMPLE);
    // A sparse file 1 KiB past the 512 KiB of an icon: refused by its size, before its bytes are looked at.
    let oversized = root.join("icons/sketch/circle.svg");
    let past = u64::try_from(SvgUse::Icon.max_bytes()).unwrap() + 1024;
    std::fs::File::create(&oversized).unwrap().set_len(past).unwrap();

    let theme = IconTheme::from_files(&read_folder(&root).unwrap()).expect("one good icon keeps the theme");
    assert_eq!(theme.svg(IconId::SketchLine), None, "a file that is no SVG is drawn");
    assert_eq!(theme.svg(IconId::SketchCircle), None, "an icon past its size is drawn");
    let circle = theme.report().rejected.iter().find(|rejected| rejected.path == IconId::SketchCircle.file());
    let too_big = SvgFault::TooBig { limit: SvgUse::Icon.max_bytes() };
    let fault = circle.map(|rejected| &rejected.fault);
    assert!(matches!(fault, Some(FileFault::Svg(problem)) if problem.fault == too_big), "{circle:?}");
    assert!(theme.report().rejected.iter().any(|rejected| rejected.path == IconId::SketchLine.file()));

    let default = builtin_themes().expect("the built-in themes read").remove(0);
    let shelf = ResourceShelf {
        items: vec![shelved(theme, Conflict::None), shelved(default, Conflict::None)],
        rejected: Vec::new(),
    };
    let cascade = IconCascade::new(&[id("invalid-svg-theme")]);
    for icon in [IconId::SketchLine, IconId::SketchCircle] {
        let resolved = resolve(&cascade, &shelf, icon, &dark());
        assert_eq!(resolved.from, IconSource::Theme(id(DEFAULT_THEME)), "{icon:?} did not fall to the default");
        assert!(resolved.svg.starts_with(b"<svg"), "{icon:?}: the default drew no SVG");
    }
    assert_eq!(resolve(&cascade, &shelf, IconId::SketchRect, &dark()).from, IconSource::Theme(id("invalid-svg-theme")));
}

#[test]
fn a_theme_without_a_pack_icon_or_with_an_unsafe_one_has_none_and_counts_what_it_draws() {
    let mut files = theme_files("icon-fallback", &[IconId::SketchLine]);
    let without = IconTheme::from_files(&files).unwrap();
    assert_eq!(without.pack_icon(), None);
    assert_eq!(without.coverage(), Coverage { present: 1, total: IconId::ALL.len() });

    files.insert("icon.svg".to_owned(), b"<svg><script/></svg>".to_vec());
    let unsafe_icon = IconTheme::from_files(&files).unwrap();
    assert_eq!(unsafe_icon.pack_icon(), None, "an unsafe pack icon reached the theme");
    assert!(unsafe_icon.report().rejected.iter().any(|rejected| rejected.path == "icon.svg"));
}

#[test]
fn the_pack_icon_is_kept_as_written_and_painted_in_each_scheme() {
    let raw: &[u8] = br#"<svg viewBox="0 0 24 24"><path d="M0 0h24v24z" stroke="var(--icon-stroke, #333)" fill="currentColor"/></svg>"#;
    let mut files = theme_files("test-pack-icon-tokens", &[IconId::SketchLine]);
    files.insert("icon.svg".to_owned(), raw.to_vec());
    let theme = IconTheme::from_files(&files).unwrap();
    let pack_icon = theme.pack_icon().expect("the pack icon is taken");
    assert_eq!(&*pack_icon, raw, "the pack icon is not kept as written");

    let in_dark = String::from_utf8(paint_tokens(&pack_icon, &dark())).unwrap();
    let in_light = String::from_utf8(paint_tokens(&pack_icon, &light())).unwrap();
    for want in [r##"stroke="#000000""##, r##"fill="#000000""##] {
        assert!(in_dark.contains(want), "no {want} in {in_dark}");
    }
    for want in [r##"stroke="#808080""##, r##"fill="#808080""##] {
        assert!(in_light.contains(want), "no {want} in {in_light}");
    }
    assert_ne!(in_dark, in_light);
}

#[test]
fn every_colour_token_is_painted_as_its_colour_of_the_scheme_in_one_form() {
    let mut wrong = Vec::new();
    for palette in [dark(), light()] {
        for token in Role::tokens() {
            let svg = format!(r#"<path fill="var(--{token}, #010203)"/>"#);
            let painted = String::from_utf8(paint_tokens(svg.as_bytes(), &palette)).unwrap_or_default();
            let Some(colour) = palette.token_colour(token) else {
                wrong.push(format!("{token}: no colour in a scheme"));
                continue;
            };
            let digits = painted.strip_prefix(r##"<path fill="#"##).and_then(|rest| rest.strip_suffix(r#""/>"#));
            let form = digits
                .is_some_and(|hex| hex.len() == 6 && hex.chars().all(|c| c.is_ascii_digit() || matches!(c, 'A'..='F')));
            let value = digits.filter(|_| form).map(|hex| {
                let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap_or_default();
                [byte(0), byte(2), byte(4)]
            });
            if value != Some([colour.r, colour.g, colour.b]) {
                wrong.push(format!("{token}: painted {painted}, the scheme has {colour:?}"));
            }
        }
    }
    let stroke = |palette: &qymcad_scheme::Palette| {
        String::from_utf8(paint_tokens(br#"fill="var(--icon-stroke, #111)""#, palette)).unwrap()
    };
    assert_eq!(stroke(&dark()), r##"fill="#000000""##);
    assert_eq!(stroke(&light()), r##"fill="#808080""##);
    assert_eq!(dark().token_colour("invalid-token"), None);
    assert!(wrong.is_empty(), "{wrong:#?}");
}
