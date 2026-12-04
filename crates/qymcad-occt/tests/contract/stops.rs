//! A STOP HEARD INSIDE A LONG WORK: OCCT's progress asks the stop of the call at its steps inside a boolean, inside
//! the offsets of a shell, between the stripes and corners of a rounding and at the steps of the walk of a stripe, so
//! a union of two blocks, a shell of a block, a rounding of its every edge and a rounding of one edge by a law ask it
//! more often than the door alone does
//! around a body built without either; a stop asked part-way through - after any count of asks short of all - refuses
//! the call `Stopped` and lands nothing. Reported behaviour: a shell checked for more than two minutes and could not
//! be stopped.

use core::sync::atomic::{AtomicUsize, Ordering};

use qymcad_kernel_port::{
    BodyKey, BooleanAsk, ChainReach, Combine, Intent, Joining, KernelRefusal, Landed, RefusalReason, ShellAsk,
    ShellSide, Stop, Work,
};
use qymcad_math::{Length, Point3, Vec3};

use super::fixture::{Ask, Kernel, Lands, block_work};

/// The first block.
const LOWER: u64 = 1;
/// The second block, standing on it.
const UPPER: u64 = 2;
/// Their union.
const UNION: u64 = 3;

/// A stop that counts how often it is asked, and answers asked from its `from`-th ask on.
struct Counting {
    asks: AtomicUsize,
    from: usize,
}

impl Counting {
    /// A stop never asked within `from` asks.
    fn from(from: usize) -> Counting {
        Counting { asks: AtomicUsize::new(0), from }
    }

    /// How often it was asked.
    fn asks(&self) -> usize {
        self.asks.load(Ordering::SeqCst)
    }
}

impl Stop for Counting {
    fn asked(&self) -> bool {
        self.asks.fetch_add(1, Ordering::SeqCst) + 1 >= self.from
    }
}

/// The two blocks of 10 built, the second on the first.
fn two_blocks() -> Kernel {
    let mut k = Kernel::new();
    k.block(LOWER, 10.0, Point3::ORIGIN);
    k.block(UPPER, 10.0, Point3 { x: 5.0, y: 5.0, z: 5.0 });
    k
}

/// A long work of the kernel the stop is heard in.
#[derive(Clone, Copy, Debug)]
enum Long {
    /// The union of the two blocks.
    Union,
    /// The lower block opened at its top and walled 2 inward.
    Shell,
    /// Every edge of the lower block rounded R1.
    Rounding,
    /// An upright edge of the lower block rounded R1: one stripe, laid whole, no walk.
    UprightRounding,
    /// The same edge rounded by a law, R1 at its foot to R2 at its top: one stripe, walked.
    VariedRounding,
}

/// The middle of the upright edge of the lower block at x 10, y 0.
const UPRIGHT: Point3 = Point3 { x: 10.0, y: 0.0, z: 5.0 };
/// Its foot.
const UPRIGHT_FOOT: Point3 = Point3 { x: 10.0, y: 0.0, z: 0.0 };
/// Its top.
const UPRIGHT_TOP: Point3 = Point3 { x: 10.0, y: 0.0, z: 10.0 };

/// The work `long` of the two blocks as `UNION`, `stop` heard.
fn long_work(k: &mut Kernel, long: Long, stop: &dyn Stop) -> Result<Landed, KernelRefusal> {
    let intent = match long {
        Long::Union => Intent::AddsVolume,
        Long::Shell | Long::Rounding | Long::UprightRounding | Long::VariedRounding => Intent::ChangesFaces,
    };
    let work = match long {
        Long::Union => Work::Boolean(BooleanAsk {
            tool: BodyKey::from_bits(UPPER),
            joining: Joining::Add,
            carry: qymcad_math::Placement::IDENTITY,
        }),
        Long::Shell => {
            let top = k.face(LOWER, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 2.0, y: 2.0, z: 10.0 });
            let open = vec![top];
            Work::Shell(ShellAsk {
                reach: ChainReach::Asked,
                thickness: Length::mm(2.0),
                side: ShellSide::Inward,
                open,
            })
        }
        Long::Rounding => super::cross_shapes::fillet(qymcad_kernel_port::EdgeChoice::Every, 1.0),
        Long::UprightRounding => {
            let edge = k.edge(LOWER, UPRIGHT);
            super::cross_shapes::fillet(qymcad_kernel_port::EdgeChoice::Named { edges: vec![edge] }, 1.0)
        }
        Long::VariedRounding => {
            let edge = k.edge(LOWER, UPRIGHT);
            let mut work =
                super::cross_shapes::fillet(qymcad_kernel_port::EdgeChoice::Named { edges: vec![edge] }, 1.0);
            if let Work::Fillet(ask) = &mut work {
                ask.radius = qymcad_kernel_port::FilletRadius::Varied {
                    default: Length::mm(1.0),
                    at: vec![
                        qymcad_kernel_port::RadiusAt { at: UPRIGHT_FOOT, radius: Length::mm(1.0) },
                        qymcad_kernel_port::RadiusAt { at: UPRIGHT_TOP, radius: Length::mm(2.0) },
                    ],
                    along: Vec::new(),
                    transition: qymcad_kernel_port::RadiusTransition::Straight,
                };
            }
            work
        }
    };
    k.apply_hearing(Ask::on(Lands { body: UNION, from: LOWER }, work, intent), stop)
}

