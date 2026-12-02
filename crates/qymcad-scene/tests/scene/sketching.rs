//! WHAT STANDS AROUND A SKETCH OPEN: "Show bodies" off puts aside the bodies of the part the sketch is drawn in alone;
//! "In context" shows the parts of the assembly around as ghosts - wherever the sketch was opened from, the part it is
//! drawn in being the part worked in.

use qymcad_doc::{ComponentRec, Id};
use qymcad_math::{Placement, Vec3};
use qymcad_ops::ContextPath;
use qymcad_scene::{Editing, HiddenBecause, Neighbours, ShowRules, Shown, SketchBodies, Standing};

use crate::kit::{Bench, Kind, ViewAsk};
use crate::shown::BLOCK;

/// Where a case stands: in the part the sketch is drawn in, or at the assembly above it.
#[derive(Clone, Copy, Debug)]
enum Stood {
    InThePart,
    AtTheRoot,
}

/// One case: where it stands, the two switches, and how the own block and the neighbour's are shown.
#[derive(Debug)]
struct Case {
    stood: Stood,
    bodies: SketchBodies,
    neighbours: Neighbours,
    own: Shown,
    neighbour: Shown,
}

/// EVERY STATE OF THE SWITCHES SHOWS AROUND A SKETCH WHAT THEY SAY: two parts with a block each, a sketch of the first
/// open, stood in the first part or at the root - its own block stands unless "Show bodies" puts it aside; the second
/// stands as a ghost with "In context" on and is outside the context with it off, whatever "Show bodies" says. Red
/// before: "Show bodies" put aside every body, "In context" showed nothing but a part the sketch lay on a face of, and
/// a sketch opened from the root showed every part as its own.
#[test]
fn every_state_of_the_switches_shows_around_a_sketch_what_they_say() {
    let mut bench = Bench::new("shown-sketching");
    let root = bench.root();
    let first = bench.component(Kind::Part, root, Placement::IDENTITY);
    let second = bench.component(Kind::Part, root, Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }));
    bench.enter_through(&[first]);
    let own = bench.block(BLOCK);
    let sketch = bench.sketch();
    bench.enter_through(&[second]);
    let neighbour = bench.block(BLOCK);
    let away = |part: Id<ComponentRec>| Shown::No(HiddenBecause::OutsideContext { context: part });
    let aside = Shown::No(HiddenBecause::WhileSketching { sketch });
    let mut cases = Vec::new();
    for stood in [Stood::InThePart, Stood::AtTheRoot] {
        for bodies in [SketchBodies::Shown, SketchBodies::Hidden] {
            for neighbours in [Neighbours::Ghosted, Neighbours::Hidden] {
                let own = match bodies {
                    SketchBodies::Shown => Shown::Yes(Standing::Own),
                    SketchBodies::Hidden => aside,
                };
                let neighbour = match neighbours {
                    Neighbours::Ghosted => Shown::Yes(Standing::Neighbour),
                    Neighbours::Hidden => away(first),
                };
                cases.push(Case { stood, bodies, neighbours, own, neighbour });
            }
        }
    }
    let mut failures = Vec::new();
    for case in cases {
        let context = match case.stood {
            Stood::InThePart => Some(ContextPath::through(vec![first])),
            Stood::AtTheRoot => None,
        };
        let ask = ViewAsk {
            context,
            show: ShowRules { neighbours: case.neighbours, sketch_bodies: case.bodies, ..ShowRules::default() },
            editing: Editing::Sketch(sketch),
            ..ViewAsk::default()
        };
        let own_shown = bench.shown(&ask, Bench::item(own));
        let neighbour_shown = bench.shown(&ask, Bench::item(neighbour));
        if own_shown != case.own || neighbour_shown != case.neighbour {
            failures.push(format!("{case:?}: the own block {own_shown:?}, the neighbour {neighbour_shown:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
