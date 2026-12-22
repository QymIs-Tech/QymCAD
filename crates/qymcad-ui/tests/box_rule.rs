//! THE ONE RULE OF A BOX AT THE GEOMETRY, by a table over what a box stands by: the shape it sizes on a sheet laid
//! flat, a shape at the edge of the view, a point alone, the arrow of a handle, handles and gizmos kept in sight, the
//! balls of the points of a stock, handles scattered round the view with a gap by the point, a mate at the right edge,
//! the model where there is room beside it, the place clicked where there is none. Every row: the whole box inside the
//! view, clear of all the row names.
//!
//! A test target of its own: it reads the rule through the crate's doors alone.

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use qymcad_pick::{HitShape, ScreenSegment};
use qymcad_ui::{Laying, Side, Spot, place_box, shape_spot};
use qymcad_view::ScreenPoint;

/// The view of the checks: a canvas of 1000 x 700 at the origin of the screen.
fn view() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))
}

/// How near a box must stay to a lone point it stands by: the released box stood within 250 px of it.
const NEAR_A_POINT: f32 = 250.0;

/// How far the box keeps from the arrow of a handle, px: the released contract measured every pixel of the arrow at
/// least 20 px from the words of the box.
const OFF_AN_ARROW: f32 = 20.0;

/// How much room a mate keeps around it, px: the released check grew the box by 4 px before it asked whether the box
/// lay over the mate.
const MATE_ROOM: f32 = 4.0;

/// A row of the rule's table: what the box stands by, its size, what is kept in sight and where the model stands; what
/// the laid box must keep clear of, the side it must take, how near the point it must stay.
struct PlaceRow {
    why: &'static str,
    spot: Spot,
    size: Vec2,
    kept: Vec<Rect>,
    model: Option<Rect>,
    clear_of: Vec<Rect>,
    side: Option<Side>,
    near: Option<f32>,
    clicked: Option<Pos2>,
    view: Rect,
}

/// A row with nothing kept in sight, no model, no side asked and no nearness asked.
fn plain(why: &'static str, spot: Spot, size: Vec2, clear_of: Vec<Rect>) -> PlaceRow {
    PlaceRow {
        why,
        spot,
        size,
        kept: Vec::new(),
        model: None,
        clear_of,
        side: None,
        near: None,
        clicked: None,
        view: view(),
    }
}

/// The rectangle of a sheet's shape from its four corners, as the released `sheet_spot` read it.
fn shape_of(corners: [Pos2; 4]) -> Rect {
    corners.iter().fold(Rect::NOTHING, |all, corner| all.union(Rect::from_center_size(*corner, Vec2::ZERO)))
}

/// The arrow of a handle laid from the middle of the view straight up, 60 px long, as the view lays the arrow of the
/// height of a rectangle 40 x 30 extruded by 10 mm.
fn arrow() -> ScreenSegment {
    ScreenSegment { from: ScreenPoint { x: 500.0, y: 400.0 }, to: ScreenPoint { x: 500.0, y: 340.0 } }
}

/// The 27 balls of the points of the box of a stock 44 x 34 x 11 mm as the view lays them seen from the front right:
/// X along the screen down to the right by (140, 81) px, Y up to the right by (108, -62), Z up by 40 px a half.
fn balls() -> Vec<Pos2> {
    let steps = [0.0_f32, 1.0, 2.0];
    let mut balls = Vec::new();
    for x in steps {
        for y in steps {
            for z in steps {
                balls.push(pos2(416.0 + 140.0 * x + 108.0 * y, 442.0 + 81.0 * x - 62.0 * y - 40.0 * z));
            }
        }
    }
    balls
}

