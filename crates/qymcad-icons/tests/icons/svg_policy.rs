//! An SVG is validated and cleaned by one policy, by the release's own inputs: forbidden content, editors' metadata,
//! view boxes square, missing and malformed, colour tokens and their fallbacks to the depth limit, external references
//! with the line and column of what refers outside, malformed tags; the cleaner keeps the drawing and removes exactly
//! what the checker refuses, for one file and a whole folder; the colour tokens are painted in the scheme; and a
//! manifest with its translations and the README of each language survive the folder and the package.

use qymcad_home::{Resource, ResourceBytes};
use qymcad_icons::{
    FileFault, IconId, IconTheme, Readme, SvgFault, SvgUse, check_svg, clean_folder, clean_svg, package, paint_tokens,
    read_folder,
};
use qymcad_scheme::{Palette, dark, light};

use crate::kit::{fresh_folder, put};
use crate::svg::Case;
use crate::themes::{manifest_text, named, theme_files};

#[expect(clippy::too_many_lines, reason = "one table: a row per case of the release's SVG checks")]
fn release_cases() -> Vec<Case> {
    let element = |name: &str| Some(SvgFault::ForbiddenElement { name: name.to_owned() });
    let handler = |name: &str| Some(SvgFault::EventHandler { name: name.to_owned() });
    let unknown = |token: &str| Some(SvgFault::UnknownToken { token: token.to_owned() });
    vec![
        Case { why: "a square icon", svg: r#"<svg viewBox="0 0 64 64"><path d="M0,0 L64,64"/></svg>"#, fault: None },
        Case {
            why: "a width and a height and no view box",
            svg: r#"<svg width="64" height="64"><path d="M0,0"/></svg>"#,
            fault: Some(SvgFault::MissingViewBox),
        },
        Case {
            why: "an embedded raster",
            svg: r#"<svg viewBox="0 0 64 64"><image href="data:image/png;base64,123"/></svg>"#,
            fault: Some(SvgFault::RasterImage),
        },
        Case {
            why: "a script",
            svg: r#"<svg viewBox="0 0 64 64"><script>alert(1)</script></svg>"#,
            fault: element("script"),
        },
        Case {
            why: "a foreign object",
            svg: r#"<svg viewBox="0 0 64 64"><foreignObject><div>test</div></foreignObject></svg>"#,
            fault: element("foreignObject"),
        },
        Case {
            why: "a handler on the root",
            svg: r#"<svg viewBox="0 0 64 64" onload="run()"><circle cx="32" cy="32" r="10"/></svg>"#,
            fault: handler("onload"),
        },
        Case {
            why: "a handler on a child",
            svg: r#"<svg viewBox="0 0 64 64"><rect onclick="run()"/></svg>"#,
            fault: handler("onclick"),
        },
        Case {
            why: "a javascript link",
            svg: r#"<svg viewBox="0 0 64 64"><a href="javascript:alert(1)"><circle cx="32" cy="32" r="10"/></a></svg>"#,
            fault: Some(SvgFault::Script),
        },
        Case {
            why: "a banner as an icon",
            svg: r#"<svg viewBox="0 0 120 60"><rect width="120" height="60"/></svg>"#,
            fault: Some(SvgFault::NotSquare),
        },
        Case {
            why: "an editor's named view",
            svg: r#"<svg viewBox="0 0 64 64"><sodipodi:namedview id="base"/></svg>"#,
            fault: element("sodipodi:namedview"),
        },
        Case {
            why: "an editor's grid",
            svg: r#"<svg viewBox="0 0 64 64"><inkscape:grid id="grid1"/></svg>"#,
            fault: element("inkscape:grid"),
        },
        Case {
            why: "metadata",
            svg: r#"<svg viewBox="0 0 64 64"><metadata id="meta"><rdf:RDF/></metadata></svg>"#,
            fault: element("metadata"),
        },
        Case {
            why: "Illustrator's private data",
            svg: r#"<svg viewBox="0 0 64 64"><i:pgf id="adobe_pgf"/></svg>"#,
            fault: element("i:pgf"),
        },
        Case {
            why: "javascript in a data attribute",
            svg: r#"<svg viewBox="0 0 24 24"><path data-note="javascript:alert(1)"/></svg>"#,
            fault: Some(SvgFault::Script),
        },
        Case {
            why: "metadata in a numbered namespace",
            svg: r#"<svg viewBox="0 0 24 24"><ns0:metadata/></svg>"#,
            fault: element("ns0:metadata"),
        },
        Case {
            why: "an external use",
            svg: r#"<svg viewBox="0 0 24 24"><use href="https://example.test/shape.svg#part"/><path d="M0 0h24"/></svg>"#,
            fault: Some(SvgFault::ExternalReference),
        },
        Case {
            why: "a square rectangle",
            svg: r#"<svg viewBox="0 0 64 64"><rect width="64" height="64"/></svg>"#,
            fault: None,
        },
        Case {
            why: "a view box twice as wide",
            svg: r#"<svg viewBox="0 0 100 50"><rect width="100" height="50"/></svg>"#,
            fault: Some(SvgFault::NotSquare),
        },
        Case {
            why: "a circle and no view box",
            svg: r#"<svg width="64" height="64"><circle r="10"/></svg>"#,
            fault: Some(SvgFault::MissingViewBox),
        },
        Case {
            why: "a word in the view box",
            svg: r#"<svg viewBox="0 0 wide 64"><circle r="10"/></svg>"#,
            fault: Some(SvgFault::BadViewBox),
        },
        Case {
            why: "a view box of NaN",
            svg: r#"<svg viewBox="0 0 NaN NaN"><circle r="10"/></svg>"#,
            fault: Some(SvgFault::BadViewBox),
        },
        Case {
            why: "a raster file",
            svg: r#"<svg viewBox="0 0 64 64"><image href="photo.png"/></svg>"#,
            fault: Some(SvgFault::RasterImage),
        },
        Case {
            why: "a stroke token with a fallback",
            svg: r#"<svg viewBox="0 0 24 24"><path d="M0 0h24" stroke="var(--icon-stroke, #fff)"/></svg>"#,
            fault: None,
        },
        Case {
            why: "a sketch token with a fallback",
            svg: r#"<svg viewBox="0 0 24 24"><circle fill="var(--icon-sketch-primary, #0288D1)"/></svg>"#,
            fault: None,
        },
        Case {
            why: "a neutral token and the current colour",
            svg: r#"<svg viewBox="0 0 24 24"><rect fill="var(--icon-neutral, #CCCCCC)" stroke="currentColor"/></svg>"#,
            fault: None,
        },
        Case {
            why: "fixed colours",
            svg: r##"<svg viewBox="0 0 24 24"><path fill="#f00" stroke="#00f"/></svg>"##,
            fault: None,
        },
        Case {
            why: "a token in the fallback of a token",
            svg: r#"<svg viewBox="0 0 24 24"><path stroke="var(--icon-stroke, var(--icon-accent, #333))"/></svg>"#,
            fault: None,
        },
        Case {
            why: "a token without a fallback",
            svg: r#"<svg viewBox="0 0 24 24"><path stroke="var(--icon-stroke)"/></svg>"#,
            fault: Some(SvgFault::TokenWithoutFallback),
        },
        Case {
            why: "a token the program lacks",
            svg: r#"<svg viewBox="0 0 24 24"><path stroke="var(--nonexistent-token, #fff)"/></svg>"#,
            fault: unknown("--nonexistent-token"),
        },
        Case {
            why: "a token not dashed",
            svg: r#"<svg viewBox="0 0 24 24"><path stroke="var(icon-stroke, #fff)"/></svg>"#,
            fault: Some(SvgFault::TokenNotDashed),
        },
        Case {
            why: "an empty fallback",
            svg: r#"<svg viewBox="0 0 24 24"><path stroke="var(--icon-stroke, )"/></svg>"#,
            fault: Some(SvgFault::TokenWithoutFallback),
        },
        Case {
            why: "a token the program lacks in a fallback",
            svg: r#"<svg viewBox="0 0 24 24"><path stroke="var(--icon-stroke, var(--bad-token, #333))"/></svg>"#,
            fault: unknown("--bad-token"),
        },
        Case {
            why: "two roots",
            svg: r#"<svg viewBox="0 0 24 24"></svg><svg viewBox="0 0 24 24"></svg>"#,
            fault: Some(SvgFault::MultipleRoots),
        },
    ]
}

#[test]
fn every_release_case_is_checked_to_its_verdict() {
    let mut wrong = Vec::new();
    for case in release_cases() {
        let verdict = check_svg(case.svg.as_bytes(), SvgUse::Icon).err().map(|problem| problem.fault);
        if verdict != case.fault {
            wrong.push(format!("{}: {verdict:?}, wanted {:?}", case.why, case.fault));
        }
    }
    if check_svg(br#"<svg viewBox="0 0 24 24"><path></svg>"#, SvgUse::Icon).is_ok() {
        wrong.push("a child left open: passed".to_owned());
    }
    if check_svg(br#"<svg viewBox="0 0 24 24"><g>"#, SvgUse::Icon).is_ok() {
        wrong.push("a group left open at the end: passed".to_owned());
    }
    let banner = br#"<svg viewBox="0 0 120 60"><rect width="120" height="60"/></svg>"#;
    if let Err(problem) = check_svg(banner, SvgUse::Artwork) {
        wrong.push(format!("a banner as artwork: {problem:?}"));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// An attribute put on a `<use>` on the second line, the fault it is refused with, and the word its column points at.
struct Placed {
    attribute: &'static str,
    fault: SvgFault,
    at: &'static str,
}

#[test]
fn a_reference_outside_the_file_is_refused_at_the_line_and_column_of_what_refers() {
    let href = |attribute: &'static str| Placed { attribute, fault: SvgFault::ExternalReference, at: "href" };
    let css = |attribute: &'static str| Placed { attribute, fault: SvgFault::ExternalCss, at: "url" };
    let rows = [
        href(r#"href="http://example.test/a.svg#icon""#),
        href(r#"href="https://example.test/a.svg#icon""#),
        href(r#"href="file:///tmp/a.svg#icon""#),
        href(r#"href="//example.test/a.svg#icon""#),
        href(r#"href="../a.svg#icon""#),
        Placed {
            attribute: r#"xlink:href="https://example.test/a.svg#icon""#,
            fault: SvgFault::ExternalReference,
            at: "xlink:href",
        },
        css(r#"fill="url(https://example.test/fill.svg#paint)""#),
        css(r#"style="fill: url(https://example.test/fill.svg#paint)""#),
        // the outside reference after an inner one, written in capitals and spaced, is placed at itself
        Placed {
            attribute: r#"style="fill:url(#a);stroke:URL (https://example.test/x.svg#b)""#,
            fault: SvgFault::ExternalCss,
            at: "URL (",
        },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let source = format!("<svg viewBox=\"0 0 24 24\">\n    <use {}/></svg>", row.attribute);
        let second = source.lines().nth(1).unwrap_or_default();
        let column = u32::try_from(second.find(row.at).unwrap_or_default() + 1).unwrap_or_default();
        match check_svg(source.as_bytes(), SvgUse::Icon) {
            Ok(()) => wrong.push(format!("{}: passed", row.attribute)),
            Err(problem) if problem.fault != row.fault || problem.line != 2 || problem.column != column => {
                wrong.push(format!("{}: {problem:?}, wanted {:?} at 2:{column}", row.attribute, row.fault));
            }
            Err(_) => {}
        }
    }
    let stylesheet =
        b"<svg viewBox=\"0 0 24 24\">\n  <style>@import url(https://example.test/theme.css);</style></svg>";
    match check_svg(stylesheet, SvgUse::Icon) {
        Err(problem) if problem.fault == SvgFault::ExternalCss && problem.line == 2 => {}
        other => wrong.push(format!("an imported stylesheet: {other:?}")),
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn colour_tokens_nested_past_ten_levels_are_refused_at_their_place() {
    let mut nested = String::from("<svg viewBox=\"0 0 24 24\"><path fill=\"");
    nested.push_str(&"var(--icon-stroke, ".repeat(12));
    nested.push_str("#000");
    nested.push_str(&")".repeat(12));
    nested.push_str("\"/></svg>");
    let problem = check_svg(nested.as_bytes(), SvgUse::Icon).expect_err("twelve nested tokens passed");
    assert_eq!(problem.fault, SvgFault::TokensTooDeep);
    assert!(problem.line == 1 && problem.column > 1, "the fault has no place: {problem:?}");
}

#[test]
fn the_cleaner_removes_what_the_checker_refuses_and_keeps_the_drawing() {
    let original = br#"<svg viewBox="0 0 24 24" width="24px" height="24px" id="svg1" version="1.1" onload="alert(1)" xmlns="http://www.w3.org/2000/svg" xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" xmlns:dc="http://purl.org/dc/elements/1.1/" sodipodi:docname="test.svg" inkscape:version="1.0">
<metadata><rdf:RDF><script>alert(1)</script></rdf:RDF></metadata>
<sodipodi:namedview id="editor"/>
<foreignObject><p>HTML</p></foreignObject>
<image href="data:image/png;base64,AA=="/>
<defs><linearGradient id="paint" inkscape:collect="always"><stop offset="0" stop-color="red"/></linearGradient></defs>
<path id="drawing" d="M1 1 L20 20" fill="url(#paint)" onclick="alert(1)" inkscape:connector-curvature="0"/>
</svg>"#;
    let cleaned = clean_svg(original).expect("forbidden content can be removed");
    assert!(check_svg(&cleaned, SvgUse::Icon).is_ok(), "the cleaned file is still refused");
    let text = String::from_utf8(cleaned).unwrap();
    let mut wrong = Vec::new();
    for kept in ["id=\"drawing\"", "M1 1 L20 20", "linearGradient", "url(#paint)"] {
        if !text.contains(kept) {
            wrong.push(format!("{kept} was removed"));
        }
    }
    for gone in [
        "onload",
        "onclick",
        "<metadata",
        "<script",
        "<sodipodi:",
        "<foreignObject",
        "<image",
        "data:image/",
        "xmlns:sodipodi",
        "xmlns:inkscape",
        "xmlns:dc",
        "sodipodi:docname",
        "inkscape:version",
        "inkscape:collect",
        "inkscape:connector-curvature",
        "id=\"svg1\"",
        "width=\"24px\"",
        "height=\"24px\"",
    ] {
        if text.contains(gone) {
            wrong.push(format!("{gone} remained"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}\n{text}");
}

#[test]
fn the_cleaner_drops_declared_entities_and_external_references_and_refuses_what_it_cannot_remove() {
    let entities = br#"<!DOCTYPE svg [<!ENTITY payload "untrusted">]><svg viewBox="0 0 24 24"><text>&payload;</text><path d="M0 0 L24 24"/></svg>"#;
    let cleaned = clean_svg(entities).expect("an entity declaration can be removed");
    assert!(check_svg(&cleaned, SvgUse::Icon).is_ok());
    let text = String::from_utf8(cleaned).unwrap();
    assert!(!text.contains("DOCTYPE") && !text.contains("ENTITY") && !text.contains("&payload;"), "{text}");
    assert!(text.contains("M0 0 L24 24"), "{text}");

    let outside =
        br#"<svg viewBox="0 0 24 24"><use href="https://example.test/shape.svg#part"/><path d="M0 0h24"/></svg>"#;
    let cleaned = clean_svg(outside).expect("the cleaner removes the reference the loader refuses");
    assert!(check_svg(&cleaned, SvgUse::Icon).is_ok(), "the cleaned file is refused by the loader's checker");
    assert!(!String::from_utf8_lossy(&cleaned).contains("https://"));

    let wide = br#"<svg viewBox="0 0 32 16"><path d="M0 0 L20 10"/></svg>"#;
    assert!(clean_svg(wide).is_err(), "a view box that is not square needs the artist");
    let unclosed = br#"<svg viewBox="0 0 24 24"><metadata>editor</metadata><path d="M0 0 L20 20"/>"#;
    assert!(clean_svg(unclosed).is_err(), "the cleaner wrote an unclosed SVG");
}

#[test]
fn a_theme_tells_a_missing_icon_from_an_invalid_one() {
    let valid: &[u8] = br#"<svg viewBox="0 0 32 32"><path d="M0 0h32v32z"/></svg>"#;
    let mut files = theme_files("gallery-test", &[]);
    files.insert(IconId::SketchLine.file(), valid.to_vec());
    files.insert(IconId::SketchRect.file(), br#"<svg viewBox="0 0 32 16"><path d="M0 0h32v16z"/></svg>"#.to_vec());
    let theme = IconTheme::from_files(&files).unwrap();
    assert_eq!(theme.svg(IconId::SketchLine).as_deref(), Some(valid));
    assert_eq!(theme.svg(IconId::SketchCircle), None);
    assert!(theme.report().missing.contains(&IconId::SketchCircle), "an absent icon is not reported missing");
    assert!(!theme.report().rejected.iter().any(|rejected| rejected.path == IconId::SketchCircle.file()));
    let rect = theme.report().rejected.iter().find(|rejected| rejected.path == IconId::SketchRect.file());
    let fault = rect.map(|rejected| &rejected.fault);
    assert!(matches!(fault, Some(FileFault::Svg(problem)) if problem.fault == SvgFault::NotSquare), "{rect:?}");
    assert!(!theme.report().missing.contains(&IconId::SketchRect), "an invalid icon is reported missing");

    // the ending is read without case: a refused `.SVG` file is that icon refused, not missing too
    let mut shouting = theme_files("gallery-test", &[]);
    let upper = IconId::SketchRect.file().replace(".svg", ".SVG");
    shouting.insert(upper.clone(), br#"<svg viewBox="0 0 32 16"><path d="M0 0h32v16z"/></svg>"#.to_vec());
    let theme = IconTheme::from_files(&shouting).unwrap();
    assert!(theme.report().rejected.iter().any(|rejected| rejected.path == upper), "{:?}", theme.report());
    assert!(!theme.report().missing.contains(&IconId::SketchRect), "a refused `.SVG` icon is reported missing");
}

#[test]
fn a_folder_is_cleaned_in_place_except_what_needs_the_artist() {
    let root = fresh_folder("clean-folder");
    let dirty: &[u8] = br#"<svg viewBox="0 0 24 24"><metadata>editor</metadata><path d="M0 0L24 24"/></svg>"#;
    let bad_geometry: &[u8] = br#"<svg viewBox="0 0 32 16"><path d="M0 0L20 10"/></svg>"#;
    put(&root, "manifest.ron", &manifest_text("clean-icons"));
    for path in ["icons/sketch/line.svg", "icons/sketch/circle.svg", "icons/sketch/custom.svg", "icon.svg"] {
        put(&root, path, dirty);
    }
    put(&root, "icons/sketch/rect.svg", bad_geometry);

    let report = clean_folder(&root).expect("the folder is cleaned");
    assert_eq!(
        report.cleaned,
        ["icon.svg", "icons/sketch/circle.svg", "icons/sketch/custom.svg", "icons/sketch/line.svg"]
    );
    assert_eq!(report.failed.len(), 1, "{:?}", report.failed);
    assert_eq!(report.failed[0].path, "icons/sketch/rect.svg");
    assert_eq!(std::fs::read(root.join("icons/sketch/rect.svg")).unwrap(), bad_geometry, "a failed file was touched");
    for path in ["icons/sketch/line.svg", "icons/sketch/circle.svg", "icons/sketch/custom.svg", "icon.svg"] {
        let after = std::fs::read(root.join(path)).unwrap();
        assert!(check_svg(&after, SvgUse::Icon).is_ok(), "{path} is still refused after cleaning");
    }

    let again = clean_folder(&root).expect("the folder is cleaned again");
    assert!(again.cleaned.is_empty(), "a clean folder still offers cleaning: {:?}", again.cleaned);
    assert_eq!(again.failed.len(), 1, "what needs the artist is still listed");
}

#[test]
fn an_unknown_colour_token_is_refused_at_reading_and_at_packing_alike() {
    let root = fresh_folder("mono-validation");
    put(
        &root,
        "icons/sketch/line.svg",
        br#"<svg viewBox="0 0 24 24" fill="var(--icon-stroke, #fff)"><path d="M0 0h24v24"/></svg>"#,
    );
    put(
        &root,
        "icons/sketch/circle.svg",
        br#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="var(--invalid-token, #f00)"/></svg>"#,
    );
    let manifest = qymcad_icons::IconManifest::new(named("mono-validation")).unwrap();

    let packaged = package(&root, &manifest).expect("the folder packs");
    assert_eq!(packaged.report.included, [IconId::SketchLine]);
    let circle = packaged.report.rejected.iter().find(|rejected| rejected.path == IconId::SketchCircle.file());
    let unknown = SvgFault::UnknownToken { token: "--invalid-token".to_owned() };
    let fault = circle.map(|rejected| &rejected.fault);
    assert!(matches!(fault, Some(FileFault::Svg(problem)) if problem.fault == unknown), "{circle:?}");
    let bundled = IconTheme::read(ResourceBytes::File(packaged.bytes)).unwrap();
    assert!(bundled.svg(IconId::SketchCircle).is_none(), "a refused icon went into the package");

    put(
        &root,
        "icons/sketch/circle.svg",
        br#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="var(--icon-sketch-primary, #f00)"/></svg>"#,
    );
    let fixed = package(&root, &manifest).expect("the folder packs");
    assert!(fixed.report.included.contains(&IconId::SketchCircle), "a known token was refused");
}

/// An SVG painted in a scheme and what the painted text must and must not hold.
struct Painted {
    why: &'static str,
    palette: Palette,
    svg: &'static str,
    holds: &'static [&'static str],
}

fn painted_rows() -> Vec<Painted> {
    let tokens = r#"<svg viewBox="0 0 24 24"><path stroke="var(--icon-stroke, #111)" fill="var(--icon-sketch-primary, #222)"/><rect fill="currentColor"/></svg>"#;
    let dimmed = r#"<svg viewBox="0 0 24 24"><path fill="var(--icon-dimmed, #FFFFFF)"/></svg>"#;
    vec![
        Painted {
            why: "stroke, sketch and the current colour in the dark scheme",
            svg: tokens,
            palette: dark(),
            holds: &[r##"stroke="#000000""##, r##"fill="#18F2F2""##, r##"fill="#000000""##],
        },
        Painted {
            why: "stroke, sketch and the current colour in the light scheme",
            svg: tokens,
            palette: light(),
            holds: &[r##"stroke="#808080""##, r##"fill="#18F2F2""##, r##"fill="#808080""##],
        },
        Painted { why: "the dimmed underlay, dark", svg: dimmed, palette: dark(), holds: &[r##"fill="#7C7C7C""##] },
        Painted { why: "the dimmed underlay, light", svg: dimmed, palette: light(), holds: &[r##"fill="#ABABAB""##] },
        Painted {
            why: "an unknown token takes its fallback",
            svg: r#"<svg viewBox="0 0 24 24"><path stroke="var(--custom-fallback, #AABBCC)"/></svg>"#,
            palette: dark(),
            holds: &[r##"stroke="#AABBCC""##],
        },
        Painted {
            why: "a fallback with its own parentheses",
            svg: r#"<svg viewBox="0 0 24 24"><path stroke="var(--custom-rgb, rgba(10, 20, 30, 0.5))"/></svg>"#,
            palette: dark(),
            holds: &[r#"stroke="rgba(10, 20, 30, 0.5)""#],
        },
        Painted {
            why: "nested tokens: an unknown outer, a known outer, three unknown levels",
            svg: r#"<svg viewBox="0 0 24 24"><path stroke="var(--unknown-outer, var(--icon-accent, #000))" fill="var(--icon-stroke, var(--bad-token, #111))" d="M0 0" color="var(--u1, var(--u2, var(--u3, #112233)))"/></svg>"#,
            palette: dark(),
            holds: &[r##"stroke="#18F2F2""##, r##"fill="#000000""##, r##"color="#112233""##],
        },
        Painted {
            why: "the current colour only where it is a colour",
            svg: r#"<svg viewBox="0 0 24 24"><path id="currentColor" class="currentColor" stroke="currentColor" fill="currentColor"/><stop stop-color="currentColor"/><text> currentColor </text><g style="fill: currentColor; stroke: currentColor"/></svg>"#,
            palette: dark(),
            holds: &[
                r#"id="currentColor""#,
                r#"class="currentColor""#,
                "<text> currentColor </text>",
                r##"stroke="#000000""##,
                r##"fill="#000000""##,
                r##"stop-color="#000000""##,
                r#"style="fill: #000000; stroke: #000000""#,
            ],
        },
    ]
}

#[test]
fn colour_tokens_are_painted_in_the_scheme_and_a_file_without_them_is_left_byte_for_byte() {
    let mut wrong = Vec::new();
    for row in painted_rows() {
        let painted = String::from_utf8(paint_tokens(row.svg.as_bytes(), &row.palette)).unwrap_or_default();
        for want in row.holds {
            if !painted.contains(want) {
                wrong.push(format!("{}: no {want} in {painted}", row.why));
            }
        }
    }
    let fixed: &[u8] = br##"<svg viewBox="0 0 24 24"><path stroke="#FF0000" fill="#00FF00"/></svg>"##;
    if paint_tokens(fixed, &dark()) != fixed {
        wrong.push("a file without tokens was changed".to_owned());
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A theme and where it was read from.
struct Read<'a> {
    from: &'static str,
    theme: &'a IconTheme,
}

#[test]
fn a_manifest_and_the_readme_of_each_language_survive_the_folder_and_the_package() {
    let root = fresh_folder("localized");
    put(&root, "icons/sketch/line.svg", br#"<svg viewBox="0 0 24 24"><path d="M0 0 L24 24"/></svg>"#);
    let manifest = r#"(
        id: "localized-test",
        name: "Color Icons",
        description: "Base description",
        translations: {
            "de": (name: "Farbsymbole", description: "Deutsche Beschreibung"),
        },
    )"#;
    put(&root, "manifest.ron", manifest.as_bytes());
    put(&root, "README.md", b"# Base documentation");
    put(&root, "README.de.md", b"# Deutsche Dokumentation");

    let folder = IconTheme::from_files(&read_folder(&root).unwrap()).expect("the localised folder reads");
    let packaged = package(&root, folder.manifest()).expect("the localised folder packs");
    let packed = IconTheme::read(ResourceBytes::File(packaged.bytes)).expect("the localised package reads");
    let readme = |text: &str| Readme::File(text.to_owned());
    for read in [Read { from: "the folder", theme: &folder }, Read { from: "the package", theme: &packed }] {
        let Read { from, theme } = read;
        assert_eq!(theme.manifest().name_in("de"), "Farbsymbole", "{from}");
        assert_eq!(theme.manifest().description_in("de-DE"), "Deutsche Beschreibung", "{from}");
        assert_eq!(theme.manifest().name_in("fr"), "Color Icons", "{from}");
        assert_eq!(theme.readme_in("de"), readme("# Deutsche Dokumentation"), "{from}");
        assert_eq!(theme.readme_in("de-DE"), readme("# Deutsche Dokumentation"), "{from}");
        assert_eq!(theme.readme_in("fr"), readme("# Base documentation"), "{from}");
    }

    let mut bare = theme_files("localized-test", &[IconId::SketchLine]);
    bare.insert("manifest.ron".to_owned(), manifest.as_bytes().to_vec());
    let no_readme = IconTheme::from_files(&bare).unwrap();
    assert_eq!(no_readme.readme_in("de-DE"), Readme::FromManifest, "a theme without a README read one");
    assert_eq!(no_readme.manifest().name_in("de-DE"), "Farbsymbole", "the page made from the manifest lost its words");
}
