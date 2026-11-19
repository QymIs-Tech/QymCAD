//! A CURVE OF A DRAWING WHOSE NUMBER IS NOT A FINITE NUMBER IS LEFT OUT AND NAMED, in DXF and in an IGES drawing.
//!
//! Both readers take `nan`, `inf` and `1e400` (IGES `1.D400`) as numbers. Reported behaviour: a DXF LINE at x = nan
//! came into the sketch as a NaN point and a line, with no word; a LINE at x = inf panicked further on, in the weld of
//! the sketch's ends. Such an entity is not drawn and is counted by its kind among the invalid ones - the rest of the
//! drawing comes in.

use qymcad_io::{DrawingCurves, FormatId, LeftOutWhy};

use crate::drawing::{all_finite, left, left_for, left_type, lines, read};

/// Whether the sound line (0,0)-(10,0) came in.
fn sound(d: &DrawingCurves) -> bool {
    lines(&d.curves).contains(&[0.0, 0.0, 10.0, 0.0])
}

/// A DXF of one sound LINE (0,0)-(10,0) and the entity `bad`, written as group codes.
fn dxf(bad: &str) -> String {
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0.0\n20\n\
         0.0\n30\n0.0\n11\n10.0\n21\n0.0\n31\n0.0\n{bad}0\nENDSEC\n0\nEOF\n"
    )
}

/// One case: the file's name, the entity whose number is not a number, and the kind it is named by.
struct Case {
    name: &'static str,
    bad: String,
    kind: &'static str,
}

#[test]
fn a_dxf_entity_whose_number_is_not_a_number_is_left_out_and_named() {
    let line = |x: &str| format!("0\nLINE\n8\n0\n10\n{x}\n20\n0.0\n30\n0.0\n11\n5.0\n21\n5.0\n31\n0.0\n");
    let lw = |x: &str, bulge: &str| {
        format!(
            "0\nLWPOLYLINE\n100\nAcDbEntity\n8\n0\n100\nAcDbPolyline\n90\n3\n70\n0\n10\n0.0\n20\n20.0\n42\n{bulge}\n10\n\
             {x}\n20\n20.0\n10\n20.0\n20\n30.0\n"
        )
    };
    let cases = [
        Case { name: "line-nan", bad: line("nan"), kind: "LINE" },
        Case { name: "line-inf", bad: line("inf"), kind: "LINE" },
        Case { name: "line-1e400", bad: line("1e400"), kind: "LINE" },
        Case { name: "polyline-nan", bad: lw("nan", "0.0"), kind: "LWPOLYLINE" },
        Case { name: "polyline-bulge-nan", bad: lw("10.0", "nan"), kind: "LWPOLYLINE" },
        Case {
            name: "circle-nan",
            bad: "0\nCIRCLE\n8\n0\n10\n20.0\n20\n20.0\n30\n0.0\n40\nnan\n".into(),
            kind: "CIRCLE",
        },
        Case {
            name: "arc-inf",
            bad: "0\nARC\n8\n0\n10\ninf\n20\n0.0\n30\n0.0\n40\n5.0\n50\n0.0\n51\n90.0\n".into(),
            kind: "ARC",
        },
        Case {
            name: "ellipse-nan",
            bad: "0\nELLIPSE\n100\nAcDbEntity\n8\n0\n100\nAcDbEllipse\n10\n0.0\n20\nnan\n30\n0.0\n11\n20.0\n21\n0.0\n\
                  31\n0.0\n40\n0.5\n41\n0.0\n42\n6.283185307179586\n"
                .into(),
            kind: "ELLIPSE",
        },
    ];
    let mut failures = Vec::new();
    for case in cases {
        let got = read(FormatId::Dxf, dxf(&case.bad).as_bytes()).expect("the drawing reads");
        if !all_finite(&got.curves)
            || !sound(&got)
            || left_for(&got, LeftOutWhy::Invalid) != vec![left(case.kind, 1, LeftOutWhy::Invalid)]
        {
            failures.push(format!("{}: curves {:?}, left out {:?}", case.name, got.curves, got.left_out));
        }
    }
    assert!(failures.is_empty(), "a number that is not a number came in, or was not named:\n{}", failures.join("\n"));
}

/// One IGES entity: the name of its case, its type, its form and its parameters without the type and the terminator.
struct Igs {
    name: &'static str,
    typ: u32,
    form: u32,
    params: &'static str,
}

/// An IGES drawing of one sound line (0,0)-(10,0) and the entity `bad`, in the fixed columns IGES is written in.
fn iges(bad: &Igs) -> String {
    let g = "1H,,1H;,1Hc,1Hc,1Hc,1Hc,32,38,6,308,15,1Hc,1.,2,2HMM;";
    let ents = [&Igs { name: "sound", typ: 110, form: 0, params: "0.,0.,0.,10.,0.,0." }, bad];
    let mut out = vec![format!("{:<72}S{:>7}", "a drawing for the check", 1), format!("{g:<72}G{:>7}", 1)];
    let mut p = Vec::new();
    for (i, e) in ents.iter().enumerate() {
        let de = 2 * i + 1;
        out.push(format!(
            "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:>7}",
            e.typ,
            p.len() + 1,
            0,
            0,
            0,
            0,
            0,
            0,
            "00000000",
            de
        ));
        out.push(format!(
            "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:>7}",
            e.typ,
            0,
            0,
            1,
            e.form,
            "",
            "",
            "",
            0,
            de + 1
        ));
        p.push(format!("{:<64}{:>8}P{:>7}", format!("{},{};", e.typ, e.params), de, p.len() + 1));
    }
    let n = p.len();
    out.extend(p);
    out.push(format!("S{:>7}G{:>7}D{:>7}P{:>7}{:<40}T{:>7}", 1, 1, 2 * n, n, "", 1));
    out.join("\n") + "\n"
}

#[test]
fn an_iges_entity_whose_number_is_not_a_number_is_left_out_and_named() {
    let cases = [
        Igs { name: "line-nan", typ: 110, form: 0, params: "NaN,0.,0.,5.,5.,0." },
        Igs { name: "line-inf", typ: 110, form: 0, params: "inf,0.,0.,5.,5.,0." },
        Igs { name: "line-1d400", typ: 110, form: 0, params: "1.D400,0.,0.,5.,5.,0." },
        Igs { name: "arc-nan", typ: 100, form: 0, params: "0.,NaN,0.,5.,0.,0.,5." },
        Igs { name: "polyline-nan", typ: 106, form: 11, params: "1,3,0.,0.,20.,NaN,20.,10.,30." },
        Igs {
            name: "spline-nan",
            typ: 126,
            form: 0,
            params: "1,1,0,0,1,0,0.,0.,1.,1.,1.,1.,0.,30.,0.,NaN,40.,0.,0.,1.",
        },
    ];
    let mut failures = Vec::new();
    for bad in &cases {
        let got = read(FormatId::Iges, iges(bad).as_bytes()).expect("the drawing reads");
        let named = left_for(&got, LeftOutWhy::Invalid) == vec![left_type(bad.typ, 1, LeftOutWhy::Invalid)];
        if !all_finite(&got.curves) || !sound(&got) || !named {
            failures.push(format!("{}: curves {:?}, left out {:?}", bad.name, got.curves, got.left_out));
        }
    }
    assert!(failures.is_empty(), "a number that is not a number came in, or was not named:\n{}", failures.join("\n"));
}
