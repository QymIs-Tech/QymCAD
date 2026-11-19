//! IGES AS A DRAWING: every kind of curve a drawing is made of, read where it is drawn.
//!
//! The files are built here, by hand, in the fixed columns IGES is written in - so each case says exactly which
//! entity it is about.

use std::fmt::Write as _;

use qymcad_curve2::Curve;
use qymcad_io::{DrawingCurves, FormatId, LeftOutWhy, Shown};
use qymcad_phrase::{Phrase, key};

use crate::drawing::{arc, at, circle, data, left_for, left_type, lines, near, sorted_lines};

/// One entity: its IGES type, form, status (eight digits), the directory entry of its transform (0 for none) and its
/// parameters without the type and the terminator. Directory entries are numbered 1, 3, 5... in this order.
struct E {
    typ: u32,
    form: u32,
    status: &'static str,
    matrix: usize,
    params: String,
}

/// An entity of form 0.
fn e(typ: u32, status: &'static str, matrix: usize, params: &str) -> E {
    E { typ, form: 0, status, matrix, params: params.to_owned() }
}

/// The unit a file names: its flag and its name.
struct Unit {
    flag: u32,
    name: &'static str,
}

const MM: Unit = Unit { flag: 2, name: "MM" };

fn iges(unit: &Unit, ents: &[E]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{:<72}S{:>7}", "a drawing for the check", 1);
    let g = format!(
        "1H,,1H;,5Hcheck,9Hcheck.igs,5Hcheck,5Hcheck,32,38,6,308,15,5Hcheck,1.,{},{}H{},1,0.1,15H20260913.000000,0.001,\
         1000.,5Hcheck,5Hcheck,11,0,15H20260913.000000;",
        unit.flag,
        unit.name.len(),
        unit.name
    );
    let gl: Vec<String> = g.as_bytes().chunks(72).map(|c| String::from_utf8_lossy(c).into_owned()).collect();
    for (k, l) in gl.iter().enumerate() {
        let _ = writeln!(out, "{:<72}G{:>7}", l, k + 1);
    }
    let (mut d, mut p) = (String::new(), String::new());
    let mut pseq = 1;
    for (i, ent) in ents.iter().enumerate() {
        let de = 2 * i + 1;
        let record = format!("{},{};", ent.typ, ent.params);
        let chunks: Vec<String> =
            record.as_bytes().chunks(64).map(|c| String::from_utf8_lossy(c).into_owned()).collect();
        let (typ, matrix, status) = (ent.typ, ent.matrix, ent.status);
        let _ = writeln!(d, "{typ:>8}{pseq:>8}{:>8}{:>8}{:>8}{:>8}{matrix:>8}{:>8}{status:>8}D{de:>7}", 0, 0, 0, 0, 0);
        let _ = writeln!(
            d,
            "{typ:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:>7}",
            0,
            0,
            chunks.len(),
            ent.form,
            "",
            "",
            "",
            0,
            de + 1
        );
        for c in &chunks {
            let _ = writeln!(p, "{c:<64}{de:>8}P{pseq:>7}");
            pseq += 1;
        }
    }
    out.push_str(&d);
    out.push_str(&p);
    let _ = writeln!(out, "S{:>7}G{:>7}D{:>7}P{:>7}{:<40}T{:>7}", 1, gl.len(), 2 * ents.len(), pseq - 1, "", 1);
    out
}

fn read(text: impl AsRef<[u8]>) -> Result<DrawingCurves, Phrase> {
    crate::drawing::read(FormatId::Iges, text.as_ref())
}

/// visible, independent, geometry
const TOP: &str = "00000000";
/// a member of a subfigure: dependent, not drawn on its own
const PART: &str = "00020000";

/// A quarter turn about Z, as the twelve numbers of a transform (124).
const QUARTER: &str = "0.,-1.,0.,0.,1.,0.,0.,0.,0.,0.,1.,0.";

