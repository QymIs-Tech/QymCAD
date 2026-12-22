//! The box of the tool and the field at its arrow in a view with no room for both beside it: neither stands over the
//! other.
//!
//! A module of `tests/frame.rs`: it drives the window of that target ([`Bench`]) and reads where its boxes stand.

use super::*;

/// How many rows the box of the tool holds: as many as that of a contour with its sections open.
const ROWS: usize = 18;

/// The captions the boxes of the checks are as wide as: 245, 320 and 415 points of words, so that beside the arrow and
/// its field a box has room, has room without the field alone, or has none.
const CAPTIONS: [qymcad_phrase::Key; 3] =
    [key!("sk-driver-name-hint"), key!("sk-enter-apply-expr"), key!("cmd-keep-surface-hint")];

/// A window with a tool whose first field stands at its arrow, the box of the tool [`ROWS`] tall and as wide as the
/// sentence `caption`.
fn tall_box(caption: qymcad_phrase::Key) -> Bench {
    let mut bench = Bench::new();
    bench.held.spec.fields[0].anchor = FieldAnchor::AtHandle(arrow());
    bench.held.spec.box_place = BoxPlace::ByHandle(arrow());
    for row in 0..ROWS {
        let key = FieldKey::new(&format!("row-{row}")).expect("a field code");
        bench.held.spec.fields.push(length(key, caption, FeatureField::Depth));
    }
    bench
}

/// Where the area `name` of the frame of the checks stood last.
fn area(bench: &Bench, name: impl egui::AsIdSalt) -> Rect {
    let id = Id::new("the frame of the checks").with(name);
    bench.ctx.memory(|memory| memory.area_rect(id)).expect("the box is drawn")
}

/// Where the two boxes stand.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Boxes {
    whole: Rect,
    field: Rect,
}

impl Boxes {
    fn of(bench: &Bench) -> Boxes {
        Boxes { whole: area(bench, "box"), field: area(bench, ("at", arrow().as_str())) }
    }
}

/// NO FIELD AT THE GEOMETRY STANDS UNDER THE BOX OF THE TOOL, NOR OVER IT, wherever on the screen its arrow points: the
/// arrow laid over the whole window by steps, the frames drawn to rest, the two boxes apart and still. The box keeps
/// off the arrow too wherever one side of it holds the box. Reported behaviour: the depth of a contour lay over the
/// diameter and the feed of the box, or the box over the depth.
#[test]
fn the_box_of_the_tool_and_the_field_at_its_arrow_never_stand_one_over_the_other() {
    let mut faults = Vec::new();
    let mut roomy = 0;
    for caption in CAPTIONS {
        for (along, down) in (1_u8..16).flat_map(|along| (1_u8..6).map(move |down| (along, down))) {
            let (along, down) = (f32::from(along) * 50.0, f32::from(down) * 100.0);
            let mut bench = tall_box(caption);
            let from = ScreenPoint { x: along.into(), y: (down + 60.0).into() };
            let to = ScreenPoint { x: along.into(), y: down.into() };
            let shape = HitShape::Segment(ScreenSegment { from, to });
            bench.handles = vec![HandleOnScreen { handle: arrow(), shape, foot: Some(from) }];
            for _frame in 0..4 {
                let _drawn = bench.frame(Vec::new());
            }
            let stood = Boxes::of(&bench);
            let _again = bench.frame(Vec::new());
            let Boxes { whole, field } = Boxes::of(&bench);
            assert!(whole.height() > SCREEN.y / 2.0, "GUARD: the box of the tool is not tall: {whole:?}");
            let at = format!("the arrow at {along}, {down}: the box {whole:?} and the field {field:?}");
            if stood != (Boxes { whole, field }) {
                faults.push(format!("{at} stood at {stood:?} a frame before"));
            }
            if whole.intersects(field) {
                faults.push(format!("{at} stand one over the other"));
            }
            // the arrow as drawn, its tip and its foot in it
            let drawn = Rect::from_min_max(Pos2::new(along, down), Pos2::new(along, down + 60.0)).expand(8.0);
            let beside = (along - 60.0).max(SCREEN.x - along - 60.0) > whole.width();
            roomy += usize::from(beside);
            if beside && whole.intersects(drawn) {
                faults.push(format!("{at}: the box stands over the arrow"));
            }
        }
    }
    assert!(roomy > 0, "GUARD: no arrow leaves room for the box beside it");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A BOX PUT BY HAND OVER THE FIELD STAYS WHERE IT WAS PUT, AND THE FIELD STEPS ASIDE: the box dragged by its caption
/// onto the field at the arrow.
#[test]
fn the_field_at_the_arrow_steps_aside_from_the_box_put_over_it_by_hand() {
    let mut bench = tall_box(key!("sk-driver-name-hint"));
    bench.held.spec.fields.truncate(6);
    let from = ScreenPoint { x: 60.0, y: 200.0 };
    let shape = HitShape::Segment(ScreenSegment { from, to: ScreenPoint { x: 60.0, y: 140.0 } });
    bench.handles = vec![HandleOnScreen { handle: arrow(), shape, foot: Some(from) }];
    for _frame in 0..4 {
        let _drawn = bench.frame(Vec::new());
    }
    let stood = Boxes::of(&bench);
    let grip = stood.whole.min + vec2(3.0, 3.0);
    let to = stood.field.min + vec2(3.0, 3.0);
    let press = |pos: Pos2, pressed: bool| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for event in [
        Event::PointerMoved(grip),
        press(grip, true),
        Event::PointerMoved(grip + (to - grip) / 2.0),
        Event::PointerMoved(to),
        press(to, false),
    ] {
        let _drawn = bench.frame(vec![event]);
    }
    let _still = bench.frame(Vec::new());
    let Boxes { whole, field } = Boxes::of(&bench);
    assert!((whole.min - stood.field.min).length() < 2.0, "the box is not where it was put: {stood:?}, {whole:?}");
    assert!(!whole.intersects(field), "the field stands under the box: {whole:?}, {field:?}");
}