fn rows() -> Vec<PlaceRow> {
    let rectangle = shape_of([pos2(300.0, 200.0), pos2(600.0, 200.0), pos2(600.0, 450.0), pos2(300.0, 450.0)]);
    let at_edge = shape_of([pos2(800.0, 300.0), pos2(990.0, 300.0), pos2(990.0, 400.0), pos2(800.0, 400.0)]);
    let lone = pos2(500.0, 350.0);
    let tip = arrow();
    let arrow_rect = Rect::from_two_pos(pos2(500.0, 400.0), pos2(500.0, 340.0));
    let arrow_spot = shape_spot(&HitShape::Segment(tip)).expect("an arrow has a spot");
    // a datum point's three arrows and its ring, as the view lays them about the point at (400, 300)
    let handles = vec![
        Rect::from_min_max(pos2(404.0, 296.0), pos2(470.0, 304.0)),
        Rect::from_min_max(pos2(396.0, 230.0), pos2(404.0, 296.0)),
        Rect::from_min_max(pos2(340.0, 300.0), pos2(400.0, 350.0)),
        Rect::from_min_max(pos2(350.0, 250.0), pos2(450.0, 350.0)),
    ];
    let mate = Rect::from_min_max(pos2(940.0, 330.0), pos2(980.0, 370.0));
    // the four strips along the edges of the view: their whole is the view, so no side of it holds a box
    let scattered = vec![
        Rect::from_min_max(pos2(10.0, 40.0), pos2(990.0, 100.0)),
        Rect::from_min_max(pos2(10.0, 600.0), pos2(990.0, 690.0)),
        Rect::from_min_max(pos2(10.0, 100.0), pos2(100.0, 600.0)),
        Rect::from_min_max(pos2(900.0, 100.0), pos2(990.0, 600.0)),
    ];
    let model = Rect::from_min_max(pos2(250.0, 250.0), pos2(450.0, 450.0));
    vec![
        plain(
            "the box of a rectangle stands beside it, not over it",
            Spot { at: pos2(600.0, 450.0), subject: rectangle },
            vec2(240.0, 120.0),
            vec![rectangle],
        ),
        PlaceRow {
            side: Some(Side::Left),
            ..plain(
                "a shape at the right edge takes the box on its other side",
                Spot { at: pos2(990.0, 300.0), subject: at_edge },
                vec2(240.0, 120.0),
                vec![at_edge],
            )
        },
        PlaceRow {
            near: Some(NEAR_A_POINT),
            ..plain(
                "a point alone - the centre of a circle being sized - is all the box keeps clear of",
                Spot { at: lone, subject: Rect::NOTHING },
                vec2(200.0, 80.0),
                vec![Rect::from_center_size(lone, Vec2::splat(1.0))],
            )
        },
        plain(
            "the box by an arrow keeps 20 px off every pixel of it",
            arrow_spot,
            qymcad_ui::FIRST_SIZE,
            vec![arrow_rect.expand(OFF_AN_ARROW)],
        ),
        PlaceRow {
            kept: handles.clone(),
            ..plain(
                "the box of a datum point covers none of its arrows and rings",
                Spot { at: pos2(400.0, 300.0), subject: Rect::NOTHING },
                qymcad_ui::FIRST_SIZE,
                handles,
            )
        },
        plain(
            "the box of a mate at the right edge of the view does not lie over it",
            Spot { at: mate.right_center(), subject: mate },
            qymcad_ui::FIRST_SIZE,
            vec![mate.expand(MATE_ROOM)],
        ),
        PlaceRow {
            kept: balls()
                .iter()
                .filter_map(|at| shape_spot(&HitShape::Dot(qymcad_ui::screen_of(*at))))
                .map(|spot| spot.subject)
                .collect(),
            ..plain(
                "the box of a setup by the top of its part covers none of the balls of the points of its stock",
                Spot { at: pos2(700.0, 375.0), subject: Rect::from_min_max(pos2(520.0, 300.0), pos2(700.0, 450.0)) },
                qymcad_ui::FIRST_SIZE,
                balls().iter().map(|at| Rect::from_center_size(*at, Vec2::splat(1.0))).collect(),
            )
        },
        PlaceRow {
            kept: scattered.clone(),
            // the gap the strips leave runs 300 points down from the top strip: the box stands in it, by the point
            near: Some(NEAR_A_POINT),
            ..plain(
                "handles scattered round the whole view leave a gap by the point, and the box takes it",
                Spot { at: pos2(500.0, 250.0), subject: Rect::NOTHING },
                qymcad_ui::FIRST_SIZE,
                scattered,
            )
        },
        between_panels(),
        PlaceRow {
            model: Some(model),
            ..plain(
                "a box by a picked face keeps off the model where there is room beside it",
                Spot { at: pos2(350.0, 350.0), subject: Rect::NOTHING },
                qymcad_ui::FIRST_SIZE,
                vec![model],
            )
        },
    ]
}

/// The view between the panels of a workbench, 653 px, the part fitted in it 444 px across, the outline of its top
/// picked by a click on its left edge: no side of the part holds a box of every section, 265 x 510.
fn between_panels() -> PlaceRow {
    let view = Rect::from_min_max(pos2(337.0, 0.0), pos2(990.0, 700.0));
    let outline = Rect::from_min_max(pos2(441.0, 128.0), pos2(885.0, 572.0));
    let clicked = pos2(441.0, 350.0);
    PlaceRow {
        clicked: Some(clicked),
        view,
        model: Some(outline),
        ..plain(
            "a box with no room beside the outline it was opened on never covers the place clicked",
            Spot { at: outline.right_center(), subject: outline },
            vec2(265.0, 510.0),
            vec![Rect::from_center_size(clicked, Vec2::splat(1.0))],
        )
    }
}

#[test]
fn every_box_stands_beside_what_it_sizes_clear_of_what_is_kept_in_sight_and_inside_the_view() {
    let mut failures = Vec::new();
    for row in rows() {
        let laid = place_box(&Laying {
            spot: row.spot,
            size: row.size,
            view: row.view,
            kept: &row.kept,
            avoid: &[],
            model: row.model,
            clicked: row.clicked,
            was: None,
        });
        let the_box = Rect::from_min_size(laid.at, row.size);
        if !row.view.contains_rect(the_box) {
            failures.push(format!("{}: the box {the_box:?} stands out of the view", row.why));
        }
        if the_box.contains(row.spot.at) {
            failures.push(format!("{}: the box {the_box:?} covers the point {:?} it stands by", row.why, row.spot.at));
        }
        for clear in &row.clear_of {
            if the_box.intersects(*clear) {
                failures.push(format!("{}: the box {the_box:?} lies over {clear:?}", row.why));
            }
        }
        if let Some(side) = row.side
            && laid.side != side
        {
            failures.push(format!("{}: the box took the side {:?}, not {side:?}", row.why, laid.side));
        }
        if let Some(near) = row.near
            && the_box.center().distance(row.spot.at) >= near
        {
            failures.push(format!("{}: the box {the_box:?} went {near} px or more from its point", row.why));
        }
    }
    assert!(failures.is_empty(), "{} rows failed:\n{}", failures.len(), failures.join("\n"));
}