#[test]
fn a_long_work_asks_the_stop_while_it_works() {
    let mut faults = Vec::new();
    for long in [Long::Union, Long::Shell, Long::Rounding] {
        let mut k = two_blocks();
        let around = Counting::from(usize::MAX);
        k.apply_hearing(Ask::new_body(UNION + 1, block_work(10.0, Point3::ORIGIN, Combine::NewBody)), &around)
            .expect("a block built");
        let inside = Counting::from(usize::MAX);
        long_work(&mut k, long, &inside).expect("the work built");
        if inside.asks() <= around.asks() {
            faults.push(format!("{long:?} asked the stop {} times, a block alone {}", inside.asks(), around.asks()));
        }
    }
    assert!(faults.is_empty(), "the kernel does not hear the stop: {faults:#?}");
}

#[test]
fn a_stop_asked_inside_a_long_work_refuses_stopped_and_lands_nothing() {
    let mut faults = Vec::new();
    for long in [Long::Union, Long::Shell, Long::Rounding, Long::UprightRounding, Long::VariedRounding] {
        let all = {
            let mut k = two_blocks();
            let counted = Counting::from(usize::MAX);
            long_work(&mut k, long, &counted).expect("the work built");
            counted.asks()
        };
        for from in 1..=all {
            let mut k = two_blocks();
            let stop = Counting::from(from);
            match long_work(&mut k, long, &stop) {
                Err(refusal) if refusal.reason == RefusalReason::Stopped => {}
                Err(refusal) => faults.push(format!("{long:?} stopped at ask {from}: refused {:?}", refusal.reason)),
                Ok(_) => faults.push(format!("{long:?} stopped at ask {from}: it landed")),
            }
            if k.session().save_bodies(&[BodyKey::from_bits(UNION)]).is_ok() {
                faults.push(format!("{long:?} stopped at ask {from}: it is in the session"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A ROUNDING OF ONE STRIPE ASKS THE STOP ALONG ITS WALK: an upright edge of the lower block rounded by a law R1 to R2
/// (one stripe, walked step by step) asks the stop more than ten times more than the same edge rounded R1 (one stripe
/// laid whole, no walk), so a stop asked while a long stripe is walked is heard at its next step. Reported behaviour: a
/// long rounding left with Esc held the kernel to the end of its stripe.
#[test]
fn a_rounding_of_one_stripe_asks_the_stop_along_its_walk() {
    let asks_of = |long: Long| {
        let mut k = two_blocks();
        let counted = Counting::from(usize::MAX);
        long_work(&mut k, long, &counted).expect("the work built");
        counted.asks()
    };
    let laid = asks_of(Long::UprightRounding);
    let walked = asks_of(Long::VariedRounding);
    assert!(walked > laid + 10, "the walked stripe asked the stop {walked} times, the laid one {laid}");
}

/// The faces of a block.
const BLOCK_FACES: usize = 6;

/// THE DISPLAY MESH OF A BODY ASKS THE STOP AT EVERY FACE: a block built asks the stop at least twice for each of its
/// faces - once in each pass over the faces the mesher left without triangles - besides what the mesher and the door
/// ask, so a stop asked while a body of thousands of faces is meshed is heard at its next face. Reported behaviour:
/// Cancel of a rebuild could be pressed again and again, and the window stood for minutes, the rounding of a grid
/// meshed whole after its stop.
#[test]
fn the_display_mesh_of_a_body_asks_the_stop_at_every_face() {
    let mut k = Kernel::new();
    let counted = Counting::from(usize::MAX);
    k.apply_hearing(Ask::new_body(UNION + 1, block_work(10.0, Point3::ORIGIN, Combine::NewBody)), &counted)
        .expect("a block built");
    assert!(
        counted.asks() >= 2 * BLOCK_FACES,
        "a block of {BLOCK_FACES} faces asked the stop {} times while built and meshed",
        counted.asks()
    );
}
