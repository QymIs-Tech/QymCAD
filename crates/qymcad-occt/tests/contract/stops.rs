//! A STOP HEARD INSIDE A BOOLEAN: OCCT's progress asks the stop of the call at its steps inside a boolean, so a union
//! asks it more often than the door alone does around a body built without a boolean; a stop asked part-way through
//! the union - after any count of asks short of all - refuses the call `Stopped` and lands nothing.

use core::sync::atomic::{AtomicUsize, Ordering};

use qymcad_kernel_port::{
    BodyKey, BooleanAsk, Combine, Intent, Joining, KernelRefusal, Landed, RefusalReason, Stop, Work,
};
use qymcad_math::Point3;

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

/// The union of the two blocks as `UNION`, `stop` heard.
fn union(k: &mut Kernel, stop: &dyn Stop) -> Result<Landed, KernelRefusal> {
    let work = Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(UPPER), joining: Joining::Add });
    k.apply_hearing(Ask::on(Lands { body: UNION, from: LOWER }, work, Intent::AddsVolume), stop)
}

#[test]
fn a_long_boolean_asks_the_stop_while_it_works() {
    let mut k = two_blocks();
    let around = Counting::from(usize::MAX);
    k.apply_hearing(Ask::new_body(UNION + 1, block_work(10.0, Point3::ORIGIN, Combine::NewBody)), &around)
        .expect("a block built");
    let inside = Counting::from(usize::MAX);
    union(&mut k, &inside).expect("the union built");
    assert!(
        inside.asks() > around.asks(),
        "the union asked the stop {} times, a block alone {}: the boolean does not hear it",
        inside.asks(),
        around.asks()
    );
}

#[test]
fn a_stop_asked_inside_a_boolean_refuses_stopped_and_lands_nothing() {
    let all = {
        let mut k = two_blocks();
        let counted = Counting::from(usize::MAX);
        union(&mut k, &counted).expect("the union built");
        counted.asks()
    };
    let mut faults = Vec::new();
    for from in 1..=all {
        let mut k = two_blocks();
        let stop = Counting::from(from);
        match union(&mut k, &stop) {
            Err(refusal) if refusal.reason == RefusalReason::Stopped => {}
            Err(refusal) => faults.push(format!("stopped at ask {from}: refused {:?}", refusal.reason)),
            Ok(_) => faults.push(format!("stopped at ask {from}: the union landed")),
        }
        if k.session().save_bodies(&[BodyKey::from_bits(UNION)]).is_ok() {
            faults.push(format!("stopped at ask {from}: the union is in the session"));
        }
    }
    assert!(faults.is_empty(), "{} asks in all:\n{}", all, faults.join("\n"));
}
