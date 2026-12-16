//! The CAD stands aside while another section is worked in: every body and record of the document is hidden, the base
//! planes too, but the sketch open and what the tool in hand asks for; with the CAD shown, the same items stand.

use qymcad_doc::{AnyId, ItemRef, OffsetBase};
use qymcad_math::{Placement, Point2, Vec2, Vec3};
use qymcad_ops::SketchSeat;
use qymcad_scene::{
    BasePlaneRule, CadBodies, Editing, HiddenBecause, ItemLook, LookAsk, SceneCache, ShowRules, Shown, Standing,
};

use crate::kit::{Bench, Kind, Rect, ViewAsk, datum_in, plane_from, plane_made};

/// One state of the view and what the rule should say of each item of the part.
struct AsideRow {
    name: &'static str,
    ask: ViewAsk,
    /// The items wanted shown; every other one is wanted aside, or shown when the CAD is shown.
    kept: Vec<ItemRef>,
}

/// THE CAD STANDS ASIDE FOR EVERY ITEM BUT THE ONES WORKED ON: a part with a block, a sketch and a datum plane, seen
/// with the CAD shown and aside, with nothing in hand, with its sketch open and with each of the sketch and the plane
/// asked by a tool in hand. With the CAD aside, every item not kept answers "aside" and is missing from the scene, and
/// the base planes asked for are gone; with the CAD shown every item stands.
#[test]
fn the_cad_stands_aside_for_every_item_but_the_sketch_open_and_what_the_tool_in_hand_asks_for() {
    let mut bench = Bench::new("scene-cad-aside");
    let root = bench.root();
    let part = bench.component(Kind::Part, root, Placement::IDENTITY);
    bench.enter_through(&[part]);
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let sketch = bench.sketch_on(SketchSeat::World(qymcad_doc::BasePlane::Xy));
    bench.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 5.0, y: 5.0 } });
    let made = bench.run(&datum_in(part, plane_from(OffsetBase::World(qymcad_doc::BasePlane::Xy), 15.0)));
    let plane = plane_made(&made).expect("GUARD: a datum plane made");
    let body = Bench::item(block);
    let sketch_item = ItemRef::Record(AnyId::Sketch(sketch));
    let plane_item = ItemRef::Record(AnyId::Plane(plane));
    let component = ItemRef::Record(AnyId::Component(part));
    let items = [body, sketch_item, plane_item, component];
    let shown = ShowRules { base_planes: BasePlaneRule::Asked, ..ShowRules::default() };
    let aside = ShowRules { cad: CadBodies::Aside, ..shown };
    let in_hand = |item| vec![ItemLook { item, ask: LookAsk::InHand }];
    let rows = [
        AsideRow { name: "the CAD shown", ask: ViewAsk { show: shown, ..ViewAsk::default() }, kept: items.to_vec() },
        AsideRow { name: "the CAD aside", ask: ViewAsk { show: aside, ..ViewAsk::default() }, kept: Vec::new() },
        AsideRow {
            name: "the CAD aside, the sketch open",
            ask: ViewAsk { show: aside, editing: Editing::Sketch(sketch), ..ViewAsk::default() },
            kept: vec![sketch_item],
        },
        AsideRow {
            name: "the CAD aside, the sketch in hand",
            ask: ViewAsk { show: aside, looks: in_hand(sketch_item), ..ViewAsk::default() },
            kept: vec![sketch_item],
        },
        AsideRow {
            name: "the CAD aside, the plane in hand",
            ask: ViewAsk { show: aside, looks: in_hand(plane_item), ..ViewAsk::default() },
            kept: vec![plane_item],
        },
    ];
    let mut cache = SceneCache::default();
    let mut failures = Vec::new();
    for row in &rows {
        let scene = bench.scene(&row.ask, &mut cache);
        for item in items {
            let rule = bench.shown(&row.ask, item);
            let kept = row.kept.contains(&item);
            let right =
                if kept { matches!(rule, Shown::Yes(_)) } else { rule == Shown::No(HiddenBecause::AsideForAddOn) };
            // the component is drawn as its body: the body answers for both in the scene
            let drawn = match item {
                ItemRef::Record(AnyId::Sketch(_)) => scene.sketch(sketch).is_some(),
                ItemRef::Record(AnyId::Plane(_)) => scene.datums().iter().any(|datum| datum.item == item),
                ItemRef::Body(_) | ItemRef::Record(_) | ItemRef::Laid(_) => {
                    scene.items().iter().any(|shown| shown.owner() == part)
                }
            };
            if !right || drawn != kept {
                failures.push(format!("{}: {item:?} answers {rule:?}, drawn {drawn}", row.name));
            }
        }
        let planes = !scene.base_planes().is_empty();
        if planes != (row.ask.show.cad == CadBodies::Shown) {
            failures.push(format!("{}: the base planes drawn: {planes}", row.name));
        }
    }
    assert_eq!(bench.shown(&rows[0].ask, sketch_item), Shown::Yes(Standing::Own), "GUARD: the sketch stands at rest");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A SKETCH ASKED BESIDE THE COPIES OF AN ADD-ON STANDS while the CAD stands aside, whatever component is worked in, and
/// obeys its tick and the rule of a sketch an operation is made of; in hand it stands over both.
#[test]
fn a_sketch_asked_beside_stands_while_the_cad_is_aside_and_obeys_its_tick() {
    let mut bench = Bench::new("scene-cad-beside");
    let root = bench.root();
    let part = bench.component(Kind::Part, root, Placement::IDENTITY);
    let other = bench.component(Kind::Part, root, Placement::IDENTITY);
    bench.enter_through(&[part]);
    let sketch = bench.sketch_on(SketchSeat::World(qymcad_doc::BasePlane::Xy));
    bench.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 5.0, y: 5.0 } });
    bench.enter_through(&[other]);
    let item = ItemRef::Record(AnyId::Sketch(sketch));
    let show = ShowRules { cad: CadBodies::Aside, ..ShowRules::default() };
    let ticked = |visibility| vec![qymcad_scene::HandShown { item, visibility }];
    let hidden = ticked(qymcad_doc::Visibility::Hidden);
    let ask = |look, hand: &[qymcad_scene::HandShown]| ViewAsk {
        show,
        looks: vec![ItemLook { item, ask: look }],
        hand: hand.to_vec(),
        ..ViewAsk::default()
    };
    let stands = Shown::Yes(Standing::Own);
    assert_eq!(bench.shown(&ask(LookAsk::Beside, &[]), item), stands, "beside, not ticked");
    let off = bench.shown(&ask(LookAsk::Beside, &hidden), item);
    assert_eq!(off, Shown::No(HiddenBecause::HandHidden), "beside, its tick off");
    let aside = ViewAsk { show, ..ViewAsk::default() };
    assert_eq!(bench.shown(&aside, item), Shown::No(HiddenBecause::AsideForAddOn), "asked by nobody");
}
