//! The pool of the program started again with another size: the session moves onto it with its shapes, and the old
//! pool ends under nothing.

use qymcad_rebuild::BodyKey;
use qymcad_session::PoolMove;

use qymcad_math::Vec3;

use crate::bench::{Bench, Jobs};

/// How far an exact volume may stand off the block's: the faces are flat.
const SLACK: f64 = 1e-6;

/// THE SESSION MOVES ONTO A NEW POOL AND THE OLD ONE ENDS UNDER NOTHING: the shape it held is answered from the new
/// kernel session, an edit after the move is rebuilt on the new pool, and nothing was built again by the move itself.
#[test]
fn the_session_moves_onto_a_new_pool_with_its_shapes_and_the_old_pool_ends() {
    let mut bench = Bench::with_jobs("pool-moved", Jobs::OnWorkers);
    let node = bench.block(Vec3 { x: 10.0, y: 10.0, z: 20.0 });
    let body = BodyKey::own(node);
    assert!((bench.exact_volume(body) - 2000.0).abs() < SLACK, "the block before the move");
    let rev = bench.session.read().derived().rev();
    assert_eq!(bench.new_pool(2), PoolMove::Moved, "the session did not move");
    bench.settle();
    assert_eq!(bench.session.read().derived().rev(), rev, "the move built something again");
    assert!((bench.exact_volume(body) - 2000.0).abs() < SLACK, "the shape saved by the move");
    bench.height(node, 30.0);
    bench.settle();
    assert!((bench.exact_volume(body) - 3000.0).abs() < SLACK, "the edit after the move");
}

/// THE SKETCH SOLVES TAKE THE CORES OF THE SETTING: a session started on one worker solves its sketches on one; moved
/// onto a pool of three, on three - the cores the pool was made with, which the sketch solves spread over.
#[test]
fn the_sketch_solves_take_the_cores_of_the_setting() {
    let mut bench = Bench::on("pool-solve-threads", qymcad_threads::ThreadCount::new(1));
    let mut faults = Vec::new();
    if bench.session.solve_threads().get() != 1 {
        faults.push(format!("started on one worker, the solves spread over {}", bench.session.solve_threads().get()));
    }
    assert_eq!(bench.new_pool(3), PoolMove::Moved, "the session did not move");
    if bench.session.solve_threads().get() != 3 {
        faults.push(format!("moved onto three, the solves spread over {}", bench.session.solve_threads().get()));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
