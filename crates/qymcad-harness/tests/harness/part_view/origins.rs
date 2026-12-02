//! Where a sketch laid by a corner or a vertex puts its origin, where the pointer runs to it, and what the pointer over
//! a panel or over nothing does.

use super::{Aim, Fixture, Point3, code, key, start};

/// A SKETCH LAID BY A CORNER OF A FACE HAS ITS ORIGIN THERE, as the released sketch bound its origin to the corner the
/// point ran to: the block's top clicked by its corner (40, 30), the new sketch is shifted to (40, 30); clicked by the
/// middle of its back edge, the origin goes onto the edge, (20, 30) to where the click falls along it, within 1e-3;
/// clicked in its middle, it is not shifted. A sketch whose origin went onto the geometry says so, as the released one
/// did. Reported behaviour: no point ran over the corners to choose the origin of the sketch.
#[test]
fn a_sketch_laid_by_a_corner_of_a_face_has_its_origin_there() {
    let mut faults = Vec::new();
    for (at, want) in [
        (Point3 { x: 39.8, y: 29.85, z: 10.0 }, Some(qymcad_math::Point2 { x: 40.0, y: 30.0 })),
        (Point3 { x: 20.0, y: 29.85, z: 10.0 }, Some(qymcad_math::Point2 { x: 20.0, y: 30.0 })),
        (Point3 { x: 20.0, y: 15.0, z: 10.0 }, None),
    ] {
        let mut driver = start("sketch-origin-corner");
        Fixture::Block.build(&mut driver).expect("the block");
        driver.put_down().expect("nothing in hand");
        let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
        driver.take(&tool).expect("the sketch taken");
        driver.click_aim(&Aim::Face(at)).expect("the top clicked");
        driver.settle().expect("the program comes to rest");
        let shift = driver.harness().read(|read| read.doc().sketches().iter().last().map(|s| s.frame.shift)).flatten();
        let bound = driver.say(key!("vp-sketch-origin-bound"));
        let said = driver.harness().told().iter().any(|told| told.words == bound);
        driver.quit();
        if said != want.is_some() {
            faults.push(format!("the top clicked at {at:?}: \"{bound}\" said {said}"));
        }
        let got = match shift {
            Some(qymcad_doc::FrameShift::Shifted(by) | qymcad_doc::FrameShift::Turned { at: by, .. }) => Some(by),
            Some(qymcad_doc::FrameShift::Projected) | None => None,
        };
        let same = match (got, want) {
            (Some(a), Some(b)) => a.distance(b) < 1e-3,
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        if !same {
            faults.push(format!("the top clicked at {at:?}: the sketch shifted {shift:?}, wanted {want:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Where a click over a plane wants the origin of the new sketch, and how far from it along the edge it may land: the
/// point of an edge nearest the pointer is taken on the screen, so in a slanting view it stands a little along it.
struct Lands {
    at: qymcad_math::Point2,
    along: f64,
}

/// A SKETCH LAID ON A BASE PLANE BY A VERTEX OF A BODY HAS ITS ORIGIN THERE, as the released sketch ran its origin to
/// the vertices of the bodies over a plane too, then to a point of an edge: XY clicked just beside the block's corner
/// (40, 0, 0), off every face of it, the new sketch is shifted to (40, 0) within 1e-3 and says so; beside the middle of
/// its front edge, onto the edge (y = 0 within 1e-3) by (20, 0) within 0.5 along it (19.8 measured in the default
/// view); XY clicked away from the block, it is not shifted. Reported behaviour: over a base plane the origin of a new
/// sketch ran to no vertex.
#[test]
fn a_sketch_laid_on_a_plane_by_a_vertex_of_a_body_has_its_origin_there() {
    let mut faults = Vec::new();
    for (at, want) in [
        (Point3 { x: 40.4, y: -0.4, z: 0.0 }, Some(Lands { at: qymcad_math::Point2 { x: 40.0, y: 0.0 }, along: 1e-3 })),
        (Point3 { x: 20.0, y: -0.4, z: 0.0 }, Some(Lands { at: qymcad_math::Point2 { x: 20.0, y: 0.0 }, along: 0.5 })),
        (Point3 { x: 25.0, y: -20.0, z: 0.0 }, None),
    ] {
        let mut driver = start("sketch-origin-plane-vertex");
        Fixture::Block.build(&mut driver).expect("the block");
        driver.put_down().expect("nothing in hand");
        let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
        driver.take(&tool).expect("the sketch taken");
        driver.click_aim(&Aim::Space(at)).expect("XY clicked");
        driver.settle().expect("the program comes to rest");
        let plane = driver.harness().read(|read| read.doc().sketches().iter().last().map(|s| s.plane.clone()));
        let shift = driver.harness().read(|read| read.doc().sketches().iter().last().map(|s| s.frame.shift)).flatten();
        let bound = driver.say(key!("vp-sketch-origin-bound"));
        let said = driver.harness().told().iter().any(|told| told.words == bound);
        driver.quit();
        if plane.flatten() != Some(qymcad_doc::SketchPlane::World(qymcad_doc::BasePlane::Xy)) {
            faults.push(format!("XY clicked at {at:?}: no sketch on XY"));
        }
        if said != want.is_some() {
            faults.push(format!("XY clicked at {at:?}: \"{bound}\" said {said}"));
        }
        let got = match shift {
            Some(qymcad_doc::FrameShift::Shifted(by) | qymcad_doc::FrameShift::Turned { at: by, .. }) => Some(by),
            Some(qymcad_doc::FrameShift::Projected) | None => None,
        };
        let same = match (got, &want) {
            (Some(a), Some(b)) => (a.y - b.at.y).abs() < 1e-3 && (a.x - b.at.x).abs() < b.along,
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        if !same {
            faults.push(format!("XY clicked at {at:?}: the sketch shifted {shift:?}, wanted {:?}", want.map(|w| w.at)));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Where the pointer stands with the sketch tool in hand, over which part, and the snap wanted there.
struct Hover {
    /// The part under the pointer.
    fixture: Fixture,
    /// The point of a face or a plane the pointer stands over.
    over: Point3,
    /// The corner a snap stands at, or none.
    want: Option<Point3>,
}

/// A POINT RUNS TO THE CORNER THE ORIGIN OF A SKETCH WOULD GO TO: the sketch tool in hand over the block's top by its
/// corner (40, 30), one dot of a snap stands at that corner, in a ring of the colour of emphasis; by the middle of its
/// back edge, at (20, 30) on the edge; over the middle of the top, none; over the side of a cylinder by the end of its
/// seam, none - a face that is not flat carries no sketch, and its click is refused; over XY just beside the block's
/// corner (40, 0, 0), at that corner.
/// Reported behaviour: no point ran over the corners to choose the origin of the sketch.
#[test]
fn a_point_runs_to_the_corner_the_origin_of_a_sketch_would_go_to() {
    use qymcad_raster::{Anchor, Overlay, OverlayRole};
    let mut faults = Vec::new();
    let hovers = [
        Hover {
            fixture: Fixture::Block,
            over: Point3 { x: 39.8, y: 29.85, z: 10.0 },
            want: Some(Point3 { x: 40.0, y: 30.0, z: 10.0 }),
        },
        Hover {
            fixture: Fixture::Block,
            over: Point3 { x: 20.0, y: 29.85, z: 10.0 },
            want: Some(Point3 { x: 20.0, y: 30.0, z: 10.0 }),
        },
        Hover { fixture: Fixture::Block, over: Point3 { x: 20.0, y: 15.0, z: 10.0 }, want: None },
        Hover { fixture: Fixture::CylinderBody, over: Point3 { x: 30.0, y: 15.0, z: 9.8 }, want: None },
        Hover {
            fixture: Fixture::Block,
            over: Point3 { x: 40.4, y: -0.4, z: 0.0 },
            want: Some(Point3 { x: 40.0, y: 0.0, z: 0.0 }),
        },
    ];
    for hover in hovers {
        let Hover { fixture, over, want } = hover;
        let mut driver = start("sketch-origin-snap");
        fixture.build(&mut driver).expect("the body");
        driver.put_down().expect("nothing in hand");
        let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
        driver.take(&tool).expect("the sketch taken");
        let pos = driver.aim(&Aim::Face(over)).expect("the face on screen");
        driver.rest_over(pos);
        let snaps: Vec<Point3> = driver
            .harness()
            .held(|held| {
                held.follow.ghost().map_or_else(Vec::new, |ghost| {
                    ghost
                        .items
                        .iter()
                        .filter_map(|item| {
                            let Overlay::Glyph {
                                at: Anchor::World { at, shift: _ },
                                glyph: _,
                                role: OverlayRole::Snap,
                            } = item
                            else {
                                return None;
                            };
                            Some(*at)
                        })
                        .collect()
                })
            })
            .unwrap_or_default();
        // the ring about the dot, in the colour of emphasis: one at the dot's place wherever a dot stands
        let rings = driver
            .harness()
            .held(|held| {
                held.follow.ghost().map_or(0, |ghost| {
                    ghost
                        .items
                        .iter()
                        .filter(|item| matches!(item, Overlay::Glyph { role: OverlayRole::SnapRing, .. }))
                        .count()
                })
            })
            .unwrap_or_default();
        driver.quit();
        if rings != snaps.len() {
            faults.push(format!("over {over:?}: {} dots and {rings} rings of emphasis", snaps.len()));
        }
        let same = match (snaps.as_slice(), want) {
            ([one], Some(at)) => one.distance(at) < 1e-3,
            ([], None) => true,
            _ => false,
        };
        if !same {
            faults.push(format!("over {over:?}: snaps at {snaps:?}, wanted {want:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PANEL OVER THE VIEW TAKES THE POINTER ON ALL OF ITSELF: the block drawn, nothing selected; a drag with the left
/// button from the room of the panel left of the view across the block selects nothing, and one with the right button
/// leaves the camera as it was. Reported behaviour: a drag on the empty room of the tree drew a box of selection in the
/// view under it, and the right button there turned the view.
#[test]
fn a_panel_over_the_view_takes_the_pointer_on_all_of_itself() {
    use qymcad_harness::{Button, DragPath};
    let mut driver = start("panel-takes-the-pointer");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("settled");
    let seen = driver.view().expect("the view");
    let clear = seen.clear;
    let before = seen.camera;
    let middle = qymcad_math::single(clear.min.y.midpoint(clear.max.y));
    let under_panel = egui::pos2(qymcad_math::single(clear.min.x) - 40.0, middle);
    let block = driver.on_screen(Point3 { x: 20.0, y: 15.0, z: 10.0 }).expect("the block on screen");
    let across = egui::pos2(block.x + 60.0, block.y + 60.0);
    let mut faults = Vec::new();
    driver
        .drag(&DragPath { from: under_panel, to: across, button: Button::Primary, steps: Some(12) })
        .expect("dragged with the left button");
    driver.settle().expect("settled");
    let picked = driver.harness().read(|read| read.selection().items().len()).unwrap_or(0);
    if picked != 0 {
        faults.push(format!("{picked} items selected by a drag begun on the panel"));
    }
    driver
        .drag(&DragPath { from: under_panel, to: across, button: Button::Secondary, steps: Some(12) })
        .expect("dragged with the right button");
    driver.settle().expect("settled");
    let after = driver.view().expect("the view").camera;
    if after.orbit != before.orbit || after.target != before.target {
        faults.push(format!("the camera turned by a drag begun on the panel: {:?} -> {:?}", before.orbit, after.orbit));
    }
    driver.quit();
    assert!(clear.min.x > 60.0, "GUARD: a panel stands left of the view, its room from {}", clear.min.x);
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CLICK ON NOTHING WITH A TOOL IN HAND SAYS NO FAULT: the block drawn, the extrusion taken and the empty view far
/// from the block clicked - no words of a pick not taken stand. Reported behaviour: the status line said in red that
/// the tool did not take what was clicked, and kept saying it while the pointer stood still.
#[test]
fn a_click_on_nothing_with_a_tool_in_hand_says_no_fault() {
    let mut driver = start("click-on-nothing-no-fault");
    Fixture::Block.build(&mut driver).expect("the block");
    let tool = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&tool).expect("taken");
    let clear = driver.view().expect("the view").clear;
    let empty = egui::pos2(qymcad_math::single(clear.max.x) - 60.0, qymcad_math::single(clear.max.y) - 60.0);
    driver.click(empty).expect("a click on the empty view");
    driver.settle().expect("settled");
    let not_taken = driver.say(key!("tool-pick-not-taken"));
    let said = crate::sketch::words_drawn(&driver).iter().any(|words| words.contains(&not_taken));
    driver.quit();
    assert!(!said, "{not_taken:?} said after a click on the empty view");
}

/// A PANEL OVER THE VIEW TAKES THE HOVER AND THE WHEEL ON ALL OF ITSELF: the block drawn and zoomed in until it fills
/// the view under the panel left of it; the pointer rested on the room of that panel over the block changes no pixel of
/// the room no panel covers (the face under it would light whole, most of it there), and the wheel turned there leaves
/// the camera as it was - while the same rest and wheel in the view light the face under the pointer and zoom. Reported
/// behaviour: the pointer over the empty room of the tree lit the faces under it and the wheel there zoomed the view.
#[test]
fn a_panel_over_the_view_takes_the_hover_and_the_wheel_on_all_of_itself() {
    use qymcad_harness::Driver;
    let mut driver = start("panel-takes-the-hover");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.clear_selection().expect("nothing selected");
    let clear = driver.view().expect("the view").clear;
    let middle = qymcad_math::single(clear.min.y.midpoint(clear.max.y));
    let in_view = egui::pos2(qymcad_math::single(clear.min.x) + 40.0, middle);
    let under_panel = egui::pos2(qymcad_math::single(clear.min.x) - 40.0, middle);
    let block = driver.on_screen(Point3 { x: 20.0, y: 15.0, z: 10.0 }).expect("the block on screen");
    driver.wheel(block, 40.0).expect("zoomed in on the block");
    driver.settle().expect("settled");
    // the pointer first rests in the corner of the window, off the view: the hover lights nothing there
    let away = egui::pos2(2.0, 2.0);
    let rest = |driver: &mut Driver, at: egui::Pos2| {
        driver.rest_over(away);
        driver.calm_frames();
        let before = driver.harness().window_picture().expect("a picture").picture;
        driver.rest_over(at);
        driver.calm_frames();
        let after = driver.harness().window_picture().expect("a picture").picture;
        changed_in(&crate::sketch::Shots { before: &before, after: &after }, clear)
    };
    let lit_in_view = rest(&mut driver, in_view);
    let lit_under_panel = rest(&mut driver, under_panel);
    let camera = driver.view().expect("the view").camera;
    driver.wheel(under_panel, -10.0).expect("the wheel on the panel");
    driver.settle().expect("settled");
    let after_panel = driver.view().expect("the view").camera;
    driver.wheel(in_view, -10.0).expect("the wheel in the view");
    driver.settle().expect("settled");
    let after_view = driver.view().expect("the view").camera;
    driver.quit();
    assert!(clear.min.x > 60.0, "GUARD: a panel stands left of the view, its room from {}", clear.min.x);
    assert!(lit_in_view > 0, "GUARD: the pointer rested in the view over the block lights it");
    assert!(after_view.scale != after_panel.scale, "GUARD: the wheel in the view zooms");
    assert_eq!(lit_under_panel, 0, "the pointer on the panel lit {lit_under_panel} pixels about it");
    assert!(after_panel.scale == camera.scale, "the wheel on the panel zoomed the view");
}

/// How many pixels of the room `clear` differ between two pictures of the window (one pixel a point).
fn changed_in(shots: &crate::sketch::Shots<'_>, clear: qymcad_view::ScreenRect) -> usize {
    let crate::sketch::Shots { before, after } = shots;
    let size = before.size();
    let mut changed = 0;
    for row in 0..size.height {
        for column in 0..size.width {
            let inside = (clear.min.x..clear.max.x).contains(&f64::from(column))
                && (clear.min.y..clear.max.y).contains(&f64::from(row));
            let pixel = qymcad_raster::PixelAt { column, row };
            if inside && before.at(pixel) != after.at(pixel) {
                changed += 1;
            }
        }
    }
    changed
}
