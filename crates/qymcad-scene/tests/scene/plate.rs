//! THE PLATE WHAT IS LAID STANDS ON: a box of its own frame standing in the view wherever it is asked, drawn again from
//! the same mesh while its box is the same; the fit of the view frames what stands beside it, and it alone when nothing
//! does; a plate looked at itself is framed whole.

use std::sync::Arc;

use qymcad_doc::{ItemRef, LaidRef};
use qymcad_math::{Angle, Box3, Placement, Point3, Rotation3, Span3, Unit3, Vec3, tol};
use qymcad_scene::{BoundsOf, LaidPlate, PlateFramed, SceneCache, scene_bounds};

use crate::kit::{Bench, Kind, ViewAsk};

/// The table of 1650 x 800 mm, its top at the origin of its frame, standing at `world`.
fn table(world: Placement) -> LaidPlate {
    let span = Span3 { min: Point3 { x: -825.0, y: -400.0, z: -33.0 }, max: Point3 { x: 825.0, y: 400.0, z: 0.0 } };
    LaidPlate { item: LaidRef::new("table", 0), span, world, framed: PlateFramed::Alone }
}

#[test]
fn the_fit_frames_the_parts_and_not_the_table_under_them_and_the_table_when_it_stands_alone() {
    let mut bench = Bench::new("scene-plate");
    let root = bench.root();
    let mut cache = SceneCache::default();
    let turned = Placement {
        rotation: Rotation3::about(Unit3::X, Angle::degrees(180.0)),
        shift: Vec3 { x: 100.0, y: -30.0, z: 12.0 },
    };
    for world in [Placement::IDENTITY, turned] {
        let plate = table(world);
        let ask = ViewAsk { plate: Some(plate), ..ViewAsk::default() };
        let alone = bench.scene(&ask, &mut cache);
        let Box3::Spanned(wanted) = Box3::Spanned(plate.span).placed(world) else { panic!("a table of no size") };
        for which in [BoundsOf::All, BoundsOf::Framed] {
            let held = scene_bounds(&alone, which).expect("the table stands");
            assert!(
                held.corners_off(wanted) <= tol::WELD.mm,
                "{which:?}: the table stands at {held:?}, not {wanted:?}"
            );
        }
        assert!(alone.items().iter().any(|item| item.item() == ItemRef::Laid(plate.item)), "the table is no item");
    }

    let part = bench.component(Kind::Part, root, Placement::IDENTITY);
    bench.enter_through(&[part]);
    let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let bare = bench.scene(&ViewAsk::default(), &mut cache);
    let own = scene_bounds(&bare, BoundsOf::All).expect("the block stands");
    let ask = ViewAsk { plate: Some(table(Placement::IDENTITY)), ..ViewAsk::default() };
    let both = bench.scene(&ask, &mut cache);
    let framed = scene_bounds(&both, BoundsOf::Framed).expect("framed");
    let all = scene_bounds(&both, BoundsOf::All).expect("all");
    assert!(framed.corners_off(own) <= tol::WELD.mm, "the fit frames {framed:?}, the block is {own:?}");
    assert!((all.max.x - all.min.x - 1650.0).abs() <= tol::WELD.mm, "the table is out of the scene: {all:?}");
    let whole = LaidPlate { framed: PlateFramed::Whole, ..table(Placement::IDENTITY) };
    let looked_at = bench.scene(&ViewAsk { plate: Some(whole), ..ViewAsk::default() }, &mut cache);
    let framed = scene_bounds(&looked_at, BoundsOf::Framed).expect("framed");
    assert!(framed.corners_off(all) <= tol::WELD.mm, "the table looked at is framed as {framed:?}, not {all:?}");
    assert!(!Arc::ptr_eq(&bare, &both), "the table put in the view makes no other scene");
}
