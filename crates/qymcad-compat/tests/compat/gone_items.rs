//! A FILE OF SCHEMA 2 THAT NAMES WHAT IS GONE IS BROUGHT UP SOUND: the released program kept a figure of a sketch after
//! its points or curves were deleted, and a tangency after the point its curves touched at was deleted. Over every
//! reference a figure holds - each corner, the centre, the anchor, each side, each diagonal of a rectangle; a curve of
//! a polygon and of a slot - that reference made one that is gone, the figure is left out and said, and the document
//! reads sound; the end of a tangency gone, the tangency stays without it, and an end that stands is kept.

use qymcad_compat::{LeftWhat, upgrade};
use qymcad_doc::{ConstraintKind, DocumentFile, from_file};
use qymcad_ops::OpsSettle;
use qymcad_threads::{ThreadCount, ThreadPool};

use crate::table::EVERY_KIND;

/// One row: what is gone, the text of the fixture it is in, and that text with the reference made one no record holds
/// (900).
struct Row {
    what: &'static str,
    from: &'static str,
    to: &'static str,
}

/// The rectangle of the fixture as written.
const RECTANGLE: &str =
    "(corners: (15, 16, 17, 18), centre: 19, diagonals: Some((44, 45)), anchor: Corner(15))), curves: [40, 41, 42, 43]";

/// Every reference of a figure of the fixture, made one that is gone.
const ROWS: [Row; 14] = [
    Row {
        what: "the first corner",
        from: RECTANGLE,
        to: "(corners: (900, 16, 17, 18), centre: 19, diagonals: Some((44, 45)), anchor: Corner(15))), curves: [40, 41, 42, 43]",
    },
    Row {
        what: "the second corner",
        from: RECTANGLE,
        to: "(corners: (15, 900, 17, 18), centre: 19, diagonals: Some((44, 45)), anchor: Corner(15))), curves: [40, 41, 42, 43]",
    },
    Row {
        what: "the third corner",
        from: RECTANGLE,
        to: "(corners: (15, 16, 900, 18), centre: 19, diagonals: Some((44, 45)), anchor: Corner(15))), curves: [40, 41, 42, 43]",
    },
    Row {
        what: "the fourth corner",
        from: RECTANGLE,
        to: "(corners: (15, 16, 17, 900), centre: 19, diagonals: Some((44, 45)), anchor: Corner(15))), curves: [40, 41, 42, 43]",
    },
    Row {
        what: "the centre",
        from: RECTANGLE,
        to: "(corners: (15, 16, 17, 18), centre: 900, diagonals: Some((44, 45)), anchor: Corner(15))), curves: [40, 41, 42, 43]",
    },
    Row {
        what: "the first diagonal",
        from: RECTANGLE,
        to: "(corners: (15, 16, 17, 18), centre: 19, diagonals: Some((900, 45)), anchor: Corner(15))), curves: [40, 41, 42, 43]",
    },
    Row {
        what: "the second diagonal",
        from: RECTANGLE,
        to: "(corners: (15, 16, 17, 18), centre: 19, diagonals: Some((44, 900)), anchor: Corner(15))), curves: [40, 41, 42, 43]",
    },
    Row {
        what: "the anchor",
        from: RECTANGLE,
        to: "(corners: (15, 16, 17, 18), centre: 19, diagonals: Some((44, 45)), anchor: Corner(900))), curves: [40, 41, 42, 43]",
    },
    Row {
        what: "the first side",
        from: RECTANGLE,
        to: "(corners: (15, 16, 17, 18), centre: 19, diagonals: Some((44, 45)), anchor: Corner(15))), curves: [900, 41, 42, 43]",
    },
    Row {
        what: "the second side",
        from: RECTANGLE,
        to: "(corners: (15, 16, 17, 18), centre: 19, diagonals: Some((44, 45)), anchor: Corner(15))), curves: [40, 900, 42, 43]",
    },
    Row {
        what: "the third side",
        from: RECTANGLE,
        to: "(corners: (15, 16, 17, 18), centre: 19, diagonals: Some((44, 45)), anchor: Corner(15))), curves: [40, 41, 900, 43]",
    },
    Row {
        what: "the fourth side",
        from: RECTANGLE,
        to: "(corners: (15, 16, 17, 18), centre: 19, diagonals: Some((44, 45)), anchor: Corner(15))), curves: [40, 41, 42, 900]",
    },
    Row { what: "a curve of the polygon", from: "curves: [50, 51, 52, 53]", to: "curves: [900, 51, 52, 53]" },
    Row { what: "a curve of the slot", from: "curves: [54, 55]", to: "curves: [54, 900]" },
];

