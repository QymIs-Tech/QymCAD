//! AN EDGE IS PICKED BY ITS NAME: the twelve edges of a cube pushed up from its drawn square carry twelve names, the
//! same at a height of 10 and of 20; an edge rounded by its name gains a face of its own, at one radius and at a radius
//! going from 0.5 at one end to 3 at the other, taking between what the two radii alone take; a name the body does not
//! hold is refused as an edge not found.

use std::collections::BTreeSet;
use std::f64::consts::FRAC_PI_4;

use qymcad_kernel_port::{
    EdgeChoice, FilletAsk, FilletRadius, Intent, KernelRefusal, NameId, RadiusAt, RefusalReason, Work,
};
use qymcad_math::{Length, Point2, Span2};

use super::kit::{Named, Step, fillet, picks, prism, rect_profile};
use crate::contract::merges::up;

/// The side of the cube.
const SIDE: f64 = 10.0;

/// A cube of `SIDE` drawn as a square and pushed up `height`: the session and the body.
struct Cube {
    n: Named,
    body: u64,
}

fn cube(height: f64) -> Cube {
    let mut n = Named::new();
    let square = Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: SIDE, y: SIDE } };
    let body = n.make(prism(rect_profile(square, 100), up(height))).expect("the cube");
    Cube { n, body }
}

/// The names of the edges of `cube`.
fn edge_names(cube: &Cube) -> BTreeSet<NameId> {
    cube.n.k.edges(cube.body).iter().map(|e| e.edge.name).collect()
}

/// What a rounding of one edge of `SIDE` takes at `radius`: the corner of its section carried along it.
fn taken_at(radius: f64) -> f64 {
    (1.0 - FRAC_PI_4) * radius * radius * SIDE
}

#[test]
fn the_edges_of_a_cube_keep_their_names_and_are_rounded_by_them() {
    let short = cube(SIDE);
    let names = edge_names(&short);
    assert_eq!(names.len(), 12, "a cube has 12 edges of names of their own: {names:?}");
    assert_eq!(edge_names(&cube(2.0 * SIDE)), names, "the names of the edges moved with the height");
    let mut faults = Vec::new();
    let Cube { mut n, body } = short;
    let before = n.k.volume(body);
    let upright =
        n.k.edges(body).into_iter().find(|e| e.edge.tangent.get().z.abs() > 0.99).expect("an upright edge of the cube");
    let edge = upright.edge.name;
    match n.on(body, fillet(vec![edge], 1.0)) {
        Ok(rounded) if n.k.faces(rounded).len() == 7 => {}
        Ok(rounded) => faults.push(format!("rounded R1 by its name: {} faces, not 7", n.k.faces(rounded).len())),
        Err(refused) => faults.push(format!("rounded R1 by its name: refused {:?}", refused.reason)),
    }
    let growing = FilletRadius::Varied {
        default: Length::mm(0.5),
        at: vec![RadiusAt { at: upright.edge.end, radius: Length::mm(3.0) }],
        along: Vec::new(),
        transition: qymcad_kernel_port::RadiusTransition::Smooth,
    };
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: growing,
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    let step = Step { work, intent: Intent::ChangesFaces, sources: picks(&[edge]) };
    match n.on(body, step) {
        Ok(rounded) => {
            let taken = before - n.k.volume(rounded);
            if n.k.faces(rounded).len() != 7 || taken <= taken_at(0.5) || taken >= taken_at(3.0) {
                faults.push(format!(
                    "rounded from 0.5 to 3: {} faces, {taken:.3} mm^3 taken, not 7 and between {:.3} and {:.3}",
                    n.k.faces(rounded).len(),
                    taken_at(0.5),
                    taken_at(3.0)
                ));
            }
        }
        Err(refused) => faults.push(format!("rounded from 0.5 to 3: refused {:?}", refused.reason)),
    }
    let stale = NameId::from_bits(0x5eed_5eed_5eed_5eed);
    match n.on(body, fillet(vec![stale], 1.0)) {
        Err(KernelRefusal { reason: RefusalReason::EdgesNotFound { .. }, .. }) => {}
        other => faults.push(format!("a name the body does not hold: {:?}", other.map_err(|r| r.reason))),
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
