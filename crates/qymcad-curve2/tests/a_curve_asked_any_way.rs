//! A curve is the same curve however it is asked, for every kind a sketch lays (the line `y = 1`, the circle of
//! radius 5 and its upper half, the ellipse 8 by 4 and its upper half, an open and a closed spline): its points are
//! laid within the sag of 0.005 mm at a quarter, a half and three quarters of every chord; the nearest place to a
//! point set 0.7 off along the normal is 0.7 off and square to it; the nearest place of a spline is never farther
//! than a dense search of 20 000 places finds (200 000 at a tight bend of a large spline); a piece is the same curve
//! over a shorter run, round the start of a closed one too; an open kind stretched to a wall goes on its own way; the
//! image of a curve through a shift, a turn and a mirror is the mapped curve, and a mirror turns an arc the other way
//! round while a turn does not; a nearly straight spline is laid in fewer points than a zigzag.

use core::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

use qymcad_curve2::{Arc2, Closure, Curve, EllipseArc2, End, Map2, MeetReach, Segment2, Span, Sweep};
use qymcad_math::{Angle, Handedness, Length, Point2, Vec2};

#[macro_use]
#[path = "common/line.rs"]
mod line;
#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{even_points, points, share_of, spline};
#[path = "common/kinds.rs"]
mod kinds;
use kinds::{kind_of, kinds};

/// The sag the released program laid every curve of a sketch within.
const SAG: f64 = 0.005;

