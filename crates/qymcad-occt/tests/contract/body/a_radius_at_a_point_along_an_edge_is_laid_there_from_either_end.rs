//! A RADIUS AT A POINT ALONG AN EDGE IS LAID THERE, FROM EITHER END: every edge of a block of 10 rounded R1 at its ends
//! and R2 at a point a quarter and a half along it, smooth and straight, lands sound and takes the share of the square
//! of the radius taken across the edge integrated along the law laid, and the same point given from the other end of the
//! edge lands the same rounding.

use std::f64::consts::PI;

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, FilletSection, Intent, Question,
    RadiusAlong, RadiusTransition, Validity, Work,
};
use qymcad_math::{Length, Point3, Relative};

use crate::contract::fixture::{Ask, Kernel, Lands, block_work};

/// The block.
const BODY: u64 = 1;
/// The radius at the ends of an edge, and at the point.
const END_RADIUS: f64 = 1.0;
const POINT_RADIUS: f64 = 2.0;
/// The length of an edge of the block.
const SIDE: f64 = 10.0;
/// The share of the square of a radius a rounding of a right-angled edge takes across it.
const ROUND: f64 = 1.0 - PI / 4.0;
/// How far the volume taken may stand above the sections integrated along the law, as a share of them: the kernel rolls
/// a ball whose section across the edge leans by the slope of the law, and its law runs smoothly through the points
/// laid.
const LEAN_WITHIN: f64 = 0.03;
/// How far the same rounding asked from the other end of its edge may stand off, as a share of what it takes.
const SAME_WITHIN: f64 = 1e-9;

/// One piece of a law: the radius at its two ends and its length.
#[derive(Clone, Copy)]
struct Piece {
    from: f64,
    to: f64,
    length: f64,
}

/// The sections integrated along `piece` of a law: smooth, a + (b - a)(3t^2 - 2t^3), or straight.
fn integrated(piece: Piece, transition: RadiusTransition) -> f64 {
    let Piece { from: a, to: b, length } = piece;
    let squares = match transition {
        RadiusTransition::Smooth => a * a + a * (b - a) + 13.0 / 35.0 * (b - a) * (b - a),
        RadiusTransition::Straight => (a * a + a * b + b * b) / 3.0,
    };
    ROUND * length * squares
}

/// What a rounding of the edge `edge` of the block took off, sound, or why not.
fn taken(k: &mut Kernel, out: u64, edge: qymcad_kernel_port::NameId, radius: FilletRadius) -> Result<f64, String> {
    let work = Work::Fillet(FilletAsk {
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius,
        chain: ChainReach::Asked,
        corner: FilletCorner::Ball,
        section: FilletSection::Circular,
    });
    k.apply(Ask::on(Lands { body: out, from: BODY }, work, Intent::ChangesFaces))
        .map_err(|refused| format!("refused {:?}", refused.reason))?;
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(out) });
    if !matches!(sound, Answer::Validity(Validity::Sound)) {
        return Err(format!("{sound:?}"));
    }
    Ok(k.volume(BODY) - k.volume(out))
}

#[test]
fn a_radius_at_a_point_along_every_edge_is_laid_there_from_either_end() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(BODY, block_work(SIDE, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody)))
        .expect("the block");
    let mut faults = Vec::new();
    let mut out = BODY;
    for transition in [RadiusTransition::Smooth, RadiusTransition::Straight] {
        for share in [0.25, 0.5] {
            for (i, info) in k.edges(BODY).iter().enumerate() {
                let law = |from: Point3, at: f64| FilletRadius::Varied {
                    default: Length::mm(END_RADIUS),
                    at: Vec::new(),
                    along: vec![RadiusAlong {
                        edge: info.edge.name,
                        from,
                        share: Relative { share: at },
                        radius: Length::mm(POINT_RADIUS),
                    }],
                    transition,
                };
                out += 2;
                let from_start = taken(&mut k, out, info.edge.name, law(info.edge.start, share));
                let from_end = taken(&mut k, out + 1, info.edge.name, law(info.edge.end, 1.0 - share));
                let want = integrated(Piece { from: END_RADIUS, to: POINT_RADIUS, length: share * SIDE }, transition)
                    + integrated(
                        Piece { from: POINT_RADIUS, to: END_RADIUS, length: (1.0 - share) * SIDE },
                        transition,
                    );
                match (&from_start, &from_end) {
                    (Ok(a), Ok(b))
                        if (a - b).abs() <= SAME_WITHIN * a && *a >= want && (a - want) / want <= LEAN_WITHIN => {}
                    _ => faults.push(format!(
                        "edge {i}, {transition:?} at {share}: from its start {from_start:?}, from its end {from_end:?}, \
                         the law {want}"
                    )),
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
