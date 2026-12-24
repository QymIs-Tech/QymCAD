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
                let kept = readings.read(asked, ProblemOf::Sketch, &threads);
                let fresh = read_sketch_on(asked, &threads, &mut DiagnosisMemo::default());
                if *kept != fresh {
                    faults.push(format!("{name}, {:?}: the kept reading is not the fresh one", sketch.name));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// THE PARTS OF A SKETCH READ BY THEMSELVES LEAVE WHAT IS REMEMBERED OF THE SKETCH: forty level sides wholly to the
/// right of the origin and above it, so the origin comes with every part as the point farthest out; the sketch read,
/// ten of its parts read as a judge of ties reads them, one side moved, the sketch read again - one part worked out.
#[test]
fn the_parts_of_a_sketch_read_by_themselves_leave_the_sketch_remembered() {
    let pool = ThreadPool::start(ThreadCount::new(1)).expect("a pool");
    let threads = pool.budget();
    let key = |raw: u64| PointKey { raw };
    let mut problem = SketchProblem::default();
    problem.points.push(PointVar { key: key(0), at: Point2 { x: 0.0, y: 0.0 }, fixed: Fixedness::Fixed });
    for side in 0..40_u32 {
        let at = Point2 { x: 5.0, y: 5.0 + f64::from(side) };
        let [from, to] = [key(2 * u64::from(side) + 1), key(2 * u64::from(side) + 2)];
        problem.points.push(PointVar { key: from, at, fixed: Fixedness::Free });
        problem.points.push(PointVar { key: to, at: Point2 { x: 15.0, y: at.y + 0.1 }, fixed: Fixedness::Free });
        problem.constraints.push(KeyedConstraint {
            key: ConstraintKey { raw: u64::from(side) },
            constraint: SolverConstraint::Horizontal(LineKeys { from, to }),
            role: Role::Driving,
        });
    }
    let mut readings = SketchReadings::default();
    let _whole = readings.read(&problem, ProblemOf::Sketch, &threads);
    for raw in 0..10 {
        let part = parts_with(&problem, &[ConstraintKey { raw }].into());
        assert_eq!(part.points.first().map(|p| p.key), Some(key(0)), "GUARD: the origin did not come with the part");
        let _part = readings.read(&part, ProblemOf::Parts, &threads);
    }
    // a side in the middle: the size of the sketch, which every part is judged by, stays
    problem.points[20].at.y += 0.2;
    let again = qymcad_math::work::counted(|| readings.read(&problem, ProblemOf::Sketch, &threads));
    let worked = again.work.of(qymcad_math::work::WorkKind::PartWorked);
    assert_eq!(worked, 1, "{worked} parts worked out after one side moved");
}
