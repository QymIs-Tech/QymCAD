//! The reference part, whose program every post writes to its golden: the program holds every step of the language,
//! its two profiles keep the cutter where it belongs, and it is laid the same every time.

use qymcad_math::{Point3, tol};
use qymcad_toolpath::{Motion, MoveKind, Step};

#[path = "common/reference.rs"]
mod reference;
use reference::{HOLE_CENTRE, hole, hole_path, outline, outline_path, reference_program};

/// How far a point seen from above stands from the nearest place of `chain`.
fn gap_to(chain: &qymcad_curve2::Contour<usize>, p: Point3) -> f64 {
    chain.distance_to(p.flat()).unwrap_or(f64::INFINITY)
}

#[test]
fn the_reference_program_holds_every_step_of_the_language() {
    let program = reference_program();
    let steps = program.steps();
    let count = |wanted: fn(&Step) -> bool| steps.iter().filter(|step| wanted(step)).count();
    assert!(matches!(steps.first(), Some(Step::Note(_))), "the program opens with its note");
    assert_eq!(count(|step| matches!(step, Step::ToolChange(_))), 2, "the drill, then the end mill");
    let diameters: Vec<f64> = steps
        .iter()
        .filter_map(|step| match step {
            Step::ToolChange(change) => Some(change.diameter.length().mm),
            Step::Note(_)
            | Step::Spindle(_)
            | Step::Coolant(_)
            | Step::Feeds(_)
            | Step::Dwell(_)
            | Step::Move(_)
            | Step::Drill(_)
            | Step::Compensation(_) => None,
        })
        .collect();
    assert_eq!(diameters, vec![5.0, 6.0], "each tool change carries the diameter of its tool");
    assert_eq!(count(|step| matches!(step, Step::Drill(_))), 1);
    assert_eq!(count(|step| matches!(step, Step::Dwell(_))), 1);
    assert_eq!(count(|step| matches!(step, Step::Feeds(_))), 3, "the drill's feeds and one table per profile");
    assert_eq!(count(|step| matches!(step, Step::Coolant(_))), 4);
    assert_eq!(count(|step| matches!(step, Step::Spindle(_))), 3);
    let kinds: Vec<MoveKind> = steps
        .iter()
        .filter_map(|step| match step {
            Step::Move(one) => Some(one.kind()),
            Step::Note(_)
            | Step::ToolChange(_)
            | Step::Spindle(_)
            | Step::Coolant(_)
            | Step::Feeds(_)
            | Step::Dwell(_)
            | Step::Drill(_)
            | Step::Compensation(_) => None,
        })
        .collect();
    for kind in
        [MoveKind::Rapid, MoveKind::Plunge, MoveKind::LeadIn, MoveKind::Cut, MoveKind::LeadOut, MoveKind::Retract]
    {
        assert!(kinds.contains(&kind), "{kind:?} is in the program");
    }
    let arcs =
        steps.iter().filter(|step| matches!(step, Step::Move(one) if matches!(one.motion(), Motion::Arc { .. })));
    assert!(arcs.count() > 0, "the corners, the hole and the leads go out as arcs");
}

#[test]
fn the_reference_program_is_laid_the_same_every_time() {
    assert_eq!(reference_program(), reference_program());
}

#[test]
fn the_hole_is_cut_on_a_circle_of_radius_two_in_four_passes() {
    let path = hole_path();
    let chain = hole();
    let plunges = path.moves().iter().filter(|step| step.kind() == MoveKind::Plunge).count();
    assert_eq!(plunges, 4, "10 mm at 2.5 mm a pass");
    for leg in path.legs() {
        if leg.step.kind() != MoveKind::Cut {
            continue;
        }
        let to = leg.step.to();
        let from_centre = to.flat().distance(HOLE_CENTRE);
        assert!((from_centre - 2.0).abs() <= tol::WELD.mm, "a cut of the hole ends {from_centre} from its centre");
        assert!((gap_to(&chain, to) - 3.0).abs() <= tol::WELD.mm);
        assert!(matches!(leg.step.motion(), Motion::Arc { .. }), "the hole is cut by arcs alone");
    }
}

#[test]
fn the_outline_is_cut_three_millimetres_out_and_never_below_the_plate() {
    let path = outline_path();
    let chain = outline();
    for step in path.moves() {
        assert!(step.to().z >= -10.0 - tol::SAME_POINT.mm, "never below the bottom of the plate");
        if step.kind() == MoveKind::Cut {
            assert!((gap_to(&chain, step.to()) - 3.0).abs() <= tol::WELD.mm, "a cut stands 3 mm from the outline");
        }
    }
    let first = path.moves().first().expect("a move");
    assert_eq!(first.kind(), MoveKind::Rapid);
    assert!((first.to().z - 15.0).abs() <= tol::SAME_POINT.mm, "the first move arrives at the clearance");
}