#[test]
fn every_kind_is_laid_out_within_the_sag() {
    let mut failures = Vec::new();
    for k in kinds() {
        let laid = k.curve.polyline(Length::mm(SAG));
        let mut worst: f64 = 0.0;
        for w in laid.windows(2) {
            for share in [0.25, 0.5, 0.75] {
                let q = w[0].lerp(w[1], share);
                worst = worst.max(k.curve.nearest(q).point.distance(q));
            }
        }
        if laid.len() < 2 || worst > SAG + 1e-12 {
            failures.push(format!("{}: {} points, a chord strays {worst:.4} mm from the curve", k.name, laid.len()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_nearest_place_of_every_kind_lies_square_to_the_point() {
    let mut failures = Vec::new();
    for k in kinds() {
        let t = share_of(&k.curve, 0.4);
        let normal = k.curve.tangent(t).expect("a tangent").left().get();
        let p = k.curve.at(t) + normal * 0.7;
        let at = k.curve.nearest(p);
        let along = k.curve.tangent(at.t).expect("a tangent there").get();
        let lean = (p - at.point).dot(along).abs();
        let off = at.point.distance(p);
        if (off - 0.7).abs() > 1e-6 || lean > 1e-6 {
            failures.push(format!("{}: the nearest place is {off:.6} off, leaning {lean:e}, not 0.7 square", k.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The nearest of `count` even places of `curve` to `q`.
fn dense(curve: &Curve, count: u32, q: Point2) -> f64 {
    even_points(curve, count).iter().map(|p| p.distance(q)).fold(f64::MAX, f64::min)
}

#[test]
fn the_nearest_place_of_a_spline_is_no_farther_than_a_dense_search_finds() {
    // a blob with a notch, its top node dragged down; the point at the end answered 42 mm off its offset by 2
    let nodes =
        points(&[[-22.0, 6.0], [-14.0, 14.0], [-3.0, 7.0], [7.0, 23.0], [21.0, 9.0], [10.0, -9.0], [-17.0, -14.0]]);
    let blob = spline(nodes, Closure::Closed);
    let dense_places = even_points(&blob, 20_000);
    let grid = (0..=60_u32)
        .flat_map(|i| (0..=60_u32).map(move |j| p!(-30.0 + f64::from(i), -20.0 + 0.75 * f64::from(j))))
        .chain([p!(7.039_731_355_623_767, 20.901_495_777_491_668)]);
    let mut misses = Vec::new();
    for q in grid {
        let found = blob.nearest(q).point.distance(q);
        let best = dense_places.iter().map(|d| d.distance(q)).fold(f64::MAX, f64::min);
        if found > best + 1e-3 {
            misses.push(format!("at {q:?} the nearest place stands {found:.3} off, a dense search finds {best:.3}"));
        }
    }
    assert!(misses.is_empty(), "{} of 3 722 points: {}", misses.len(), misses.first().cloned().unwrap_or_default());
}

#[test]
fn the_nearest_place_at_a_tight_bend_of_a_large_spline_is_the_nearer_dip() {
    let nodes = points(&[
        [-62.0, 202.0],
        [-125.0, 161.0],
        [-159.0, 115.0],
        [-85.0, 98.0],
        [-163.0, 58.0],
        [-256.0, 59.0],
        [-228.0, -7.0],
        [-139.0, 39.0],
        [-136.0, -32.0],
        [-167.0, -95.0],
        [-83.0, -127.0],
        [-66.0, -64.0],
        [-26.0, -117.0],
        [88.0, -88.0],
        [48.0, -52.0],
        [131.0, -41.0],
        [158.0, -85.0],
        [229.0, -24.0],
        [132.0, 18.0],
        [181.0, 55.0],
        [112.0, 147.0],
        [62.0, 105.0],
        [60.0, 164.0],
        [155.0, 186.0],
        [83.0, 231.0],
        [27.0, 182.0],
        [21.0, 238.0],
        [-58.0, 240.0],
        [-174.0, 267.0],
        [-299.0, 247.0],
        [-422.0, 161.0],
        [-378.0, 85.0],
        [-304.0, 161.0],
        [-284.0, 212.0],
        [-197.0, 177.0],
        [-277.0, 112.0],
        [-196.0, 123.0],
        [-169.0, 191.0],
        [-98.0, 215.0],
    ]);
    let large = spline(nodes, Closure::Closed);
    let q = p!(-273.415_939_412_381_1, 112.596_017_405_081_21);
    let best = dense(&large, 200_000, q);
    let found = large.nearest(q).point.distance(q);
    assert!(found < best + 1e-3, "the nearest place stands {found:.4} off, a dense search finds {best:.4}");
}

/// A run of a curve by the shares of its range it starts and ends at.
#[derive(Clone, Copy, Debug)]
struct Run {
    from: f64,
    to: f64,
}

#[test]
fn a_piece_of_every_kind_is_the_same_curve_over_a_shorter_run() {
    let mut failures = Vec::new();
    for k in kinds() {
        let c = &k.curve;
        // round the start of a closed curve: from 0.8 on through the seam to 0.3
        let runs = if c.is_closed() {
            [Run { from: 0.0, to: 0.37 }, Run { from: 0.37, to: 1.0 }, Run { from: 0.8, to: 0.3 }]
        } else {
            [Run { from: 0.0, to: 0.37 }, Run { from: 0.37, to: 0.71 }, Run { from: 0.71, to: 1.0 }]
        };
        for run in runs {
            let span = Span { from: share_of(c, run.from), to: share_of(c, run.to) };
            let piece = c.piece(span);
            let label = format!("{} over {run:?}", k.name);
            if kind_of(&piece) != kind_of(c) {
                failures.push(format!("{label}: a {} came out of a {}", kind_of(&piece), kind_of(c)));
                continue;
            }
            let Some(ends) = piece.ends() else {
                failures.push(format!("{label}: the piece has no ends"));
                continue;
            };
            if ends.start.distance(c.at(span.from)) > 1e-9 || ends.end.distance(c.at(span.to)) > 1e-9 {
                failures.push(format!("{label}: the piece runs {ends:?}"));
            }
            let worst = (0..=400_u32)
                .map(|i| piece.at(share_of(&piece, f64::from(i) / 400.0)))
                .map(|q| c.nearest(q).point.distance(q))
                .fold(0.0, f64::max);
            let leaves = piece.tangent(piece.range().from).expect("a tangent").get();
            let curve_leaves = c.tangent(span.from).expect("a tangent").get();
            let turn = leaves.cross(curve_leaves).abs() + (1.0 - leaves.dot(curve_leaves)).abs();
            if worst > 1e-6 || turn > 1e-9 {
                failures.push(format!("{label}: the piece strays {worst:e} mm off, or leaves another way ({turn:e})"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_open_kind_stretches_along_its_own_way_to_a_curve() {
    // a line or a spline is stretched to the upright x = 14 from its finish and to x = -14 from its start; an arc of a
    // circle or of an ellipse, the upper half of its curve, goes on round below to the upright x = 0 from either end
    let wall = |x: f64| line!(p!(x, -40.0) => p!(x, 40.0));
    let mut failures = Vec::new();
    for k in kinds().into_iter().filter(|k| !k.curve.is_closed()) {
        for end in [End::Finish, End::Start] {
            let round = matches!(k.curve, Curve::Round(_) | Curve::Oval(_));
            let x = if round {
                0.0
            } else {
                match end {
                    End::Finish => 14.0,
                    End::Start => -14.0,
                }
            };
            let label = format!("{} from its {end:?}", k.name);
            let Some(longer) = k.curve.stretched(end, &wall(x)) else {
                failures.push(format!("{label}: it did not reach the line x = {x}"));
                continue;
            };
            let Some(ends) = longer.ends() else {
                failures.push(format!("{label}: the stretched curve has no ends"));
                continue;
            };
            let reached = match end {
                End::Finish => ends.end,
                End::Start => ends.start,
            };
            if round && reached.y > -1.0 {
                failures.push(format!("{label}: it did not go on round below to x = 0, it ends at {reached:?}"));
            }
            if (reached.x - x).abs() > 1e-7 {
                failures.push(format!("{label}: it ends at {reached:?}, not on x = {x}"));
            }
            let off = (0..=100_u32)
                .map(|i| k.curve.at(share_of(&k.curve, f64::from(i) / 100.0)))
                .map(|q| longer.nearest(q).point.distance(q))
                .fold(0.0, f64::max);
            if off > 1e-6 {
                failures.push(format!("{label}: the curve it was is {off:e} mm off the longer one"));
            }
            let kept_end = end_parameter(&k.curve, end);
            let kept = k.curve.at(kept_end);
            let was = k.curve.tangent(kept_end).expect("a tangent").get();
            let is = longer.tangent(longer.nearest(kept).t).expect("a tangent").get();
            if was.cross(is).abs() > 1e-6 {
                failures.push(format!("{label}: it turns where it was cut off"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The parameter of `end` of `curve`.
fn end_parameter(curve: &Curve, end: End) -> f64 {
    match end {
        End::Finish => curve.range().to,
        End::Start => curve.range().from,
    }
}

#[test]
fn every_kind_moved_turned_and_mirrored_is_its_image() {
    let mirror = Map2::mirror(Segment2 { from: p!(-1.0, -4.0), to: p!(3.0, 5.0) }).expect("a line");
    let maps = [Map2::shift(Vec2 { x: 7.0, y: -3.0 }), Map2::turn(p!(2.0, 1.0), Angle::radians(0.7)), mirror];
    let mut failures = Vec::new();
    for k in kinds() {
        for (m, map) in maps.iter().enumerate() {
            let image = k.curve.mapped(*map);
            if kind_of(&image) != kind_of(&k.curve) {
                failures.push(format!("{} through map {m}: a {} came out", k.name, kind_of(&image)));
                continue;
            }
            // a whole circle or ellipse runs counter-clockwise whatever the map: through a mirror its points follow,
            // its parameters run the other way round
            let whole = k.curve.is_closed() && !matches!(k.curve, Curve::Spline(_));
            let by_parameter = !whole || map.handedness() == Handedness::Kept;
            let worst = (0..=200_u32)
                .map(|i| f64::from(i) / 200.0)
                .map(|share| {
                    let want = map.point(k.curve.at(share_of(&k.curve, share)));
                    if by_parameter {
                        image.at(share_of(&image, share)).distance(want)
                    } else {
                        image.nearest(want).point.distance(want)
                    }
                })
                .fold(0.0, f64::max);
            if worst > 1e-9 {
                failures.push(format!("{} through map {m}: the image is {worst:e} mm off the mapped curve", k.name));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A mirror of the quarter arc and where the middle of its copy must stand.
struct Mirrored {
    name: &'static str,
    map: Map2,
    middle: Point2,
}

#[test]
fn an_arc_mirrored_about_a_line_or_a_point_runs_through_the_image_of_its_middle() {
    // the quarter about the origin, counter-clockwise from (10, 0) to (0, 10): its middle at (d, d)
    let quarter = Curve::Round(Arc2 {
        centre: Point2::ORIGIN,
        radius: 10.0,
        start: Angle::ZERO,
        sweep: Sweep::Part(Angle::radians(FRAC_PI_2)),
    });
    let d = 10.0 * FRAC_1_SQRT_2;
    let about_line = Map2::mirror(Segment2 { from: p!(20.0, 0.0), to: p!(20.0, 1.0) }).expect("the upright x = 20");
    let about_point = Map2::turn(p!(20.0, 0.0), Angle::HALF_TURN);
    let mirrors = [
        Mirrored { name: "about x = 20", map: about_line, middle: p!(40.0 - d, d) },
        Mirrored { name: "about (20, 0)", map: about_point, middle: p!(40.0 - d, -d) },
    ];
    let mut failures = Vec::new();
    for mirrored in mirrors {
        let copy = quarter.mapped(mirrored.map);
        let middle = copy.at(share_of(&copy, 0.5));
        if middle.distance(mirrored.middle) > 1e-6 {
            let want = mirrored.middle;
            failures.push(format!("mirrored {}: the middle of the copy is at {middle:?}, not {want:?}", mirrored.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn spline_tessellation_is_adaptive() {
    let straight = spline(points(&[[0.0, 0.0], [10.0, 0.1], [20.0, 0.0], [30.0, 0.1]]), Closure::Open);
    let curvy = spline(points(&[[0.0, 0.0], [10.0, 12.0], [20.0, -12.0], [30.0, 0.0]]), Closure::Open);
    let straight = straight.polyline(Length::mm(SAG)).len();
    let curvy = curvy.polyline(Length::mm(SAG)).len();
    assert!(curvy > straight, "a curved spline is laid more densely: curvy {curvy}, straight {straight}");
    assert!(straight < 30, "a nearly straight spline is not laid in {straight} points");
}

#[test]
fn a_turned_ellipse_is_met_by_its_major_axis_at_an_eighth_from_either_end() {
    let turned = Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: 3.0, y: 3.0 },
        minor: Vec2 { x: -FRAC_1_SQRT_2, y: FRAC_1_SQRT_2 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    });
    let axis = line!(p!(-4.0, -4.0) => p!(4.0, 4.0));
    let mut on_axis: Vec<f64> = axis.meet(&turned, MeetReach::Touch).iter().map(|m| m.on_first).collect();
    on_axis.sort_by(f64::total_cmp);
    assert!(
        on_axis.len() == 2 && (on_axis[0] - 0.125).abs() < 1e-6 && (on_axis[1] - 0.875).abs() < 1e-6,
        "the axis meets the ellipse at {on_axis:?} of its way, not at 0.125 and 0.875"
    );
}

/// A place asked for within a distance is the nearest place where that is as near, and none where it is farther: for
/// every kind, points in a net over its box and past it, and its own ends.
#[test]
fn the_place_within_a_distance_is_the_nearest_place_or_none() {
    let mut failures = Vec::new();
    for k in kinds() {
        let ends = k.curve.ends().into_iter().flat_map(|ends| [ends.start, ends.end]);
        let net = (-12..=12).flat_map(|i| (-12..=12).map(move |j| Point2 { x: f64::from(i), y: f64::from(j) }));
        for p in net.chain(ends) {
            let nearest = k.curve.nearest(p);
            let off = nearest.point.distance(p);
            for within in [0.0, 0.1, 1.0, 5.0] {
                match k.curve.nearest_within(p, Length::mm(within)) {
                    Some(at) if (at.point.distance(p) - off).abs() > 1e-9 => {
                        failures.push(format!("{}: {p:?} within {within}: {:?}, not {off}", k.name, at.point));
                    }
                    Some(_) if off > within + 1e-9 => {
                        failures.push(format!("{}: {p:?} stands {off} off, answered within {within}", k.name));
                    }
                    None if off < within - 1e-9 => {
                        failures.push(format!("{}: {p:?} stands {off} off, not found within {within}", k.name));
                    }
                    Some(_) | None => {}
                }
            }
        }
    }
    failures.truncate(12);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// NO CURVE LEAVES THE BOX IT IS HELD IN ([`Curve::held_in`]): every point every kind is laid as, turned every 15
/// degrees and stood far off, whole and in part, lies in the box read off its numbers, and so does its exact box.
#[test]
fn a_curve_never_leaves_the_box_it_is_held_in() {
    let mut out = Vec::new();
    for k in kinds() {
        for turn in 0..24_u32 {
            let map = Map2::turn(p!(3.0, -2.0), Angle::degrees(15.0 * f64::from(turn)))
                .then(Map2::shift(Vec2 { x: 40.0 * f64::from(turn), y: -25.0 }));
            let whole = k.curve.mapped(map);
            let part = whole.piece(Span { from: share_of(&whole, 0.2), to: share_of(&whole, 0.7) });
            for curve in [whole, part] {
                let held = curve.held_in();
                let strays = curve.polyline(Length::mm(SAG)).into_iter().any(|p| held.distance(p) > 1e-9);
                let corners = curve.bounds().corners().expect("a curve has a box");
                if strays || corners.into_iter().any(|p| held.distance(p) > 1e-9) {
                    out.push(format!("{} turned {} deg", k.name, 15 * turn));
                }
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}