/// A LINE, AN ARC, A CIRCLE AND A CLOSED POLYLINE come in as a line, an arc, a circle and four lines.
#[test]
fn lines_arcs_circles_and_polylines_come_in_as_drawn() {
    let text = iges(
        &MM,
        &[
            e(110, TOP, 0, "0.,0.,0.,10.,0.,0."),
            e(100, TOP, 0, "0.,0.,0.,5.,0.,0.,5."),
            e(100, TOP, 0, "0.,20.,0.,23.,0.,23.,0."),
            E { form: 63, ..e(106, TOP, 0, "1,4,0.,30.,0.,40.,0.,40.,10.,30.,10.") },
        ],
    );
    let d = read(&text).expect("the drawing reads");
    assert_eq!(d.curves.len(), 7, "a line, an arc, a circle and a closed four-sided polyline: {:?}", d.curves);
    let quarter = d.curves.get(1).and_then(arc);
    assert!(
        quarter.is_some_and(|a| near(a.a, [5.0, 0.0]) && near(a.b, [0.0, 5.0]) && near(a.centre, [0.0, 0.0]) && a.ccw),
        "the arc: {quarter:?}"
    );
    let round = d.curves.get(2).and_then(circle);
    assert!(
        round.is_some_and(|c| near(c.centre, [20.0, 0.0]) && (c.radius - 3.0).abs() < 1e-9),
        "the circle: {round:?}"
    );
    assert!(lines(&d.curves).contains(&[30.0, 10.0, 30.0, 0.0]), "a closed polyline (form 63) did not close");
    assert!(d.shown == Shown::Placed && left_for(&d, LeftOutWhy::NotRead).is_empty());
}

/// A FILE IN MICRONS COMES IN IN MILLIMETRES - the unit is the file's word, not ours.
#[test]
fn a_file_in_microns_comes_in_in_millimetres() {
    let text = iges(&Unit { flag: 9, name: "UM" }, &[e(110, TOP, 0, "0.,0.,0.,1000.,0.,0.")]);
    let d = read(&text).expect("reads");
    assert_eq!(lines(&d.curves), vec![[0.0, 0.0, 1.0, 0.0]], "1000 um is 1 mm");
}

/// SUBFIGURES ARE PLACED WHERE THEIR INSTANCES SAY: once scaled by an instance, three times by an array - and the
/// definition itself is not drawn at its own place.
#[test]
fn subfigures_are_placed_where_their_instances_say() {
    let text = iges(
        &MM,
        &[
            e(110, PART, 0, "0.,0.,0.,1.,0.,0."),
            e(308, "00020201", 0, "0,4Hunit,1,1"),
            e(408, TOP, 0, "3,100.,0.,0.,2."),
            e(412, TOP, 0, "3,1.,0.,50.,0.,3,1,10.,0.,0.,0"),
        ],
    );
    let d = read(&text).expect("reads");
    let mut got = lines(&d.curves);
    got.sort_by(|a, b| (a[1], a[0]).partial_cmp(&(b[1], b[0])).expect("numbers"));
    assert_eq!(
        got,
        vec![[100.0, 0.0, 102.0, 0.0], [0.0, 50.0, 1.0, 50.0], [10.0, 50.0, 11.0, 50.0], [20.0, 50.0, 21.0, 50.0]]
    );
}

/// A LIBRARY PLACES NOTHING: its cells are shown, and it says so - not the parts the cells are made of.
#[test]
fn a_library_shows_its_cells_and_says_so() {
    let text = iges(
        &MM,
        &[
            e(110, PART, 0, "0.,0.,0.,1.,0.,0."),
            e(308, "00020201", 0, "0,4Hpart,1,1"),
            e(408, PART, 0, "3,5.,0.,0."),
            e(308, "00020201", 0, "1,4Hcell,1,5"),
        ],
    );
    let d = read(&text).expect("reads");
    assert_eq!(d.shown, Shown::DefinitionsOnly, "a file of definitions was not told apart from a drawing");
    assert_eq!(lines(&d.curves), vec![[5.0, 0.0, 6.0, 0.0]], "the cell, with its part in place, and nothing else");
}

