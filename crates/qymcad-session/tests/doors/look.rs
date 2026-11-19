//! The look of a body: its colour set, kept, and given back to the palette; a colour set stays with the part through
//! a node that replaces its body.

use qymcad_doc::{BodyRef, BodySlot};
use qymcad_math::{Length, Rgb, Vec3};
use qymcad_ops::{BodyLook, FeatureOp, LookColour, OpRequest};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, Pocket};

/// A change of colour and the colour of the part after it; `None` is the palette's.
struct Row {
    colour: LookColour,
    after: Option<Rgb>,
}

/// From a colour set, every change of the look leaves the colour it says: kept, another set, the palette's; the
/// palette's is the colour taken off, and undo puts the colour back.
#[test]
fn a_body_colour_is_set_kept_or_given_back_to_the_palette() {
    let red = Rgb { r: 200, g: 20, b: 20 };
    let blue = Rgb { r: 20, g: 20, b: 200 };
    let rows = [
        Row { colour: LookColour::Kept, after: Some(red) },
        Row { colour: LookColour::Set(blue), after: Some(blue) },
        Row { colour: LookColour::Palette, after: None },
    ];
    let mut bench = Bench::new("look");
    let node = bench.block(Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    let part = bench.part();
    let look = |colour| {
        OpRequest::Feature(FeatureOp::SetBodyLook(BodyLook {
            body: BodyRef { node, slot: BodySlot::OWN },
            colour,
            visibility: None,
        }))
    };
    let _red = bench.run(&look(LookColour::Set(red)));
    for row in rows {
        let outcome = bench.session.run(&look(row.colour));
        assert!(matches!(outcome, OpOutcome::Done { .. } | OpOutcome::Unchanged), "{:?}: {outcome:?}", row.colour);
        assert_eq!(bench.session.read().doc().colours().parts.get(&part).copied(), row.after, "{:?}", row.colour);
        if matches!(outcome, OpOutcome::Done { .. }) {
            let _undone = bench.session.undo();
        }
        assert_eq!(
            bench.session.read().doc().colours().parts.get(&part).copied(),
            Some(red),
            "undo of {:?}",
            row.colour
        );
    }
}

/// A COLOUR OUTLIVES THE BODY IT WAS SET ON: a block given a colour, then a pocket cut into it, which replaces the
/// part's body with its own. The colour is the part's, so it is the colour of whichever body the part shows: the part
/// shows the pocket's body after the cut and the block's again after its undo, and holds the colour all along.
#[test]
fn a_colour_set_stays_with_the_part_through_a_node_that_replaces_its_body() {
    let red = Rgb { r: 200, g: 20, b: 20 };
    let mut bench = Bench::new("look-kept-through-a-cut");
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let part = bench.part();
    let _red = bench.run(&OpRequest::Feature(FeatureOp::SetBodyLook(BodyLook {
        body: BodyRef { node: block, slot: BodySlot::OWN },
        colour: LookColour::Set(red),
        visibility: None,
    })));
    let pocket = bench.pocket(block, Pocket { half: 3.0, depth: Length::mm(3.0) });
    let colour = |bench: &Bench| bench.session.read().doc().colours().parts.get(&part).copied();
    let shows = |bench: &Bench, node| bench.part_body(part).is_some_and(|shown| std::ptr::eq(shown, bench.body(node)));
    assert_eq!(colour(&bench), Some(red), "the pocket took the colour of the part");
    assert!(shows(&bench, pocket), "the part does not show the pocket's body after the cut");
    assert!(bench.body(block).consumed_by == Some(pocket), "the block's body is not the one the pocket replaced");
    let _undone = bench.session.undo();
    bench.settle();
    assert_eq!(colour(&bench), Some(red), "undo of the pocket took the colour of the part");
    assert!(shows(&bench, block), "the part does not show the block's body after the undo of the pocket");
}
