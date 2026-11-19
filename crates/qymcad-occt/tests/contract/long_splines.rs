//! BODIES WALLED BY LONG SPLINES: a block inside a closed spline of many nodes, and a ring raised around it - from a
//! second spline in to the first - united with it. The door judges every operation by the volumes of its body before
//! and after, so the volume it measures has to be right whatever the number of spans of a wall: the union lands, of
//! the volume of the block and the ring. Reported behaviour: on a sample whose wall was a spline of 690 poles the
//! union was refused as turned inside out (1 842 103.7 -> -2 068 466.5 mm^3, the block being 1 078 706.8). And a
//! block added inside the block adds nothing and is refused naming the volume of the body as it is.

use std::f64::consts::TAU;

use qymcad_curve2::Segment2;
use qymcad_curve2::wire::{EdgeRole, encode};
use qymcad_curve2::{BSpline, Closure, Contour, Curve, SplineThrough, TaggedEdge};
use qymcad_kernel_port::{Combine, Intent, RefusalReason};
use qymcad_math::Point2;

use super::fixture::{Ask, Kernel, Lands};
use super::kit::{prism, wire};

/// The block.
const BLOCK: u64 = 1;
/// The block with the ring.
const UNION: u64 = 2;
/// The block with a block inside it.
const INSIDE: u64 = 3;

/// How high the block and the ring stand, mm.
const BLOCK_HEIGHT: f64 = 10.0;
const RING_HEIGHT: f64 = 20.0;

/// How far a volume may stand from the area of its profile times its height, as a share: the areas are summed over
/// 20 000 points of each spline, a hundred-thousandth of its size apart and finer.
const VOLUME_SHARE: f64 = 1e-5;

/// How many points a spline is sampled at for its area.
const SAMPLES: u32 = 20_000;

/// A closed spline through `nodes` nodes about the origin: `radius` with `waves` waves of `depth` on it.
struct Wavy {
    radius: f64,
    waves: f64,
    depth: f64,
    nodes: u32,
}

impl Wavy {
    /// The spline.
    fn curve(&self) -> Curve {
        let nodes = (0..self.nodes)
            .map(|k| {
                let turn = TAU * f64::from(k) / f64::from(self.nodes);
                let r = self.radius + self.depth * (self.waves * turn).sin();
                Point2 { x: r * turn.cos(), y: r * turn.sin() }
            })
            .collect();
        let through = SplineThrough { nodes, handles: Vec::new(), closure: Closure::Closed };
        Curve::Spline(BSpline::through(&through).expect("a closed spline through its nodes"))
    }
}

/// The area a closed curve encloses, summed over points sampled evenly along its parameter.
fn area_of(curve: &Curve) -> f64 {
    let run = curve.range();
    let points: Vec<Point2> =
        (0..SAMPLES).map(|i| curve.at(run.from + (run.to - run.from) * f64::from(i) / f64::from(SAMPLES))).collect();
    qymcad_math::ring_area(&points).abs()
}

/// What is wrong with the block and the ring of a wall of `nodes` nodes, if anything.
fn wrong_with(nodes: u32) -> Vec<String> {
    let wall = Wavy { radius: 60.0, waves: 5.0, depth: 6.0, nodes }.curve();
    let rim = Wavy { radius: 100.0, waves: 3.0, depth: 8.0, nodes: 88 }.curve();
    let mut k = Kernel::new();
    let mut wrong = Vec::new();
    let block = Ask::new_body(BLOCK, prism(wire(std::slice::from_ref(&wall), &[]), BLOCK_HEIGHT, Combine::NewBody));
    if let Err(refused) = k.apply(block) {
        return vec![format!("{nodes} nodes: the block refused {:?}", refused.reason)];
    }
    let ring = prism(wire(std::slice::from_ref(&rim), &[vec![wall.clone()]]), RING_HEIGHT, Combine::Add);
    if let Err(refused) = k.apply(Ask::on(Lands { body: UNION, from: BLOCK }, ring, Intent::AddsVolume)) {
        return vec![format!("{nodes} nodes: the ring refused {:?}", refused.reason)];
    }
    let square = |half: f64| {
        let at = |x: f64, y: f64| Point2 { x, y };
        let corners = [at(-half, -half), at(half, -half), at(half, half), at(-half, half)];
        let sides = (0..4).map(|k| TaggedEdge {
            curve: Curve::Line(Segment2 { from: corners[k], to: corners[(k + 1) % 4] }),
            tag: 0u32,
        });
        encode(&Contour::new(sides.collect()).expect("a square"), &[], &|_| EdgeRole::Positional)
    };
    let inside = prism(square(10.0), BLOCK_HEIGHT * 0.5, Combine::Add);
    match k.apply(Ask::on(Lands { body: INSIDE, from: BLOCK }, inside, Intent::AddsVolume)) {
        Err(refused) => {
            if let RefusalReason::NothingAdded { before, .. } = refused.reason {
                let held = k.volume(BLOCK);
                if (before.mm3 - held).abs() > VOLUME_SHARE * held {
                    wrong.push(format!(
                        "{nodes} nodes: the refusal names {:.1} mm^3, the block is {held:.1}",
                        before.mm3
                    ));
                }
            } else {
                wrong.push(format!("{nodes} nodes: the block inside refused {:?}", refused.reason));
            }
        }
        Ok(_) => wrong.push(format!("{nodes} nodes: a block inside the block landed")),
    }
    let (inner, outer) = (area_of(&wall), area_of(&rim));
    for (body, want) in [(BLOCK, inner * BLOCK_HEIGHT), (UNION, inner * BLOCK_HEIGHT + (outer - inner) * RING_HEIGHT)] {
        let volume = k.volume(body);
        if (volume - want).abs() > VOLUME_SHARE * want {
            wrong.push(format!("{nodes} nodes: body {body} is {volume:.1} mm^3, its profiles give {want:.1}"));
        }
    }
    wrong
}

#[test]
fn a_ring_around_a_block_of_a_long_spline_lands_united_with_it() {
    let wrong: Vec<String> = [12, 100, 300, 690].into_iter().flat_map(wrong_with).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