/// A TRANSFORM MOVES WHAT IT CARRIES; a turn or a mirror keeps an arc an arc, and a mirror turns it round.
#[test]
fn a_transform_moves_what_it_carries_and_keeps_arcs_arcs() {
    let text = iges(
        &MM,
        &[
            e(124, "00010000", 0, "1.,0.,0.,5.,0.,1.,0.,7.,0.,0.,1.,0."),
            e(110, TOP, 1, "0.,0.,0.,10.,0.,0."),
            e(124, "00010000", 0, "0.,-1.,0.,0.,1.,0.,0.,0.,0.,0.,1.,0."),
            e(100, TOP, 5, "0.,0.,0.,5.,0.,0.,5."),
            e(124, "00010000", 0, "-1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0."),
            e(100, TOP, 9, "0.,0.,0.,5.,0.,0.,5."),
        ],
    );
    let d = read(&text).expect("reads");
    assert_eq!(lines(&d.curves), vec![[5.0, 7.0, 15.0, 7.0]], "the shifted line");
    let turned = d.curves.get(1).and_then(arc);
    assert!(
        turned.is_some_and(|a| near(a.a, [0.0, 5.0]) && near(a.b, [-5.0, 0.0]) && a.ccw),
        "the turned arc: {turned:?}"
    );
    let mirrored = d.curves.get(2).and_then(arc);
    assert!(
        mirrored.is_some_and(|a| (a.a.x + 5.0).abs() < 1e-9 && (a.b.y - 5.0).abs() < 1e-9 && !a.ccw),
        "the mirrored arc: {mirrored:?}"
    );
}

/// A SPLINE IS LAID AS A SPLINE ALONG ITS CURVE: a rational quarter circle comes in as one spline of the sketch, on its
/// radius within 0.001 mm, from its start to its end.
#[test]
fn a_rational_spline_stays_on_its_circle() {
    let w = std::f64::consts::FRAC_1_SQRT_2;
    let params = format!("2,2,1,0,0,0,0.,0.,0.,1.,1.,1.,1.,{w},1.,5.,0.,0.,5.,5.,0.,0.,5.,0.,0.,1.,0.,0.,1.");
    let d = read(iges(&MM, &[e(126, TOP, 0, &params)])).expect("reads");
    let [c @ Curve::Spline(_)] = d.curves.as_slice() else { panic!("a quarter circle came in as {:?}", d.curves) };
    let off =
        (0..=1000).map(|k| at(c, f64::from(k) / 1000.0)).map(|q| (q.x.hypot(q.y) - 5.0).abs()).fold(0.0, f64::max);
    assert!(off < 1e-3, "the spline stands up to {off:.5} off its circle");
    assert!(
        near(at(c, 0.0), [5.0, 0.0]) && near(at(c, 1.0), [0.0, 5.0]),
        "the spline does not run from (5, 0) to (0, 5)"
    );
}

/// NOTES AND DIMENSIONS ARE COUNTED, NOT DRAWN - and a file of nothing else is refused by name.
#[test]
fn notes_are_counted_and_a_file_of_nothing_is_refused() {
    let note = || e(212, TOP, 0, "1,5,1.,1.,0.,0.,0,0,0.,0.,0.,5Hnote.");
    let d = read(iges(&MM, &[note(), e(110, TOP, 0, "0.,0.,0.,1.,0.,0.")])).expect("reads");
    assert_eq!(left_for(&d, LeftOutWhy::NotRead), vec![left_type(212, 1, LeftOutWhy::NotRead)], "the note");
    assert_eq!(d.curves.len(), 1);
    assert_eq!(read(iges(&MM, &[note()])).err(), Some(Phrase::new(key!("io-iges-no-curves"))));
    assert_eq!(read("not an IGES file\n").err(), Some(Phrase::new(key!("io-iges-not-iges"))));
}