/// One text of the fixture and what replaces it.
#[derive(Clone, Copy)]
struct Edit<'a> {
    from: &'a str,
    to: &'a str,
}

/// The fixture brought up with one text of it replaced.
struct BroughtUp {
    file: DocumentFile,
    /// The figures said left out.
    left: u32,
}

/// The fixture with the text `row.from` replaced by `row.to`, brought up.
fn brought_up(row: &Edit<'_>) -> BroughtUp {
    let Edit { from, to } = *row;
    assert!(EVERY_KIND.contains(from), "GUARD: the fixture holds {from}");
    let text = EVERY_KIND.replacen(from, to, 1);
    let upgraded = upgrade(text.as_bytes(), 2).expect("the file is brought up");
    let left = upgraded
        .note
        .as_ref()
        .and_then(|note| note.left_out.iter().find(|left| left.what == LeftWhat::FigureWithoutCurves))
        .map_or(0, |left| left.count);
    BroughtUp { file: upgraded.file, left }
}

/// The figures of every sketch of `file`.
fn figures(file: &DocumentFile) -> usize {
    file.sketches.values().map(|sketch| sketch.figures.len()).sum()
}

/// Whether `file` reads into a sound document.
fn sound(file: DocumentFile) -> Result<(), String> {
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    from_file(file, &OpsSettle::new(pool.budget())).map(|_| ()).map_err(|error| format!("{error:?}"))
}

#[test]
fn a_figure_with_any_reference_gone_is_left_out_and_the_document_reads_sound() {
    let whole = brought_up(&Edit { from: RECTANGLE, to: RECTANGLE });
    assert_eq!(whole.left, 0, "GUARD: the fixture leaves no figure out");
    let all = figures(&whole.file);
    let mut faults = Vec::new();
    for Row { what, from, to } in ROWS {
        let gone = brought_up(&Edit { from, to });
        let kept = figures(&gone.file);
        if gone.left != 1 || kept + 1 != all {
            faults.push(format!("{what}: {} figures said left out, {kept} of {all} kept", gone.left));
        }
        if let Err(error) = sound(gone.file) {
            faults.push(format!("{what}: not sound: {error}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_tangency_keeps_the_end_its_curves_touch_at_only_while_that_point_stands() {
    let tangency = "near: Some((0.1, 0.2)), end: None)";
    let end_of = |file: &DocumentFile| {
        file.sketches.values().flat_map(|sketch| sketch.constraints.iter()).find_map(|c| {
            if let ConstraintKind::TangentCurves { at_end, .. } = &c.kind { Some(at_end.is_some()) } else { None }
        })
    };
    let gone = brought_up(&Edit { from: tangency, to: "near: Some((0.1, 0.2)), end: Some(900))" });
    assert_eq!(end_of(&gone.file), Some(false), "the tangency stays, without the end that is gone");
    assert_eq!(sound(gone.file), Ok(()));
    let standing = brought_up(&Edit { from: tangency, to: "near: Some((0.1, 0.2)), end: Some(15))" });
    assert_eq!(end_of(&standing.file), Some(true), "an end that stands is kept");
    assert_eq!(sound(standing.file), Ok(()));
}
