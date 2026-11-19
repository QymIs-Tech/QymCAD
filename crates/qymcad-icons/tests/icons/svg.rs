//! The SVG policy by table: each input and the fault it is refused with, and the cleaner held to the checker - what it
//! returns passes, and every fault it is meant to remove is removed.

use qymcad_icons::{SvgFault, SvgUse, check_svg, clean_svg};

/// A good icon to build the cases from.
const GOOD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><path d="M0 0L32 32" stroke="var(--icon-stroke, #000)"/></svg>"#;

/// An SVG and the fault the checker must refuse it with (none: it passes).
pub(crate) struct Case {
    pub(crate) why: &'static str,
    pub(crate) svg: &'static str,
    pub(crate) fault: Option<SvgFault>,
}

#[expect(clippy::too_many_lines, reason = "one table: a row per case of the SVG policy")]
fn cases() -> Vec<Case> {
    vec![
        Case { why: "a good icon", svg: GOOD, fault: None },
        Case {
            why: "a local reference and a local url()",
            svg: r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 8 8"><g clip-path="url(#c)"><use xlink:href="#a"/></g></svg>"##,
            fault: None,
        },
        Case {
            why: "a script",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><script>x()</script></svg>"#,
            fault: Some(SvgFault::ForbiddenElement { name: "script".to_owned() }),
        },
        Case {
            why: "a raster image",
            svg: r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><image href="#a"/></svg>"##,
            fault: Some(SvgFault::RasterImage),
        },
        Case {
            why: "a raster in a data address",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect fill="url(data:image/png;base64,AA)"/></svg>"#,
            fault: Some(SvgFault::RasterImage),
        },
        Case {
            why: "an event handler",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" onload="x()"></svg>"#,
            fault: Some(SvgFault::EventHandler { name: "onload".to_owned() }),
        },
        Case {
            why: "an external link",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><use href="http://x/y.svg#a"/></svg>"#,
            fault: Some(SvgFault::ExternalReference),
        },
        Case {
            why: "xml:base",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" xml:base="http://x/"></svg>"#,
            fault: Some(SvgFault::XmlBase),
        },
        Case {
            why: "editor metadata",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" inkscape:version="1"></svg>"#,
            fault: Some(SvgFault::EditorAttribute { name: "inkscape:version".to_owned() }),
        },
        Case {
            why: "a numbered namespace element",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><ns1:junk/></svg>"#,
            fault: Some(SvgFault::ForbiddenElement { name: "ns1:junk".to_owned() }),
        },
        Case {
            why: "an editor namespace",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:sodipodi="x" viewBox="0 0 8 8"></svg>"#,
            fault: Some(SvgFault::EditorNamespace { name: "xmlns:sodipodi".to_owned() }),
        },
        Case {
            why: "an external stylesheet",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><style>@import "x.css";</style></svg>"#,
            fault: Some(SvgFault::ExternalCss),
        },
        Case {
            why: "a DOCTYPE",
            svg: r#"<!DOCTYPE svg [<!ENTITY a "b">]><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"></svg>"#,
            fault: Some(SvgFault::Doctype),
        },
        Case { why: "no root", svg: "", fault: Some(SvgFault::MissingRoot) },
        Case {
            why: "another root",
            svg: r#"<html viewBox="0 0 8 8"></html>"#,
            fault: Some(SvgFault::RootNotSvg { found: "html".to_owned() }),
        },
        Case {
            why: "no view box",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#,
            fault: Some(SvgFault::MissingViewBox),
        },
        Case {
            why: "a view box of three numbers",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8"></svg>"#,
            fault: Some(SvgFault::BadViewBox),
        },
        Case {
            why: "an empty view box",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 0 8"></svg>"#,
            fault: Some(SvgFault::EmptyViewBox),
        },
        Case {
            why: "a wide icon",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 8"></svg>"#,
            fault: Some(SvgFault::NotSquare),
        },
        Case {
            why: "a token with no fallback",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path fill="var(--icon-stroke)"/></svg>"#,
            fault: Some(SvgFault::TokenWithoutFallback),
        },
        Case {
            why: "a token the program lacks",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path fill="var(--icon-magic, #000)"/></svg>"#,
            fault: Some(SvgFault::UnknownToken { token: "--icon-magic".to_owned() }),
        },
        Case {
            why: "a token not dashed",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path fill="var(icon-stroke, #000)"/></svg>"#,
            fault: Some(SvgFault::TokenNotDashed),
        },
        Case {
            why: "a javascript address",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><a href="javascript:x()"/></svg>"#,
            fault: Some(SvgFault::Script),
        },
    ]
}

#[test]
fn every_case_is_checked_to_its_verdict() {
    for case in cases() {
        let verdict = check_svg(case.svg.as_bytes(), SvgUse::Icon).err().map(|problem| problem.fault);
        assert_eq!(verdict, case.fault, "{}", case.why);
    }
    let wide = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 8"></svg>"#;
    assert!(check_svg(wide.as_bytes(), SvgUse::Artwork).is_ok(), "artwork need not be square");
    let big = format!("{}{}", &GOOD[..GOOD.len() - 6], " ".repeat(600 * 1024) + "</svg>");
    assert!(matches!(check_svg(big.as_bytes(), SvgUse::Icon).map_err(|p| p.fault), Err(SvgFault::TooBig { .. })));
}

#[test]
fn a_fault_is_placed_at_its_line_and_column() {
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 8 8\">\n  <script/>\n</svg>";
    let problem = check_svg(svg.as_bytes(), SvgUse::Icon).unwrap_err();
    assert_eq!(problem.line, 2);
    assert_eq!(problem.column, 3);
}

#[test]
fn what_the_cleaner_returns_passes_the_checker() {
    for case in cases() {
        match clean_svg(case.svg.as_bytes()) {
            Ok(cleaned) => assert!(
                check_svg(&cleaned, SvgUse::Icon).is_ok(),
                "{}: the cleaner returned a file the checker refuses",
                case.why
            ),
            Err(_) => assert!(case.fault.is_some(), "{}: a good file was refused by the cleaner", case.why),
        }
    }
}

#[test]
fn the_cleaner_removes_every_fault_it_is_meant_to_remove() {
    let removable = [
        "a script",
        "a raster image",
        "an event handler",
        "an external link",
        "xml:base",
        "editor metadata",
        "a numbered namespace element",
        "an editor namespace",
        "a DOCTYPE",
        "a raster in a data address",
    ];
    for case in cases().into_iter().filter(|case| removable.contains(&case.why)) {
        let cleaned = clean_svg(case.svg.as_bytes()).unwrap_or_else(|problem| panic!("{}: {problem:?}", case.why));
        assert!(check_svg(&cleaned, SvgUse::Icon).is_ok(), "{}", case.why);
    }
    for case in cases().into_iter().filter(|case| ["a wide icon", "no view box"].contains(&case.why)) {
        assert!(clean_svg(case.svg.as_bytes()).is_err(), "{}: the cleaner guessed a repair", case.why);
    }
}
