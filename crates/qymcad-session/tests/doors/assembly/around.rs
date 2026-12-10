//! WHAT STANDS AROUND A PART WORKED IN CONTEXT ([`qymcad_doc::ComponentTree::around`]): the one reading the step of
//! bringing a component in and the tick of visibility around the part share.

use qymcad_doc::{ComponentRec, Id, Nest, Visibility};
use qymcad_math::Placement;
use qymcad_ops::{AssemblyOp, NewComponent, OpDoor, OpRequest, SetVisibility, VisibilityTarget, context_candidates};

use crate::bench::Bench;

/// What a component of the tree is to the part worked in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stands {
    /// The part, the root, an assembly holding the part or a component inside it: no question of around.
    Kin,
    /// Listed around the part (beside it, or brought in).
    Listed,
    /// Inside a component listed around it.
    InsideListed,
    /// Around the part in no way: what may be brought in.
    Away,
}

/// A COMPONENT AROUND THE PART IN ANY WAY IS NEVER OFFERED TO BE BROUGHT IN, AND ONLY ONE LISTED TAKES THE TICK: a part
/// worked in an assembly beside a sub-assembly holding a part, and an assembly elsewhere holding a part, one of the
/// two brought into the context - for every component of the tree, it is offered to be brought in exactly when it
/// stands around the part in no way, and the tick of visibility around the part is taken exactly for a component
/// listed around it. Reported behaviour: a part inside a sub-assembly beside the part worked in was offered to be
/// brought in, though the view showed it around already.
#[test]
fn a_component_around_the_part_in_any_way_is_never_offered_to_be_brought_in_and_only_one_listed_takes_the_tick() {
    let mut bench = Bench::new("around-the-part");
    let root = bench.root();
    let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
    let made = |bench: &mut Bench, request: AssemblyOp| super::made(bench, &OpRequest::Assembly(request));
    let home = made(&mut bench, AssemblyOp::NewAssembly(new(root)));
    let worked = made(&mut bench, AssemblyOp::NewPart(new(home)));
    let beside = made(&mut bench, AssemblyOp::NewAssembly(new(home)));
    let _inside_beside = made(&mut bench, AssemblyOp::NewPart(new(beside)));
    let away = made(&mut bench, AssemblyOp::NewAssembly(new(root)));
    let _away_part = made(&mut bench, AssemblyOp::NewPart(new(away)));
    let brought = made(&mut bench, AssemblyOp::NewAssembly(new(root)));
    let _brought_part = made(&mut bench, AssemblyOp::NewPart(new(brought)));
    let member = qymcad_doc::ContextMember { part: worked, other: brought, membership: qymcad_doc::Membership::Added };
    let _in = bench.run(&OpRequest::Assembly(AssemblyOp::ContextMember(member)));
    let offered: Vec<Id<ComponentRec>> = bench.doc(|doc| context_candidates(doc, worked));
    let all: Vec<Id<ComponentRec>> = bench.doc(|doc| doc.components().store().iter().map(|c| c.id).collect());
    let mut faults = Vec::new();
    for component in all {
        let stands = bench.doc(|doc| {
            let tree = doc.components();
            let kin = tree.get(component).is_none_or(|c| c.parent.is_none())
                || tree.within(Nest { inner: worked, outer: component })
                || tree.within(Nest { inner: component, outer: worked });
            if kin {
                Stands::Kin
            } else if tree.around(worked).iter().any(|around| around.listed == component) {
                Stands::Listed
            } else if tree.holding(&tree.around(worked), component).is_some() {
                Stands::InsideListed
            } else {
                Stands::Away
            }
        });
        let visibility = Visibility::Hidden;
        let tick = SetVisibility { target: VisibilityTarget::InContext { part: worked, other: component }, visibility };
        let ticked = bench.session.check(&OpRequest::Assembly(AssemblyOp::Visibility(tick))).is_none();
        let is_offered = offered.contains(&component);
        let wanted_offered = stands == Stands::Away;
        let wanted_ticked = stands == Stands::Listed;
        if is_offered != wanted_offered || ticked != wanted_ticked {
            faults.push(format!("{component:?} ({stands:?}): offered {is_offered}, tick taken {ticked}"));
        }
    }
    let listed = bench.doc(|doc| doc.components().around(worked).len());
    assert!(listed == 2 && faults.is_empty(), "{listed} listed around the part; {faults:#?}");
}
