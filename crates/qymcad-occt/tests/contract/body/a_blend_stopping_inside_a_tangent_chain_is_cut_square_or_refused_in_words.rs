//! A BLEND STOPPING INSIDE A TANGENT CHAIN IS CUT SQUARE OR REFUSED IN WORDS, never landed unsound: on a slot - two
//! lines y = +-5 from x 0 to 20 and two half circles R5 about (20, 0) and (0, 0), a prism 10 high - the top rim's
//! pieces rounded R1 and bevelled 1 with the edges picked only, each piece set (a line, both lines, an arc, a line and
//! an arc, line-arc-line, arc-line-arc, all four) takes off the section times its length (Pappus round an arc: the
//! section times the turn times the radius less the distance of its centre of mass in from the face, 0.2234 r of a
//! rounding, d/3 of a bevel) - its ends cut square by a plane across the spine; the faces of the rim meet at 90 deg all
//! along it, so no piece set is refused (a chain of a varying angle is, in the table of refusals). The same on a
//! rounded rectangle - a block 40 x 30 x 10, its upright edges rounded R5 - the rim of its top four lines and four
//! quarter circles: a line, an arc, a line and its arc, two lines apart, line-arc-line, every piece. Reported
//! behaviour: a stop on a line ran out past its vertex (+0.086 r^3 an end), a stop on an arc failed ("Path failed"),
//! the bevel refused with no words.

use std::f64::consts::PI;

use qymcad_curve2::{Arc2, Curve, Segment2, Sweep};
use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, Combine, EdgeChoice, FilletAsk, FilletCorner,
    FilletRadius, FilletSection, Intent, NameId, Question, Validity, Work,
};
use qymcad_math::{Angle, Length, Point2, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};
use crate::contract::kit::{prism, wire};

/// The slot, or the rounded rectangle.
const BODY: u64 = 1;
/// The blend.
const OUT: u64 = 2;
/// The block the rounded rectangle is rounded from.
const BLOCK_UNROUNDED: u64 = 3;
/// How near what a blend takes off stands to the drawing, mm^3: the drawing is worked out to the fourth decimal.
const WITHIN: f64 = 1e-4;

/// The middles of the pieces of the top rim of the slot.
const LOW: Point3 = Point3 { x: 10.0, y: -5.0, z: 10.0 };
const RIGHT: Point3 = Point3 { x: 25.0, y: 0.0, z: 10.0 };
const HIGH: Point3 = Point3 { x: 10.0, y: 5.0, z: 10.0 };
const LEFT: Point3 = Point3 { x: -5.0, y: 0.0, z: 10.0 };

/// The blend of a row.
#[derive(Clone, Copy, Debug)]
enum Blend {
    /// Rounded R1.
    Round,
    /// Bevelled 1.
    Bevel,
}

/// A row: the pieces picked, what it is, and what a rounding R1 and a bevel 1 of them take off, mm^3.
struct Row {
    what: &'static str,
    at: Vec<Point3>,
    round: f64,
    bevel: f64,
}

/// The slot laid as a prism 10 high.
pub(crate) fn slot() -> Work {
    let half = |centre: Point2, start: f64| {
        Curve::Round(Arc2 {
            centre,
            radius: 5.0,
            start: Angle::degrees(start),
            sweep: Sweep::Part(Angle::degrees(180.0)),
        })
    };
    let outline = [
        Curve::Line(Segment2 { from: Point2 { x: 0.0, y: -5.0 }, to: Point2 { x: 20.0, y: -5.0 } }),
        half(Point2 { x: 20.0, y: 0.0 }, -90.0),
        Curve::Line(Segment2 { from: Point2 { x: 20.0, y: 5.0 }, to: Point2 { x: 0.0, y: 5.0 } }),
        half(Point2 { x: 0.0, y: 0.0 }, 90.0),
    ];
    prism(wire(&outline, &[]), 10.0, Combine::NewBody)
}

/// The work of `blend` of `edges`, the edges picked only.
fn work_of(blend: Blend, edges: Vec<NameId>) -> Work {
    let edges = EdgeChoice::Named { edges };
    match blend {
        Blend::Round => Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges,
            radius: FilletRadius::Constant { radius: Length::mm(1.0) },
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section: FilletSection::Circular,
            turned: Vec::new(),
        }),
        Blend::Bevel => Work::Chamfer(ChamferAsk {
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges,
            size: ChamferSize::Equal { leg: Length::mm(1.0) },
            sets: Vec::new(),
            turned: Vec::new(),
            chain: ChainReach::Asked,
            corner: ChamferCorner::Flat,
            partial: qymcad_kernel_port::FilletPartial::Whole,
            spans: Vec::new(),
        }),
    }
}

