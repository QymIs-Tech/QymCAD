//! A label of a sketch is written by the points the released program laid its text by: each loop of each glyph, every
//! Bezier piece laid as straight pieces in the font's single precision, the same numbers to the last bit. The oracle is
//! the released program run on the same font, strings, heights and origins (`bench-old/src/bin/text_table.rs`, a
//! line a case and a line a loop): `tests/data/text` for the font the program carries, and the tables of other fonts of
//! the machine where they are (`QYMCAD_TEXT_TABLES`, the path of the font on the first line of each), passed over
//! where not. The label the text tool lays ([`label`]) is the loop of straight pieces through those very points.

use qymcad_curve2::Curve;
use qymcad_curve2::text::{TextSpec, flattened, label};
use qymcad_math::{Length, Point2};

/// One case of a table: what is written, at what height, from where, and the loops the released program laid.
struct Case {
    text: String,
    height: f64,
    origin: Point2,
    loops: Vec<String>,
}

/// The cases of a table after its first line.
fn cases(table: &str) -> Vec<Case> {
    let mut out: Vec<Case> = Vec::new();
    for line in table.lines().skip(1) {
        if let Some(rest) = line.strip_prefix("case ") {
            // the string is written in quotes as Rust escapes it, the three numbers after it
            let close = rest.rfind('"').expect("the closing quote");
            let text = unescaped(&rest[1..close]);
            let numbers: Vec<f64> =
                rest[close + 1..].split_whitespace().map(|n| n.parse().expect("a number")).collect();
            out.push(Case {
                text,
                height: numbers[0],
                origin: Point2 { x: numbers[1], y: numbers[2] },
                loops: Vec::new(),
            });
        } else if let Some(points) = line.strip_prefix("loop ") {
            out.last_mut().expect("a case before its loops").loops.push(points.to_string());
        }
    }
    out
}

/// The string of a case as written, its escapes read back: a tab, a quote, a backslash.
fn unescaped(written: &str) -> String {
    written.replace("\\t", "\t").replace("\\\"", "\"").replace("\\\\", "\\")
}

/// The cases of `table` written with the font of `font` where they part from the released loops.
fn parted(font: &[u8], table: &str) -> Vec<String> {
    let mut out = Vec::new();
    for case in cases(table) {
        let spec = TextSpec { font, face: 0, text: &case.text, height: Length::mm(case.height), origin: case.origin };
        let ours: Vec<String> = flattened(&spec)
            .iter()
            .map(|lp| lp.points.iter().map(|p| format!("{} {}", p.x, p.y)).collect::<Vec<_>>().join(" "))
            .collect();
        if ours != case.loops {
            let first =
                ours.iter().zip(&case.loops).position(|(o, r)| o != r).unwrap_or(ours.len().min(case.loops.len()));
            out.push(format!(
                "{:?}: {} loops, released {}; first parting loop {first}",
                case.text,
                ours.len(),
                case.loops.len()
            ));
        }
    }
    out
}

#[test]
fn the_font_the_program_carries_writes_as_released() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
    let font = std::fs::read(format!("{root}/assets/fonts/LiberationSans-Bold.ttf")).expect("the font of the program");
    let table =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/text/LiberationSans-Bold.txt"))
            .expect("the released table");
    assert_eq!(cases(&table).len(), 8, "the cases of the table");
    let parted = parted(&font, &table);
    assert!(parted.is_empty(), "{}", parted.join("\n"));
}

/// THE LABEL THE TEXT TOOL LAYS IS THE RELEASED ONE: every loop a closed run of straight pieces, each starting at a
/// point the released program laid the label by, in its order, the place of the loop's character beside it.
#[test]
fn a_label_is_the_loop_of_lines_through_the_released_points() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
    let font = std::fs::read(format!("{root}/assets/fonts/LiberationSans-Bold.ttf")).expect("the font of the program");
    let table =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/text/LiberationSans-Bold.txt"))
            .expect("the released table");
    let mut failures = Vec::new();
    for case in cases(&table) {
        let spec =
            TextSpec { font: &font, face: 0, text: &case.text, height: Length::mm(case.height), origin: case.origin };
        let laid = match label(&spec) {
            Ok(laid) => laid,
            Err(refusal) => {
                failures.push(format!("{:?}: refused {refusal:?}", case.text));
                continue;
            }
        };
        let ours: Vec<String> = laid
            .iter()
            .map(|lp| {
                let starts: Vec<String> = lp
                    .curves
                    .iter()
                    .map(|c| {
                        if let Curve::Line(piece) = c {
                            format!("{} {}", piece.from.x, piece.from.y)
                        } else {
                            format!("not a line: {c:?}")
                        }
                    })
                    .collect();
                starts.join(" ")
            })
            .collect();
        let characters: Vec<usize> = laid.iter().map(|lp| lp.character).collect();
        let released: Vec<usize> = flattened(&spec).iter().map(|lp| lp.character).collect();
        if ours != case.loops || characters != released {
            failures.push(format!("{:?}: {} loops, released {}", case.text, ours.len(), case.loops.len()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_fonts_of_the_machine_write_as_released() {
    let Ok(folder) = std::env::var("QYMCAD_TEXT_TABLES") else {
        eprintln!("PASSED OVER: no folder of the released text tables (QYMCAD_TEXT_TABLES)");
        return;
    };
    let mut failures = Vec::new();
    let mut tables: Vec<std::path::PathBuf> =
        std::fs::read_dir(&folder).expect("the folder of tables").flatten().map(|e| e.path()).collect();
    tables.sort();
    for path in tables {
        let table = std::fs::read_to_string(&path).expect("the released table");
        let Some(font_path) = table.lines().next().and_then(|l| l.strip_prefix("font ")) else { continue };
        let Ok(font) = std::fs::read(font_path) else {
            eprintln!("PASSED OVER: no font {font_path} on this machine");
            continue;
        };
        failures.extend(parted(&font, &table).into_iter().map(|f| format!("{font_path}: {f}")));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
