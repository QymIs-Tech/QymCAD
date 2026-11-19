//! The readings of a sketch kept from change to change ([`SketchReadings`]) against readings made afresh.

use super::*;

/// THE READINGS KEPT FROM CHANGE TO CHANGE ARE THE FRESH ONES: every sketch of the examples read through the memory of
/// its sketch ([`SketchReadings`]), one free point moved half a millimetre, read again - the solve and the diagnosis
/// the same, bit for bit, as a reading of each problem made afresh. On the sketch of `samples/pref_sketch.qcad` (1 422
/// points, 1 087 rows) the reading after a change of one part took 3.5 ms against 130 ms afresh, in a test build.
#[test]
fn a_reading_kept_from_change_to_change_is_the_fresh_one() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    let threads = pool.budget();
    let mut faults = Vec::new();
    for name in ["cooler", "Filter-v2", "propeller", "QymBoxPc-Case"] {
        let opened = open(&root.join(format!("../qymcad-compat/tests/fixtures/{name}.qcad")), &pool);
        let mut readings = SketchReadings::default();
        for sketch in &opened.sketches {
            let problem = sketch_problem(sketch, &opened.evaluation);
            let mut moved = problem.clone();
            if let Some(p) = moved.points.iter_mut().find(|p| p.fixed == Fixedness::Free) {
                p.at = Point2 { x: p.at.x + 0.5, y: p.at.y };
            }
            for asked in [&problem, &moved] {
                let kept = readings.read(asked, &threads);
                let fresh = read_sketch_on(asked, &threads, &mut DiagnosisMemo::default());
                if *kept != fresh {
                    faults.push(format!("{name}, {:?}: the kept reading is not the fresh one", sketch.name));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
