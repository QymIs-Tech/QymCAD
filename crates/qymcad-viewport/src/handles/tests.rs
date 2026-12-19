//! THE DRAG OF A HANDLE READ BY THE RIGHT HAND: a ring turned counter-clockwise as seen drives its field positive when
//! its axis points at the eye and negative when it points away; an arrow drags along its own direction on the screen;
//! an arrow whose millimetre spans no length on the screen (its plane facing the camera) drives nothing; a ball is hit
//! at its point alone, names its handle when clicked and drives nothing.

use qymcad_doc::Axis3;
use qymcad_pick::ElementId;
use qymcad_select::Modifiers;
use qymcad_tool::{HandleKey, HandleLook, code};
use qymcad_view::{ScreenPoint, ScreenVec};

use super::{Held, Laid, Press, Shape, ToolHandles, Turn, element_of};
use crate::ScreenMove;

/// How near a turn or a length read must stand to the one meant.
const NEAR: f64 = 1e-9;

/// The handles of one shape, its element the first.
fn one(shape: Shape) -> ToolHandles {
    let laid = Laid {
        handle: HandleKey::of(code!("check-handle")),
        shape,
        look: HandleLook::Axis(Axis3::Z),
        held: Held::Rest,
        rate: qymcad_tool::HandleRate::AsDragged,
        item: qymcad_tool::HandleItem::Whole,
        press: Press::Drags,
    };
    ToolHandles { laid: vec![laid], elements: Vec::new() }
}

/// How far a drag of the one handle by `motion` drives its field.
fn driven(handles: &ToolHandles, motion: ScreenMove) -> Option<f64> {
    handles.moved(ElementId { number: 0 }, motion, Modifiers::NONE).map(|moved| moved.by)
}

/// A ring about the middle of a 200 x 200 screen.
fn ring(turn: Turn) -> ToolHandles {
    one(Shape::Ring { centre: ScreenPoint { x: 100.0, y: 100.0 }, rim: Vec::new(), turn })
}

/// A quarter turn counter-clockwise as seen: from the right of the middle to above it, the screen's y running down.
const QUARTER_SEEN_CCW: ScreenMove =
    ScreenMove { from: ScreenPoint { x: 140.0, y: 100.0 }, to: ScreenPoint { x: 100.0, y: 60.0 } };

#[test]
fn a_ring_turned_counter_clockwise_as_seen_is_positive_with_its_axis_at_the_eye() {
    let toward = driven(&ring(Turn::TowardsEye), QUARTER_SEEN_CCW).expect("the ring is a handle");
    let away = driven(&ring(Turn::AwayFromEye), QUARTER_SEEN_CCW).expect("the ring is a handle");
    assert!((toward - 90.0).abs() < NEAR, "the axis at the eye reads {toward} deg, not 90");
    assert!((away + 90.0).abs() < NEAR, "the axis away from the eye reads {away} deg, not -90");
}

#[test]
fn an_arrow_drags_along_its_own_direction_on_the_screen() {
    let arrow = one(Shape::Arrow {
        from: ScreenPoint { x: 0.0, y: 0.0 },
        tip: ScreenPoint { x: 60.0, y: 0.0 },
        per_mm: ScreenVec { x: 2.0, y: 0.0 },
    });
    let along = ScreenMove { from: ScreenPoint { x: 10.0, y: 10.0 }, to: ScreenPoint { x: 30.0, y: 50.0 } };
    let by = driven(&arrow, along).expect("the arrow is a handle");
    assert!((by - 10.0).abs() < NEAR, "20 points along an arrow of 2 points a millimetre read {by} mm, not 10");
}

#[test]
fn an_arrow_of_no_length_on_the_screen_drives_nothing() {
    let flat = one(Shape::Arrow {
        from: ScreenPoint { x: 0.0, y: 0.0 },
        tip: ScreenPoint { x: 0.0, y: 0.0 },
        per_mm: ScreenVec { x: 0.0, y: 0.0 },
    });
    let any = ScreenMove { from: ScreenPoint { x: 10.0, y: 10.0 }, to: ScreenPoint { x: 30.0, y: 50.0 } };
    assert_eq!(driven(&flat, any), None, "an arrow facing the camera drove its field");
}

#[test]
fn an_element_past_the_handles_drives_nothing() {
    let handles = ring(Turn::TowardsEye);
    let past = handles.moved(ElementId { number: 1 }, QUARTER_SEEN_CCW, Modifiers::NONE);
    assert!(past.is_none(), "an element no handle was laid for drove a field");
}

#[test]
fn a_ball_is_hit_and_stands_at_its_point_names_its_handle_and_drags_nothing() {
    let at = ScreenPoint { x: 70.0, y: 30.0 };
    let mut ball = one(Shape::Dot { at });
    ball.laid[0].press = Press::Clicked;
    let element = element_of(0, &ball.laid[0]);
    assert_eq!(element.shape, qymcad_pick::HitShape::Dot(at), "the ball is not hit at its point");
    assert_eq!(
        element.role,
        qymcad_pick::ElementRole::ClickedHandle(qymcad_pick::HandleKind::Dot),
        "the ball is not a handle only clicked"
    );
    let clicked = ball.clicked(ElementId { number: 0 }).map(|click| click.handle);
    assert_eq!(clicked, Some(HandleKey::of(code!("check-handle"))), "the ball clicked names no handle");
    let any = ScreenMove { from: at, to: ScreenPoint { x: 90.0, y: 80.0 } };
    assert_eq!(driven(&ball, any), None, "a ball dragged drove its field");
    assert_eq!(ball.foot(ElementId { number: 0 }), Some(at), "a ball stands off its point");
}
