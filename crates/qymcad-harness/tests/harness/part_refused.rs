//! WHAT A BLEND LIGHTS IN THE VIEW BEFORE ENTER, driven through the window: the edge its refusal names, and the chain
//! of tangent edges it takes. A REFUSED BLEND LIGHTS ITS EDGE: on the block 40 x 30 x 10 the top front edge taken by
//! the fillet, and by the chamfer, at a size the faces hold shows no colour of a refusal; at 12, past the 10 of the
//! front face - the fillet at 70 with its surface kept, whose cylinder leaves nothing of the block: past a face it
//! rolls on its far edge kept on its edge, and is cut by the face beyond kept on its surface - the edge the refusal
//! names stands lit in the colour of a refusal said in words (the fillet refused as past its faces, the chamfer as a
//! leg too big, the edge named by the kernel); brought back to 2, the light goes. A ROUNDING REFUSED FOR A FACE TOO
//! NARROW LIGHTS THAT FACE: the front face 10 high tinted in the colour of a refusal at R70.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_raster::{PixelAt, Rgba8};
use qymcad_tool::{Aim, Code, FieldKey, Lit, SwitchIs, SwitchKey, code};

use crate::start;

/// The middle of the top front edge of the block.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// How far a channel of a pixel may stand off the colour of a refusal and count as it: the edge of a lit line is mixed
/// with what it is drawn over.
const NEAR: u8 = 12;
/// How many pixels of the colour of a refusal along the edge make it lit: the middle three quarters of the edge are
/// some hundred points long on the screen.
const LIT_AT_LEAST: usize = 40;
/// How far off the line of the edge on the screen a pixel counts as on it, points: the width of a lit line and more.
const ALONG: f32 = 4.0;
/// A place of space off the block, where the pointer rests while the view is looked at.
const OFF_THE_BODY: Point3 = Point3 { x: 20.0, y: -40.0, z: 30.0 };
/// How many frames are drawn after the trial answered before the window is looked at.
const FRAMES_AFTER: u32 = 4;
/// How far the pointer moves on off the body after the trial answered, points: a move a person makes, small enough to
/// stay off the body.
const PASSED_ON: f32 = 6.0;
/// The ends of the middle of the top front edge looked along: away from the corners, where the words of the bar and
/// the other edges stand.
const ALONG_FROM: Point3 = Point3 { x: 5.0, y: 0.0, z: 10.0 };
const ALONG_TO: Point3 = Point3 { x: 35.0, y: 0.0, z: 10.0 };

/// A line on the screen, points.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ScreenLine {
    pub(crate) from: egui::Pos2,
    pub(crate) to: egui::Pos2,
}

/// How many pixels of the window as the last frame drew it, within [`ALONG`] of `line`, stand within [`NEAR`] of
/// `colour` (a check's window has one pixel to the point).
pub(crate) fn pixels_along(driver: &Driver, line: ScreenLine, colour: egui::Color32) -> usize {
    let picture = driver.harness().window_picture().expect("a picture of the window").picture;
    let ScreenLine { from, to } = line;
    let run = to - from;
    let off = |p: egui::Pos2| {
        let t = ((p - from).dot(run) / run.length_sq()).clamp(0.0, 1.0);
        (from + run * t - p).length()
    };
    let near = |a: u8, b: u8| a.abs_diff(b) <= NEAR;
    let size = picture.size();
    let width = u16::try_from(size.width).unwrap_or(u16::MAX);
    let height = u16::try_from(size.height).unwrap_or(u16::MAX);
    let mut count = 0;
    for row in 0..height {
        for column in 0..width {
            if off(egui::pos2(f32::from(column), f32::from(row))) > ALONG {
                continue;
            }
            if picture
                .at(PixelAt { column: u32::from(column), row: u32::from(row) })
                .is_some_and(|Rgba8 { r, g, b, .. }| near(r, colour.r()) && near(g, colour.g()) && near(b, colour.b()))
            {
                count += 1;
            }
        }
    }
    count
}

/// "Keep the surface" ticked on the fillet in hand: kept on its edge a rounding past the 10 of the front rolls on the
/// bottom front edge and builds; kept on its surface it is refused.
fn kept_on_surface(driver: &mut Driver) {
    let surface = SwitchIs { key: SwitchKey::of(code!("keep-surface")), is: Lit::On };
    driver.set_switch(&surface).expect("the surface kept");
    driver.settle().expect("settled");
}

