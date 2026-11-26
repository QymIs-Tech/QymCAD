//! A STOP HEARD INSIDE A LONG WORK: OCCT's progress asks the stop of the call at its steps inside a boolean, inside
//! the offsets of a shell and between the stripes and corners of a rounding, so a union of two blocks, a shell of a
//! block and a rounding of its every edge ask it more often than the door alone does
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
}

/// The work `long` of the two blocks as `UNION`, `stop` heard.
fn long_work(k: &mut Kernel, long: Long, stop: &dyn Stop) -> Result<Landed, KernelRefusal> {
    let intent = match long {
        Long::Union => Intent::AddsVolume,
        Long::Shell | Long::Rounding => Intent::ChangesFaces,
    };
    let work = match long {
        Long::Union => Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(UPPER), joining: Joining::Add }),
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
    for long in [Long::Union, Long::Shell, Long::Rounding] {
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