/// A NETWORK SUBFIGURE INSTANCE (420) IS MOVED BY ITS PARAMETERS 2-4 AND SCALED BY 5-7 (IGES 5.3, 4.140), as a singular
/// one (408) is by 2-4 and 5. `net420.igs`: the line (0,0)-(10,0) of a 320 placed at (100,50) twice its size, beside an
/// independent line (100,40)-(120,40). Reported behaviour: the instance came in from (2,2) to (1002,2).
#[test]
fn a_network_instance_is_moved_by_its_translation_and_scaled_by_its_scale() {
    let want = vec![[100.0, 40.0, 120.0, 40.0], [100.0, 50.0, 120.0, 50.0]];
    assert_eq!(sorted_lines(&data(FormatId::Iges, "net420.igs").curves), want, "the 420 instance");
    assert_eq!(
        sorted_lines(&data(FormatId::Iges, "sub408.igs").curves),
        want,
        "the 408 instance of the same placement"
    );
    // only XS given: YS and ZS are XS, not 1
    let text = iges(
        &MM,
        &[
            e(110, PART, 0, "0.,0.,0.,10.,10.,0."),
            e(320, "00000200", 0, "0,4HCELL,1,1,0,1HC,0,0"),
            e(420, TOP, 0, "3,100.,50.,0.,2."),
        ],
    );
    let d = read(&text).expect("reads");
    assert_eq!(sorted_lines(&d.curves), vec![[100.0, 50.0, 120.0, 70.0]], "a 420 with only XS given");
}

/// A RECTANGULAR ARRAY (412) DRAWS WHAT ITS DO/DON'T LIST SAYS (IGES 5.3, 4.136). `arr412.igs`: the line (0,0)-(4,0) in
/// three columns 10 apart from (100,0), DON'T position 2. Reported behaviour: all three copies came in.
#[test]
fn a_rectangular_array_draws_what_its_do_dont_list_says() {
    let got = sorted_lines(&data(FormatId::Iges, "arr412.igs").curves);
    assert_eq!(got, vec![[100.0, 0.0, 104.0, 0.0], [120.0, 0.0, 124.0, 0.0]], "DON'T position 2 of three");
    let array = |list: &str| {
        let params = format!("1,1.,100.,0.,0.,2,2,10.,20.,0.,{list}");
        let text = iges(&MM, &[e(110, "00010000", 0, "0.,0.,0.,4.,0.,0."), e(412, TOP, 0, &params)]);
        sorted_lines(&read(&text).expect("reads").curves)
    };
    // positions 1 (100,0), 2 (100,20), 3 (110,0), 4 (110,20): up the first column, then up the second
    assert_eq!(array("1,0,2"), vec![[100.0, 20.0, 104.0, 20.0]], "DO position 2");
    assert_eq!(array("2,1,1,4"), vec![[100.0, 20.0, 104.0, 20.0], [110.0, 0.0, 114.0, 0.0]], "DON'T positions 1 and 4");
    let all = vec![
        [100.0, 0.0, 104.0, 0.0],
        [100.0, 20.0, 104.0, 20.0],
        [110.0, 0.0, 114.0, 0.0],
        [110.0, 20.0, 114.0, 20.0],
    ];
    assert_eq!(array("0"), all, "an empty list: all");
}

