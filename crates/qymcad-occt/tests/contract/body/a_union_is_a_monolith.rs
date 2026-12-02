//! A UNION IS A MONOLITH: two blocks 10 x 10 x 10 stacked on a shared face unite into one block 10 x 10 x 20 of
//! twelve edges and 2000 mm^3, no two neighbouring faces on one plane (with the seam left standing the upright edges
//! are doubled, some twenty edges, and chamfers and fillets stop working); the operations after a union land; two
//! blocks apart unite into one body of two solids, which takes a rounding too.

use qymcad_kernel_port::{
    Answer, BodyKey, BooleanAsk, Combine, EdgeChoice, Intent, Joining, KernelRefusal, Landed, PrismAsk, Question, Work,
};
use qymcad_math::{Point2, Point3, Span2};

use crate::contract::cross_shapes::{chamfer, fillet};
use crate::contract::fixture::{Ask, Kernel, Lands, on_table, rectangle};
use crate::contract::invariant::{Neighbours, faults};
use crate::contract::merges::up;

/// The first block, at the origin.
const LOWER: u64 = 1;
/// The second block.
const UPPER: u64 = 2;
/// Their union.
const UNION: u64 = 3;
/// What an operation after the union lands as.
const AFTER: u64 = 4;

/// How far a volume may stand off, mm^3.
const VOLUME_WITHIN: f64 = 1e-6;

/// Two blocks of 10, the second with its corner at `second`, united as `UNION`.
fn united(k: &mut Kernel, second: Point3) -> Result<Landed, KernelRefusal> {
    k.block(LOWER, 10.0, Point3::ORIGIN);
    k.block(UPPER, 10.0, second);
    let work = Work::Boolean(BooleanAsk {
        tool: BodyKey::from_bits(UPPER),
        joining: Joining::Add,
        carry: qymcad_math::Placement::IDENTITY,
    });
    k.apply(Ask::on(Lands { body: UNION, from: LOWER }, work, Intent::AddsVolume))
}

/// The second block standing on the first.
const STACKED: Point3 = Point3 { x: 0.0, y: 0.0, z: 10.0 };
/// The second block 100 along X, apart from the first.
const APART: Point3 = Point3 { x: 100.0, y: 0.0, z: 0.0 };

#[test]
fn two_blocks_stacked_unite_into_one_block_of_twelve_edges() {
    let mut k = Kernel::new();
    let landed = united(&mut k, STACKED).expect("the union of two stacked blocks");
    let mut found = faults(&k, &landed, Neighbours::OneFacePerSurface);
    let edges = k.edges(UNION).len();
    if edges != 12 {
        found.push(format!("{edges} edges, where a monolith 10 x 10 x 20 has 12 and one with its seam some 20"));
    }
    let volume = k.volume(UNION);
    if (volume - 2000.0).abs() > VOLUME_WITHIN {
        found.push(format!("{volume} mm^3, not 2000"));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// An operation run on the union and what it must come to.
struct After {
    /// What it is, as a fault names it.
    name: &'static str,
    /// The work on the union.
    work: fn() -> Work,
    /// What it means to do.
    intent: Intent,
    /// What it must come to.
    must: Must,
}

/// What an operation after the union must come to.
#[derive(Clone, Copy)]
enum Must {
    /// Land, every invariant kept.
    Land,
    /// Land or be refused: the released kernel was asked only not to crash.
    Answer,
}

/// The operations after a union of two stacked blocks: every edge rounded R1, every edge chamfered 1, and the same
/// square pushed 30 high cut out of it - a tool that takes the whole body, which the released kernel answered with an
/// empty body and a door may refuse.
fn afters() -> Vec<After> {
    vec![
        After {
            name: "every edge rounded R1",
            work: || fillet(EdgeChoice::Every, 1.0),
            intent: Intent::ChangesFaces,
            must: Must::Land,
        },
        After {
            name: "every edge chamfered 1",
            work: || chamfer(EdgeChoice::Every, 1.0),
            intent: Intent::ChangesFaces,
            must: Must::Land,
        },
        After {
            name: "the square of the blocks pushed 30 cut out",
            work: || {
                let square = rectangle(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 10.0, y: 10.0 } });
                Work::Prism(PrismAsk { profiles: on_table(square), reach: up(30.0), combine: Combine::Cut })
            },
            intent: Intent::RemovesVolumeInside,
            must: Must::Answer,
        },
    ]
}

#[test]
fn the_operations_after_a_union_land() {
    let mut found = Vec::new();
    for after in afters() {
        let mut k = Kernel::new();
        united(&mut k, STACKED).expect("the union of two stacked blocks");
        let landed = k.apply(Ask::on(Lands { body: AFTER, from: UNION }, (after.work)(), after.intent));
        match (landed, after.must) {
            (Ok(landed), _) => {
                let kept = faults(&k, &landed, Neighbours::OneFacePerSurface);
                found.extend(kept.into_iter().map(|f| format!("{}: {f}", after.name)));
            }
            (Err(refused), Must::Land) => found.push(format!("{}: refused {:?}", after.name, refused.reason)),
            (Err(_), Must::Answer) => {}
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// TWO BLOCKS APART UNITE INTO ONE BODY OF TWO SOLIDS, 2000 mm^3, and every edge of it takes a rounding of R0.5.
#[test]
fn two_blocks_apart_unite_into_a_body_of_two_solids_that_takes_a_rounding() {
    let mut k = Kernel::new();
    let mut found = Vec::new();
    if let Err(refused) = united(&mut k, APART) {
        found.push(format!("the union of two blocks apart refused {:?}", refused.reason));
    } else {
        let count = k.ask(&Question::SolidCount { body: BodyKey::from_bits(UNION) });
        if !matches!(count, Answer::SolidCount(2)) {
            found.push(format!("the union of two blocks apart is {count:?}, not two solids"));
        }
        let volume = k.volume(UNION);
        if (volume - 2000.0).abs() > VOLUME_WITHIN {
            found.push(format!("the union of two blocks apart holds {volume} mm^3, not 2000"));
        }
        let work = fillet(EdgeChoice::Every, 0.5);
        if let Err(refused) = k.apply(Ask::on(Lands { body: AFTER, from: UNION }, work, Intent::ChangesFaces)) {
            found.push(format!("every edge of the two solids rounded R0.5 refused {:?}", refused.reason));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
