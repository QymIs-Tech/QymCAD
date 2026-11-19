//! THE WORLD PLACE OF A COMPONENT COSTS ONE STEP A LEVEL: the walk up to the root asks where each component stands in
//! its parent once per level and never again, however many components the document holds - two hundred parts in the
//! root are placed by two asks each, a part inside thirty assemblies nested one in another by thirty-two. Counted, not
//! timed, so the check reads the same on any machine (the released check timed a thousand parts against a budget).

use std::cell::Cell;

use qymcad_doc::{AnyId, Authored, ComponentRec, Id, Placements};
use qymcad_math::Placement;
use qymcad_ops::{AssemblyOp, NewComponent, OpRequest};

use crate::bench::Bench;

/// The placements the person gave, each ask counted.
struct Counted {
    asks: Cell<u32>,
}

impl Placements for Counted {
    fn placement_of(&self, component: &ComponentRec) -> Placement {
        self.asks.set(self.asks.get() + 1);
        Authored.placement_of(component)
    }
}

/// How many asks the walk of the world place of `component` makes.
fn asks_for(bench: &Bench, component: Id<ComponentRec>) -> u32 {
    let counted = Counted { asks: Cell::new(0) };
    let read = bench.session.read();
    let placed = qymcad_doc::component_world(&read.doc(), component, &counted);
    assert!(placed.is_ok(), "{component:?} has no world place: {placed:?}");
    counted.asks.get()
}

#[test]
fn the_world_place_of_a_part_costs_one_ask_a_level_whatever_the_document_holds() {
    let mut bench = Bench::new("ported-world-cost");
    let parts: Vec<Id<ComponentRec>> = (0..200).map(|_| bench.new_part(Placement::IDENTITY)).collect();
    let flat: Vec<u32> = parts.iter().map(|part| asks_for(&bench, *part)).collect();
    let mut parent = bench.root();
    for _ in 0..30 {
        let made = bench.run(&OpRequest::Assembly(AssemblyOp::NewAssembly(NewComponent {
            parent,
            placement: Placement::IDENTITY,
        })));
        parent = made
            .iter()
            .find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None })
            .expect("an assembly made");
    }
    let made =
        bench.run(&OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent, placement: Placement::IDENTITY })));
    let deep =
        made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None }).expect("a part made");
    let nested = asks_for(&bench, deep);
    assert!(flat.iter().all(|asks| *asks == 2), "the parts in the root were placed by {flat:?} asks, not 2 each");
    assert_eq!(nested, 32, "the part inside thirty assemblies was placed by {nested} asks, not one a level");
}