#[test]
fn every_piece_of_a_tangent_rim_blended_alone_is_cut_square_at_its_stops_or_refused_in_words() {
    // what a rounding R1 and a bevel 1 take off: along a line of 20, and round a half circle of R5
    let round = 1.0 - PI / 4.0;
    let line = |section: f64| section * 20.0;
    let arc = |section: f64, inward: f64| section * PI * (5.0 - inward);
    let r_line = line(round);
    let r_arc = arc(round, 0.2234);
    let d_line = line(0.5);
    let d_arc = arc(0.5, 1.0 / 3.0);
    let rows = [
        Row { what: "a line", at: vec![LOW], round: r_line, bevel: d_line },
        Row { what: "both lines", at: vec![LOW, HIGH], round: 2.0 * r_line, bevel: 2.0 * d_line },
        Row { what: "an arc", at: vec![RIGHT], round: r_arc, bevel: d_arc },
        Row { what: "a line and an arc", at: vec![LOW, RIGHT], round: r_line + r_arc, bevel: d_line + d_arc },
        Row {
            what: "line, arc, line",
            at: vec![LOW, RIGHT, HIGH],
            round: 2.0 * r_line + r_arc,
            bevel: 2.0 * d_line + d_arc,
        },
        Row {
            what: "arc, line, arc",
            at: vec![RIGHT, HIGH, LEFT],
            round: r_line + 2.0 * r_arc,
            bevel: d_line + 2.0 * d_arc,
        },
        Row {
            what: "all four",
            at: vec![LOW, RIGHT, HIGH, LEFT],
            round: 2.0 * (r_line + r_arc),
            bevel: 2.0 * (d_line + d_arc),
        },
    ];
    let faults = blended(&rows, |k| {
        k.apply(Ask::new_body(BODY, slot())).expect("the slot");
    });
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The rounded rectangle: a block 40 x 30 x 10, its four upright edges rounded R5, as [`BODY`].
fn rounded_rectangle(k: &mut Kernel) {
    let block = block_at(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(BLOCK_UNROUNDED, block)).expect("the block");
    let corners = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 40.0, y: 0.0 },
        Point2 { x: 40.0, y: 30.0 },
        Point2 { x: 0.0, y: 30.0 },
    ];
    let uprights = corners.map(|corner| k.edge(BLOCK_UNROUNDED, Point3 { x: corner.x, y: corner.y, z: 5.0 }));
    let round = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: uprights.to_vec() },
        radius: FilletRadius::Constant { radius: Length::mm(5.0) },
        chain: ChainReach::Asked,
        corner: FilletCorner::Ball,
        section: FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: BODY, from: BLOCK_UNROUNDED }, round, Intent::ChangesFaces)).expect("the uprights");
}

/// Each row of `rows` rounded R1 and bevelled 1 on the body `build` lays as [`BODY`]: every stop cut square, the
/// body sound, what it takes off against the drawing; the faults.
fn blended(rows: &[Row], build: impl Fn(&mut Kernel)) -> Vec<String> {
    let mut faults = Vec::new();
    for row in rows {
        for blend in [Blend::Round, Blend::Bevel] {
            let want = match blend {
                Blend::Round => row.round,
                Blend::Bevel => row.bevel,
            };
            let mut k = Kernel::new();
            build(&mut k);
            let edges = row.at.iter().map(|at| k.edge(BODY, *at)).collect();
            // the faces of the rim meet at 90 deg all along it: every stop is cut square, none is refused
            if let Err(refused) =
                k.apply(Ask::on(Lands { body: OUT, from: BODY }, work_of(blend, edges), Intent::ChangesFaces))
            {
                faults.push(format!("{} {blend:?}: refused {:?}", row.what, refused.reason));
                continue;
            }
            let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
            let taken = k.volume(BODY) - k.volume(OUT);
            if !matches!(sound, Answer::Validity(Validity::Sound)) {
                faults.push(format!("{} {blend:?}: landed {sound:?}", row.what));
            } else if (taken - want).abs() > WITHIN {
                faults.push(format!("{} {blend:?}: took off {taken}, not {want}", row.what));
            }
        }
    }
    faults
}

#[test]
fn every_piece_of_the_rim_of_a_rounded_rectangle_blended_alone_is_cut_square_at_its_stops() {
    // the rim of the top: lines of 30 along x and 20 along y, quarter circles of R5 at the corners
    let round = 1.0 - PI / 4.0;
    let line = |section: f64, long: f64| section * long;
    let arc = |section: f64, inward: f64| section * PI / 2.0 * (5.0 - inward);
    let r_arc = arc(round, 0.2234);
    let d_arc = arc(0.5, 1.0 / 3.0);
    let front = Point3 { x: 20.0, y: 0.0, z: 10.0 };
    let back = Point3 { x: 20.0, y: 30.0, z: 10.0 };
    let right = Point3 { x: 40.0, y: 15.0, z: 10.0 };
    let left = Point3 { x: 0.0, y: 15.0, z: 10.0 };
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let arc_at = |x: f64, y: f64, toward_x: f64, toward_y: f64| Point3 {
        x: x + 5.0 * half * toward_x,
        y: y + 5.0 * half * toward_y,
        z: 10.0,
    };
    let front_right = arc_at(35.0, 5.0, 1.0, -1.0);
    let back_right = arc_at(35.0, 25.0, 1.0, 1.0);
    let back_left = arc_at(5.0, 25.0, -1.0, 1.0);
    let front_left = arc_at(5.0, 5.0, -1.0, -1.0);
    let rows = vec![
        Row { what: "the front line", at: vec![front], round: line(round, 30.0), bevel: line(0.5, 30.0) },
        Row { what: "an arc", at: vec![front_right], round: r_arc, bevel: d_arc },
        Row {
            what: "the front line and its arc",
            at: vec![front, front_right],
            round: line(round, 30.0) + r_arc,
            bevel: line(0.5, 30.0) + d_arc,
        },
        Row {
            what: "two lines apart",
            at: vec![front, back],
            round: 2.0 * line(round, 30.0),
            bevel: 2.0 * line(0.5, 30.0),
        },
        Row {
            what: "line, arc, line",
            at: vec![front, front_right, right],
            round: line(round, 30.0) + r_arc + line(round, 20.0),
            bevel: line(0.5, 30.0) + d_arc + line(0.5, 20.0),
        },
        Row {
            what: "every piece",
            at: vec![front, front_right, right, back_right, back, back_left, left, front_left],
            round: 2.0 * (line(round, 30.0) + line(round, 20.0)) + 4.0 * r_arc,
            bevel: 2.0 * (line(0.5, 30.0) + line(0.5, 20.0)) + 4.0 * d_arc,
        },
    ];
    let faults = blended(&rows, rounded_rectangle);
    assert!(faults.is_empty(), "{faults:#?}");
}