/// AN INSTANCE'S OWN MATRIX TURNS WHAT IT PLACES, NOT WHERE IT STANDS (IGES 5.3, 3.6.2) - for a 408, a 420 and the
/// corner of a 412 alike. Reported behaviour: the quarter turn swung the position too, the line at (0,100)-(0,110).
#[test]
fn an_instance_is_turned_by_its_own_matrix_where_it_stands() {
    let got = sorted_lines(&data(FormatId::Iges, "rot408.igs").curves);
    assert_eq!(got, vec![[90.0, -5.0, 110.0, -5.0], [100.0, 0.0, 100.0, 10.0]], "the 408");
    let text = iges(
        &MM,
        &[
            e(124, "00010000", 0, QUARTER),
            e(110, PART, 0, "0.,0.,0.,10.,0.,0."),
            e(320, "00000200", 0, "0,4HCELL,1,3,0,1HC,0,0"),
            e(420, TOP, 1, "5,100.,0.,0.,1."),
        ],
    );
    assert_eq!(sorted_lines(&read(&text).expect("reads").curves), vec![[100.0, 0.0, 100.0, 10.0]], "the 420");
    let text = iges(
        &MM,
        &[
            e(124, "00010000", 0, QUARTER),
            e(110, "00010000", 0, "0.,0.,0.,4.,0.,0."),
            e(412, TOP, 1, "3,1.,100.,0.,0.,2,1,10.,0.,0.,0"),
        ],
    );
    let want = vec![[100.0, 0.0, 100.0, 4.0], [110.0, 0.0, 110.0, 4.0]];
    assert_eq!(sorted_lines(&read(&text).expect("reads").curves), want, "the 412");
}

/// A MEMBER OF A GROUP IS DRAWN: subordinate switch 02, logically dependent, exists alone and is only gathered by a 402
/// (IGES 5.3, 2.2.4.4.9.2). Reported behaviour: only the line at y 0 came in, and nothing was said.
#[test]
fn a_member_of_a_group_is_drawn() {
    let want = vec![[0.0, 0.0, 50.0, 0.0], [0.0, 20.0, 50.0, 20.0], [0.0, 40.0, 50.0, 40.0]];
    assert_eq!(sorted_lines(&data(FormatId::Iges, "group402.igs").curves), want, "the grouped lines");
    let grouped = "00020000";
    let text = iges(
        &MM,
        &[
            e(110, grouped, 0, "0.,0.,0.,50.,0.,0."),
            e(110, grouped, 0, "0.,20.,0.,50.,20.,0."),
            E { form: 1, ..e(402, TOP, 0, "2,1,3") },
        ],
    );
    let d = read(&text).expect("a drawing of grouped lines reads");
    assert_eq!(
        sorted_lines(&d.curves),
        vec![[0.0, 0.0, 50.0, 0.0], [0.0, 20.0, 50.0, 20.0]],
        "every line in the group"
    );
    assert_eq!(d.shown, Shown::Placed, "grouped lines are not a library");
}

/// A SPLINE WHOSE COUNTS MAKE NO CURVE IS LEFT OUT AND NAMED, the rest comes in (IGES 5.3, 4.23). Found: K = 0 under
/// M = 3 panicked in the reading, and a list too short for its K or an empty range was dropped with no word.
#[test]
fn a_spline_whose_counts_make_no_curve_is_left_out_and_named() {
    let cases = [
        e(126, TOP, 0, "0,3,0,0,1,0,0.,0.,0.,1.,1.,1.,0.,0.,0.,0.,1."),
        e(126, TOP, 0, "1000,1,0,0,1,0,0.,0.,1.,1."),
        e(126, TOP, 0, "1,1,0,0,1,0,0.,0.,1.,1.,1.,1.,0.,0.,0.,10.,0.,0.,1.,1."),
    ];
    let mut failures = Vec::new();
    for (k, bad) in cases.into_iter().enumerate() {
        let text = iges(&MM, &[e(110, TOP, 0, "0.,0.,0.,10.,0.,0."), bad]);
        match std::panic::catch_unwind(|| read(&text)) {
            Ok(Ok(d))
                if sorted_lines(&d.curves) == vec![[0.0, 0.0, 10.0, 0.0]]
                    && d.curves.len() == 1
                    && left_for(&d, LeftOutWhy::Invalid) == vec![left_type(126, 1, LeftOutWhy::Invalid)] => {}
            Ok(Ok(d)) => failures.push(format!("case {k}: curves {:?}, left out {:?}", d.curves, d.left_out)),
            Ok(Err(e)) => failures.push(format!("case {k}: refused {e:?}")),
            Err(_) => failures.push(format!("case {k}: the reading panicked")),
        }
    }
    assert!(failures.is_empty(), "a spline that makes no curve was not left out by name:\n{}", failures.join("\n"));
}