/// A blend of the table: its tool and its size field.
#[derive(Clone, Debug)]
struct Form {
    tool: Code,
    size: Code,
}

/// The pixels of the colour of a refusal along the edge with the size of `form` typed as `size`.
fn lit_at(driver: &mut Driver, form: &Form, size: &str, refusal: egui::Color32) -> usize {
    driver.type_field(&FieldKey::of(form.size.clone()), size).expect("the size typed");
    driver.settle().expect("the trial answered");
    // the frames after the answer draw what it came to
    driver.frames_seen(FRAMES_AFTER, |_| {});
    let from = driver.on_screen(ALONG_FROM).expect("the edge on the screen");
    let to = driver.on_screen(ALONG_TO).expect("the edge on the screen");
    pixels_along(driver, ScreenLine { from, to }, refusal)
}

#[test]
fn a_blend_refused_lights_the_edge_it_names_in_the_colour_of_a_refusal() {
    let forms =
        [Form { tool: code!("fillet"), size: code!("radius") }, Form { tool: code!("chamfer"), size: code!("leg") }];
    let mut faults = Vec::new();
    for form in forms {
        let mut driver = start(&format!("refused-edge-lit-{}", form.tool.as_str()));
        Fixture::Block.build(&mut driver).expect("the block");
        let refusal = crate::sketch::role_colour(&driver, qymcad_scheme::Role::ErrorMild);
        let tool = driver.tool("part", form.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the top front edge clicked");
        driver.settle().expect("settled");
        if form.tool == code!("fillet") {
            kept_on_surface(&mut driver);
        }
        // the pointer off the body, so that what the view lights on the edge is the tool's and not the pointer's
        let off = driver.on_screen(OFF_THE_BODY).expect("a place off the body on the screen");
        driver.rest_over(off);
        let held = lit_at(&mut driver, &form, "2", refusal);
        let refused = lit_at(&mut driver, &form, if form.tool == code!("fillet") { "70" } else { "12" }, refusal);
        let back = lit_at(&mut driver, &form, "2", refusal);
        driver.quit();
        if refused < LIT_AT_LEAST || refused <= 4 * held.max(back) {
            faults.push(format!(
                "{}: pixels of a refusal at 2 {held}, at 12 {refused}, at 2 again {back}",
                form.tool.as_str()
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The middle of the front face of the block, 10 high: the face a rounding of the top front edge past 10 does not fit.
const FRONT_MIDDLE: Point3 = Point3 { x: 20.0, y: 0.0, z: 5.0 };

/// How far the colour of a pixel stands from `colour`: the largest of its channels apart.
fn apart(pixel: Rgba8, colour: egui::Color32) -> u8 {
    pixel.r.abs_diff(colour.r()).max(pixel.g.abs_diff(colour.g())).max(pixel.b.abs_diff(colour.b()))
}

/// The pixel of the window at the middle of the front face, the fillet's radius typed as `size`.
fn front_at(driver: &mut Driver, size: &str) -> Rgba8 {
    driver.type_field(&FieldKey::of(code!("radius")), size).expect("the radius typed");
    driver.settle().expect("the trial answered");
    driver.frames_seen(FRAMES_AFTER, |_| {});
    let at = driver.on_screen(FRONT_MIDDLE).expect("the front face on the screen");
    let picture = driver.harness().window_picture().expect("a picture of the window").picture;
    let pixel = |points: f32| {
        qymcad_value::grid_cell(f64::from(points), qymcad_value::CellSide::UNIT)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0)
    };
    let column = pixel(at.x);
    let row = pixel(at.y);
    picture.at(PixelAt { column, row }).expect("a pixel at the front face")
}

/// A ROUNDING REFUSED FOR A FACE TOO NARROW LIGHTS THAT FACE: the top front edge of the block rounded R70 kept on its
/// surface is refused as past what its faces hold, the front face 10 high named the face too narrow - the front face
/// stands tinted in the colour of a refusal, as a pro-CAD shows the face a rounding does not fit; at R2 it is not.
#[test]
fn a_rounding_refused_for_a_face_too_narrow_lights_that_face_in_the_colour_of_a_refusal() {
    let mut driver = start("refused-face-lit");
    Fixture::Block.build(&mut driver).expect("the block");
    let refusal = crate::sketch::role_colour(&driver, qymcad_scheme::Role::ErrorMild);
    let tool = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the top front edge clicked");
    driver.settle().expect("settled");
    kept_on_surface(&mut driver);
    let off = driver.on_screen(OFF_THE_BODY).expect("a place off the body on the screen");
    driver.rest_over(off);
    let held = front_at(&mut driver, "2");
    let refused = front_at(&mut driver, "70");
    driver.quit();
    // tinted toward the colour of a refusal: nearer it by a quarter of the way at least
    let before = apart(held, refusal);
    let now = apart(refused, refusal);
    assert!(
        u32::from(now) * 4 <= u32::from(before) * 3,
        "the front face at R2 {held:?}, at R70 {refused:?}, the colour of a refusal {refusal:?}"
    );
}

/// The middle three quarters of the top left line of the block with its front uprights rounded R3 (`part_reach`):
/// the line the tangent chain of the top front line runs on to past the arc.
const SIDE_FROM: Point3 = Point3 { x: 0.0, y: 8.0, z: 10.0 };
const SIDE_TO: Point3 = Point3 { x: 0.0, y: 25.0, z: 10.0 };

/// The pixels of `colour` along the top left line, the frames after the last answer drawn.
fn lit_along_the_side(driver: &mut Driver, colour: egui::Color32) -> usize {
    driver.settle().expect("settled");
    driver.frames_seen(FRAMES_AFTER, |_| {});
    let from = driver.on_screen(SIDE_FROM).expect("the side on the screen");
    let to = driver.on_screen(SIDE_TO).expect("the side on the screen");
    pixels_along(driver, ScreenLine { from, to }, colour)
}

/// THE CHAIN A BLEND TAKES IS LIT BEFORE ENTER: on the block whose front uprights are rounded R3, the top front line
/// taken by the fillet with "Along tangent edges" ticked lights the line the chain runs on to past the arc, in the
/// colour of what a command takes beyond its picks; unticked, that line is not lit; ticked again, it is.
#[test]
fn the_tangent_chain_a_fillet_takes_is_lit_before_enter_and_not_unticked() {
    use qymcad_tool::{Lit, SwitchIs, SwitchKey};
    let mut driver = start("fillet-chain-lit");
    crate::part_reach::posts(&mut driver);
    let taken = crate::sketch::role_colour(&driver, qymcad_scheme::Role::Taken);
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the top front line clicked");
    let off = driver.on_screen(OFF_THE_BODY).expect("a place off the body on the screen");
    driver.rest_over(off);
    let switch = |lit| SwitchIs { key: SwitchKey::of(code!("tangent")), is: lit };
    driver.set_switch(&switch(Lit::On)).expect("ticked");
    let ticked = lit_along_the_side(&mut driver, taken);
    driver.set_switch(&switch(Lit::Off)).expect("unticked");
    let unticked = lit_along_the_side(&mut driver, taken);
    driver.set_switch(&switch(Lit::On)).expect("ticked again");
    let again = lit_along_the_side(&mut driver, taken);
    driver.quit();
    assert!(
        ticked >= LIT_AT_LEAST && again >= LIT_AT_LEAST && unticked * 4 < ticked,
        "pixels of the colour of what is taken along the side: ticked {ticked}, unticked {unticked}, again {again}"
    );
}

/// A line of the arc of the ghost of a rounding R70 of the top front edge, from x = 5 to 35, a sixteenth of a turn from
/// its touch with the front: the ball of R70 stands 70 behind the front and 70 below the top, so the point stands
/// 70 (1 - cos 22.5 deg) = 5.328 behind the front and 70 - 70 sin 22.5 deg = 43.212 below the top - in front of the
/// block in the home view, off the line the edge itself is drawn along (the middle of the arc lies on it).
const GHOST_FROM: Point3 = Point3 { x: 5.0, y: 5.328, z: -33.212 };
const GHOST_TO: Point3 = Point3 { x: 35.0, y: 5.328, z: -33.212 };

/// THE GHOST OF A ROUNDING REFUSED: the fillet of the top front edge of the block at R70 kept on its surface, whose
/// cylinder leaves nothing of the block, is refused, and the tool holds the ghost of the rounding asked - the ribbon
/// of its rolling ball along the edge the refusal names - drawn in the colour of a refusal over the middle of its arc;
/// at R2, which builds, no ghost is held and none drawn.
#[test]
fn a_rounding_refused_shows_the_ghost_of_the_radius_asked_along_its_edge() {
    let mut driver = start("refused-ghost");
    Fixture::Block.build(&mut driver).expect("the block");
    let refusal = crate::sketch::role_colour(&driver, qymcad_scheme::Role::ErrorMild);
    let tool = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the top front edge clicked");
    driver.settle().expect("settled");
    kept_on_surface(&mut driver);
    let off = driver.on_screen(OFF_THE_BODY).expect("a place off the body on the screen");
    driver.rest_over(off);
    let mut seen = Vec::new();
    for radius in ["70", "2"] {
        driver.type_field(&FieldKey::of(code!("radius")), radius).expect("the radius typed");
        driver.settle().expect("the trial answered");
        driver.frames_seen(FRAMES_AFTER, |_| {});
        // the pointer moved on off the body: the stage is worked out again, the refusal read from the memory of the
        // trial
        driver.rest_over(off + egui::vec2(PASSED_ON, 0.0));
        driver.frames_seen(FRAMES_AFTER, |_| {});
        let ghost = driver.harness().held(|tool| tool.ghost.is_some());
        let held = if ghost == Some(true) { Held::Ghost } else { Held::Nothing };
        let from = driver.on_screen(GHOST_FROM).expect("the ghost on the screen");
        let to = driver.on_screen(GHOST_TO).expect("the ghost on the screen");
        seen.push(GhostSeen { held, pixels: pixels_along(&driver, ScreenLine { from, to }, refusal) });
    }
    driver.quit();
    let drawn =
        |refused: &GhostSeen, built: &GhostSeen| refused.pixels >= LIT_AT_LEAST && refused.pixels > 4 * built.pixels;
    let shown = matches!(
        seen.as_slice(),
        [refused, built] if refused.held == Held::Ghost && built.held == Held::Nothing && drawn(refused, built)
    );
    assert!(shown, "at R70 and at R2: {seen:#?}");
}

/// What the window shows of a ghost at one radius: whether the tool holds it, and the pixels of a refusal along it.
#[derive(Debug)]
struct GhostSeen {
    held: Held,
    pixels: usize,
}

/// Whether the tool in hand holds a ghost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Ghost,
    Nothing,
}

/// What the preview of the tool in hand holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PreviewHeld {
    /// The body the trial built.
    Body,
    /// The ghost of a rounding refused.
    Ghost,
    /// Neither.
    Nothing,
}

/// What the preview of the tool in hand holds once the trial of the value typed answered.
fn preview_held(driver: &mut Driver, radius: &str) -> PreviewHeld {
    driver.type_field(&FieldKey::of(code!("radius")), radius).expect("the radius typed");
    driver.settle().expect("the trial answered");
    driver.frames_seen(FRAMES_AFTER, |_| {});
    let held = driver.harness().held(|tool| {
        if matches!(tool.preview, Some(qymcad_ops::Preview::Body(_))) {
            PreviewHeld::Body
        } else if tool.ghost.is_some() {
            PreviewHeld::Ghost
        } else {
            PreviewHeld::Nothing
        }
    });
    held.unwrap_or(PreviewHeld::Nothing)
}

/// THE PREVIEW OF A ROUNDING REOPENED: the fillet R2 of the top front edge of the block, applied and reopened by its
/// row, holds the body of its trial at once, with no value typed; 3 typed and 2 typed back, the body again; 70 with
/// the surface kept, its cylinder leaving nothing of the block, the ghost of the refusal. Reported behaviour: a
/// feature reopened showed no preview until its value changed, and none when the old value was typed back.
#[test]
fn a_rounding_reopened_previews_its_own_value_and_the_value_typed_back() {
    let mut driver = start("reopened-preview");
    Fixture::Block.build(&mut driver).expect("the block");
    let tool = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the top front edge clicked");
    kept_on_surface(&mut driver);
    driver.type_field(&FieldKey::of(code!("radius")), "2").expect("the radius typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let node = driver.last_node(Some(qymcad_doc::FeatureCode::Fillet)).expect("the rounding");
    driver.open_row(node).expect("reopened");
    driver.settle().expect("the trial answered");
    driver.frames_seen(FRAMES_AFTER, |_| {});
    let reopened = driver
        .harness()
        .held(|tool| matches!(tool.preview, Some(qymcad_ops::Preview::Body(_))))
        .is_some_and(|body| body);
    let seen: Vec<PreviewHeld> = ["3", "2", "70"].into_iter().map(|radius| preview_held(&mut driver, radius)).collect();
    driver.quit();
    assert!(
        reopened && seen == [PreviewHeld::Body, PreviewHeld::Body, PreviewHeld::Ghost],
        "reopened with a body: {reopened}; at 3, 2 and 12: {seen:?}"
    );
}
