//! THE JOINT THAT PLACES A PART IS THE EDGE OF THE TREE THAT REACHES IT: a chain of a grounded base, a middle part and
//! a tip, joined base to middle and middle to tip. A drag of the base leads nothing (it is the reference), of the
//! middle the joint from the base, of the tip the joint from the middle, deeper in the tree; a part no joint holds is
//! led as it is; with nothing grounded the part the tree is seeded from (the first made) is not led by its joint and
//! the second is.

use qymcad_ops::DragLead;

use super::*;

#[test]
fn the_joint_that_leads_a_part_is_the_edge_of_the_tree_that_reaches_it() {
    let mut bench = Bench::new("drag-leads");
    let base = bench.part();
    let middle = bench.new_part(Placement::IDENTITY);
    let tip = bench.new_part(Placement::IDENTITY);
    let free = bench.new_part(Placement::IDENTITY);
    bench.ground(base);
    let first = joined(&mut bench, JointKind::Revolute, Ends { first: base, second: middle });
    let second = joined(&mut bench, JointKind::Revolute, Ends { first: middle, second: tip });
    bench.settle();
    let lead = |component| bench.session.drag_lead(component);
    assert_eq!(lead(base), DragLead::Nothing, "a grounded base is the reference, led by nothing");
    assert_eq!(lead(middle), DragLead::Joint { joint: first }, "the middle is placed by the joint from the base");
    assert_eq!(lead(tip), DragLead::Joint { joint: second }, "the tip is placed by the joint from the middle");
    assert_eq!(lead(free), DragLead::Free { component: free }, "a part no joint holds is led as it is");
}

#[test]
fn with_nothing_grounded_the_first_part_seeds_the_tree_and_the_second_is_led_by_the_joint() {
    let mut bench = Bench::new("drag-leads-seeded");
    let first = bench.part();
    let second = bench.new_part(Placement::IDENTITY);
    let joint = joined(&mut bench, JointKind::Revolute, Ends { first, second });
    bench.settle();
    let seeded = bench.session.drag_lead(first);
    assert!(!matches!(seeded, DragLead::Joint { .. }), "the part the tree is seeded from is led by {seeded:?}");
    assert_eq!(bench.session.drag_lead(second), DragLead::Joint { joint }, "the second part is led by the joint");
}
