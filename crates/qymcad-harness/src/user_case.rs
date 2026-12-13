//! A CHAIN OF REAL USE: what a person does in the first quarter of an hour, with everything that holds after every
//! step checked after EVERY step ([`Watch`]). A chain breaks where a single action does not: a sketch on a face of
//! another part, holes, a shell, a second part, an assembly, a dimension edited in the middle of the history - each
//! step stands on what the steps before left.
//!
//! The chain:
//! 1. a new assembly, and in it a housing: a sketch on XY of 60 x 40, extruded 30, its vertical edge rounded, shelled
//!    from its top, a hole drilled in its front, a datum plane off its back;
//! 2. a lid: a second part whose sketch stands on the side of the housing (a face of another part), extruded; a cap
//!    beside them, its top front edge rounded and shelled from its top with the faces tangent to it opened;
//! 3. the cap copied by a linear pattern of components along the top front edge of the housing; the lid joined to the
//!    housing, and the joint still in hand made a slider sliding along X of the front; a datum
//!    plane of the assembly off the left side of the housing;
//! 4. the extrusion of the housing reopened in the middle of the history and made 35 tall, everything after it
//!    following;
//! 5. the document saved and opened again; the Machining switched on and the housing brought into it;
//! 6. every tool of the registry a step of its own: its contract's fixture built, the tool taken, each of its
//!    ordinary clicks made, applied ([`user_tour`], run in parts of the registry so each part fits the time a check
//!    is given, each part on a program of its own).
//!
//! Every fault of the chain is gathered with its step; the chain goes on past a fault, as a person does.

use qymcad_doc::{AnyId, FeatureCode};
use qymcad_math::{Point2, Point3, Span3};
use qymcad_scene::Standing;
use qymcad_tool::{Aim, code};
use qymcad_view::StandardView;

use crate::check::{StepFault, StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::Fixture;
use crate::fixture::steps::{ASSEMBLY, Corners, HoleSize, PART, extrude, hole, in_context, plane_xy, sketch_on};
use crate::person::{End, NewDoc, ToolUse, Typed};

mod cap;
mod machining;
mod patterns;
mod sketches;
use sketches::{RectangleSketch, rectangle_sketch};

/// The housing: 60 x 40 on XY, 30 tall.
const HOUSING_WIDTH: f64 = 60.0;
/// See [`HOUSING_WIDTH`].
const HOUSING_DEPTH: f64 = 40.0;
/// See [`HOUSING_WIDTH`].
const HOUSING_HEIGHT: f64 = 30.0;
/// The radius of the hole through the front of the housing.
const HOLE_RADIUS: f64 = 3.0;
/// The step of the row of holes along X.
const HOLE_STEP: f64 = 12.0;
/// The height the housing is given in the middle of the history.
const HOUSING_TALLER: f64 = 35.0;

/// What the chain came to.
#[derive(Clone, Debug)]
pub struct CaseReport {
    /// How many steps ran.
    pub steps: u32,
    /// Every fault, with the step it came after.
    pub faults: Vec<StepFault>,
}

/// RUN THE CHAIN OF REAL USE on the program the driver holds.
///
/// # Errors
/// [`DriverError::NotRunning`] when the program has ended before the chain starts.
pub fn user_case(driver: &mut Driver) -> Result<CaseReport, DriverError> {
    let mut watch = Watch::start(driver)?;
    let new = driver.new_document(NewDoc::Assembly).map(|()| StepKind::File);
    watch.step(driver, "a new assembly", new);
    let housing = housing(driver, &mut watch);
    let lid = lid(driver, &mut watch);
    let cap = cap::cap(driver, &mut watch);
    if let Ok(housing) = housing
        && let Ok(cap) = cap
    {
        let copied = patterns::cap_along_the_housing(driver, patterns::AlongEdge { copied: cap, edge_of: housing });
        watch.step(driver, "the cap copied by a pattern along the top front edge of the housing", copied);
    }
    if let Ok(housing) = housing
        && let Ok(lid) = lid
    {
        let joined = join(driver, Pair { housing, lid });
        watch.step(driver, "the lid joined to the housing", joined);
        let slides = slide(driver);
        watch.step(driver, "the joint made a slider sliding along X", slides);
        let datum = assembly_datum(driver, housing);
        watch.step(driver, "a datum plane of the assembly 10 off the left side of the housing", datum);
    }
    let taller = housing.clone().and_then(|housing| taller(driver, housing));
    watch.step(driver, "the housing made taller in the middle of the history", taller);
    let path = driver.home().file("user-case.qcad");
    let saved = driver.save_as(&path).map(|()| StepKind::Look);
    watch.step(driver, "saved", saved);
    let opened = driver.open(&path).map(|()| StepKind::File);
    watch.step(driver, "opened again", opened);
    machining::bring_the_housing_in(driver, &mut watch, housing.ok());
    let _picture = driver.save_picture("user-case");
    let steps = watch.steps();
    Ok(CaseReport { steps, faults: watch.into_faults() })
}

/// A part of the registry the tour takes: the `part`-th of `parts` equal shares of its tools, in the registry's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TourPart {
    /// Which share, from 0.
    pub part: usize,
    /// How many shares.
    pub parts: usize,
}

/// THE TOUR OF THE REGISTRY, the last step of the chain of real use, a part of it: every tool of the share a step of
/// its own on the program the driver holds. Answers the steps run and the tools of the share.
///
/// # Errors
/// [`DriverError::NotRunning`] when the program has ended before the tour starts.
pub fn user_tour(driver: &mut Driver, share: TourPart) -> Result<TourReport, DriverError> {
    let mut watch = Watch::start(driver)?;
    let contracts = driver.harness().contracts();
    let parts = share.parts.max(1);
    let from = contracts.len() * share.part / parts;
    let to = contracts.len() * (share.part + 1) / parts;
    let tools = contracts.get(from..to).map(<[_]>::to_vec).unwrap_or_default();
    let count = tools.len();
    tour(driver, &mut watch, tools);
    let steps = watch.steps();
    Ok(TourReport { case: CaseReport { steps, faults: watch.into_faults() }, tools: count })
}

/// What a part of the tour came to.
#[derive(Clone, Debug)]
pub struct TourReport {
    /// The steps and faults.
    pub case: CaseReport,
    /// How many tools the part held.
    pub tools: usize,
}

/// THE HOUSING: a new part of the assembly, stepped into, each of its tools a step; left. Its component is answered.
fn housing(driver: &mut Driver, watch: &mut Watch) -> Result<AnyId, DriverError> {
    let made = driver.run_named(ASSEMBLY, code!("new-part")).map(|()| StepKind::Edit);
    watch.step(driver, "a new part: the housing", made);
    let part = driver.last_component()?;
    let corners = Corners { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: HOUSING_WIDTH, y: HOUSING_DEPTH } };
    rectangle_sketch(
        driver,
        watch,
        &RectangleSketch { name: "the housing's sketch on XY", place: plane_xy(), corners },
    );
    let extruded = extrude(driver, HOUSING_HEIGHT).map(|()| StepKind::Edit);
    watch.step(driver, "the housing extruded 30", extruded);
    housing_roundings(driver, watch);
    let bottom = Aim::Edge(Point3 { x: HOUSING_WIDTH / 2.0, y: 0.0, z: 0.0 });
    let bevelled = part_tool_switched(
        driver,
        code!("chamfer"),
        Switched {
            picks: vec![bottom],
            values: vec![Typed::number(code!("leg"), 1.0)],
            switches: vec![switch(code!("tangent"), qymcad_tool::Lit::Off)],
            modes: Vec::new(),
        },
    );
    watch.step(driver, "the bottom front edge of the housing bevelled 1, not along the rounded corner", bevelled);
    let own_leg = own_legged_chamfer(driver);
    watch.step(driver, "the top front edge of the housing bevelled by a leg of its own, 1.5", own_leg);
    spans_and_surfaces(driver, watch);
    let moved = part_tool(
        driver,
        code!("gizmo-step"),
        vec![Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: HOUSING_DEPTH / 2.0, z: HOUSING_HEIGHT })],
        vec![Typed::number(code!("move-x"), 10.0)],
    );
    watch.step(driver, "the housing moved 10 along X by the gizmo of its body", moved);
    let back = driver.undo().map(|()| StepKind::Undo);
    watch.step(driver, "the move of the housing undone", back);
    let corner = |x: f64, y: f64, z: f64| Aim::Edge(Point3 { x, y, z });
    // the corner behind, below and to the left is turned to first, as a person turns the view to a corner it hides
    let mitred = driver.looking_from(StandardView::Corner(qymcad_view::Octant::BackLeftBottom), |driver| {
        part_tool_switched(
            driver,
            code!("chamfer"),
            Switched {
                // the bottom left edge flipped: its first leg on the left side, the others' on the bottom
                picks: vec![
                    corner(HOUSING_WIDTH / 2.0, HOUSING_DEPTH, 0.0),
                    corner(0.0, HOUSING_DEPTH / 2.0, 0.0),
                    corner(0.0, HOUSING_DEPTH, HOUSING_HEIGHT / 2.0),
                    // the arrow of its first leg clicked: the edge flipped
                    Aim::Handle {
                        handle: qymcad_tool::HandleKey::of(code!("first-leg")),
                        near: Point3 { x: 0.0, y: HOUSING_DEPTH / 2.0, z: 0.0 },
                    },
                ],
                values: vec![Typed::number(code!("leg"), 1.0), Typed::number(code!("leg2"), 2.0)],
                switches: Vec::new(),
                modes: vec![
                    mode_of(qymcad_tool::ModeKey::of(code!("size")), code!("two-distances")),
                    mode_of(qymcad_tool::ModeKey::of(code!("corner")), code!("mitre")),
                ],
            },
        )
    });
    watch.step(driver, "the three edges at the bottom back left corner of the housing bevelled 1 and 2, mitred, the bottom left flipped", mitred);
    let top = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: HOUSING_DEPTH / 2.0, z: HOUSING_HEIGHT });
    let shelled = part_tool(driver, code!("shell"), vec![top], vec![Typed::number(code!("thickness"), 2.0)]);
    watch.step(driver, "the housing shelled 2 from its top", shelled);
    let floor = floor_rounded(driver);
    watch.step(driver, "the inner edges of the floor of the housing rounded 0.5 by rule, only the floor picked", floor);
    let bevelled = inner_bevelled(driver);
    watch.step(driver, "the inner edges of the housing bevelled 0.5 by rule, the housing clicked", bevelled);
    let inner = inner_rounded(driver);
    watch.step(driver, "the inner edges of the housing rounded 0.5 by rule, the housing clicked", inner);
    let front = Point3 { x: HOUSING_WIDTH / 2.0, y: 0.0, z: HOUSING_HEIGHT / 2.0 };
    let drilled = hole(driver, front, HoleSize { diameter: 2.0 * HOLE_RADIUS, depth: 5.0 }).map(|()| StepKind::Edit);
    watch.step(driver, "a hole of 6 through the front of the housing", drilled);
    let repeated = holes_in_a_row(driver);
    watch.step(driver, "the hole repeated 12 along the front by a pattern of its row", repeated);
    let rims = rims_rounded(driver);
    watch.step(driver, "the rims of the two holes rounded 0.5 and 0.8 in two sets made by Add a set", rims);
    // Off the back, not the side the lid's sketch stands on: a plane standing before that side would take the click
    // meant for the face. The back is turned to first, as a person turns the view to click a face it hides.
    let back = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: HOUSING_DEPTH, z: HOUSING_HEIGHT / 2.0 });
    let datum = driver.looking_from(StandardView::Back, |driver| {
        part_tool(driver, code!("datum-plane"), vec![back], vec![Typed::number(code!("offset"), 10.0)])
    });
    watch.step(driver, "a datum plane 10 off the back of the housing", datum);
    let left = driver.finish_open().map(|()| StepKind::Look);
    watch.step(driver, "the housing left", left);
    let _picture = driver.save_picture("user-case-housing");
    Ok(part)
}

/// A SPAN OF AN EDGE AND A BEVEL KEPT ON ITS SURFACE: the top left edge of the housing rounded 1 over a span of its own
/// ("Span of the edge" 0.25 to 0.75, "Span per edge" 0.1 to 0.4 at the edge), its ends cut square, a point at its
/// middle - outside the span - given R2, so the radius grows along the span toward it; the top right edge
/// bevelled 1 with "Keep surface" ticked, which its faces hold whole, so it bevels as without it.
fn spans_and_surfaces(driver: &mut Driver, watch: &mut Watch) {
    let top_left = Aim::Edge(Point3 { x: 0.0, y: HOUSING_DEPTH / 2.0, z: HOUSING_HEIGHT });
    let span = part_tool_switched(
        driver,
        code!("fillet"),
        Switched {
            picks: vec![top_left.clone(), Aim::Press(qymcad_tool::PressKey::of(code!("add-point"))), top_left],
            values: vec![
                Typed::number(code!("radius"), 1.0),
                Typed::number(code!("point-radius"), 2.0),
                // the shares of the span typed as the person types them, in per cent
                Typed::number(code!("span-start"), 25.0),
                Typed::number(code!("span-end"), 75.0),
                Typed::number(code!("edge-span-start"), 10.0),
                Typed::number(code!("edge-span-end"), 40.0),
            ],
            switches: vec![
                switch(code!("span"), qymcad_tool::Lit::On),
                switch(code!("span-per-edge"), qymcad_tool::Lit::On),
                switch(code!("radius-per-edge"), qymcad_tool::Lit::Off),
            ],
            modes: vec![
                mode_of(qymcad_tool::ModeKey::of(code!("by")), code!("by-radius")),
                mode_of(qymcad_tool::ModeKey::of(code!("profile")), code!("circular")),
            ],
        },
    );
    watch.step(driver, "the top left edge of the housing rounded over a span of its own, a point R2 past it", span);
    let top_right = Aim::Edge(Point3 { x: HOUSING_WIDTH, y: HOUSING_DEPTH / 2.0, z: HOUSING_HEIGHT });
    let kept = part_tool_switched(
        driver,
        code!("chamfer"),
        Switched {
            picks: vec![top_right],
            values: vec![Typed::number(code!("leg"), 1.0)],
            switches: vec![switch(code!("keep-surface"), qymcad_tool::Lit::On)],
            modes: vec![mode_of(qymcad_tool::ModeKey::of(code!("size")), code!("symmetric"))],
        },
    );
    watch.step(driver, "the top right edge of the housing bevelled 1 kept on its surface", kept);
}

/// THE ROUNDINGS OF THE HOUSING: a vertical edge rounded 3, the back one by a chord, the front right one with a conic,
/// the top back one by a radius of its own, the bottom right one with a point along it; each a step.
fn housing_roundings(driver: &mut Driver, watch: &mut Watch) {
    let edge = Aim::Edge(Point3 { x: 0.0, y: 0.0, z: HOUSING_HEIGHT / 2.0 });
    let rounded = part_tool(driver, code!("fillet"), vec![edge], vec![Typed::number(code!("radius"), 3.0)]);
    watch.step(driver, "a vertical edge of the housing rounded 3", rounded);
    let back = Aim::Edge(Point3 { x: HOUSING_WIDTH, y: HOUSING_DEPTH, z: HOUSING_HEIGHT / 2.0 });
    let chorded = part_tool_switched(
        driver,
        code!("fillet"),
        Switched {
            picks: vec![back],
            values: vec![Typed::number(code!("chord"), 5.0)],
            switches: Vec::new(),
            modes: vec![mode_of(qymcad_tool::ModeKey::of(code!("by")), code!("by-chord"))],
        },
    );
    watch.step(driver, "the back vertical edge of the housing rounded by a chord of 5", chorded);
    let front_right = Aim::Edge(Point3 { x: HOUSING_WIDTH, y: 0.0, z: HOUSING_HEIGHT / 2.0 });
    let conic = part_tool_switched(
        driver,
        code!("fillet"),
        Switched {
            picks: vec![front_right],
            values: vec![Typed::number(code!("radius"), 3.0), Typed::number(code!("rho"), 0.5)],
            switches: Vec::new(),
            modes: vec![
                mode_of(qymcad_tool::ModeKey::of(code!("by")), code!("by-radius")),
                mode_of(qymcad_tool::ModeKey::of(code!("profile")), code!("conic")),
            ],
        },
    );
    watch.step(driver, "the front right vertical edge of the housing rounded 3 with a conic of rho 0.5", conic);
    let top_back = Aim::Edge(Point3 { x: HOUSING_WIDTH / 2.0, y: HOUSING_DEPTH, z: HOUSING_HEIGHT });
    let own = part_tool_switched(
        driver,
        code!("fillet"),
        Switched {
            picks: vec![top_back],
            values: vec![Typed::number(code!("radius"), 1.0), Typed::number(code!("edge-radius"), 2.0)],
            // the top back edge alone: along its tangent chain the rounding takes every top edge but one, and the top
            // left edge a later step rounds stands nowhere
            switches: vec![
                switch(code!("tangent"), qymcad_tool::Lit::Off),
                switch(code!("radius-per-edge"), qymcad_tool::Lit::On),
            ],
            modes: vec![
                mode_of(qymcad_tool::ModeKey::of(code!("by")), code!("by-radius")),
                mode_of(qymcad_tool::ModeKey::of(code!("profile")), code!("circular")),
            ],
        },
    );
    watch.step(driver, "the top back edge of the housing rounded by a radius of its own, 2", own);
    // before the bottom right edge is rounded with its ends cut square, which ends the chain of the bottom there
    let lit = chain_lit(driver);
    watch.step(driver, "the bottom front edge of the housing lights its tangent chain before Enter", lit);
    let pointed = pointed_fillet(driver);
    watch.step(driver, "the bottom right edge of the housing rounded 3, and 4 at a point in its middle", pointed);
}

/// THE HOLE REPEATED: the linear pattern taken with nothing selected, the row of the last hole clicked in the tree, 2
/// copies 12 apart along X typed and Enter - a second hole beside it on the front, the body not copied.
fn holes_in_a_row(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let hole = driver.last_node(Some(FeatureCode::Hole))?;
    driver.clear_selection()?;
    let pattern = driver.tool(PART, code!("array-linear"))?;
    driver.take(&pattern)?;
    driver.settle()?;
    let row = driver.tree_row_of(hole)?;
    driver.click(row.center())?;
    driver.settle()?;
    driver.type_field(&qymcad_tool::FieldKey::of(code!("copies")), "2")?;
    driver.type_field(&qymcad_tool::FieldKey::of(code!("step-x")), &HOLE_STEP.to_string())?;
    driver.enter()?;
    driver.settle()?;
    Ok(StepKind::Edit)
}

/// THE RIMS OF THE TWO HOLES OF THE FRONT ROUNDED IN TWO SETS: the fillet by the radius, the outer rim of the hole at
/// the middle of the front picked, "Radius per edge" ticked and its set given 0.5; "Add a set" pressed, the rim of its
/// copy 12 along X picked into the new set and given 0.8 - two sets of one edge each, as a person makes them in the box.
fn rims_rounded(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let rim = |x: f64| Aim::Edge(Point3 { x, y: 0.0, z: HOUSING_HEIGHT / 2.0 + HOLE_RADIUS });
    let own = qymcad_tool::FieldKey::of(code!("edge-radius"));
    driver.clear_selection()?;
    let fillet = driver.tool(PART, code!("fillet"))?;
    driver.take(&fillet)?;
    driver.set_mode(&mode_of(qymcad_tool::ModeKey::of(code!("by")), code!("by-radius")))?;
    // the fillet keeps the rule of the inner edges from a step before: the rims are picked one by one
    driver.set_mode(&mode_of(qymcad_tool::ModeKey::of(code!("edges-by")), code!("edges-picked")))?;
    driver.click_aim(&rim(HOUSING_WIDTH / 2.0))?;
    driver.settle()?;
    // and keeps a span of the edge from the step of the span: the rims are rounded whole
    driver.set_switch(&switch(code!("span"), qymcad_tool::Lit::Off))?;
    driver.set_switch(&switch(code!("radius-per-edge"), qymcad_tool::Lit::On))?;
    driver.type_item(&qymcad_tool::ItemField { field: own.clone(), item: 0 }, "0.5")?;
    driver.new_set()?;
    driver.click_aim(&rim(HOUSING_WIDTH / 2.0 + HOLE_STEP))?;
    driver.settle()?;
    driver.type_item(&qymcad_tool::ItemField { field: own, item: 1 }, "0.8")?;
    driver.enter()?;
    driver.settle()?;
    driver.put_down()?;
    Ok(StepKind::Edit)
}

/// THE LID: a second part whose sketch stands on the side of the housing, its rectangle extruded with the sketch
/// selected, its outer face extruded again with no sketch. Its component is answered.
fn lid(driver: &mut Driver, watch: &mut Watch) -> Result<AnyId, DriverError> {
    let made = driver.run_named(ASSEMBLY, code!("new-part")).map(|()| StepKind::Edit);
    watch.step(driver, "a new part: the lid", made);
    let part = driver.last_component()?;
    let side = Aim::Face(Point3 { x: HOUSING_WIDTH, y: HOUSING_DEPTH / 2.0, z: HOUSING_HEIGHT / 2.0 });
    // The sheet's axes on a face of the side are the kernel's; a rectangle within 5 .. 25 on both stands on the face
    // of 40 x 30 whichever axis runs along which side.
    let corners = Corners { from: Point2 { x: 10.0, y: 5.0 }, to: Point2 { x: 25.0, y: 20.0 } };
    // the housing is not drawn in the lid worked in: "In context" shows it to be designed against, as a person
    // switches it on to lay a sketch on the face of another part, and off once the sketch stands on it
    let shown = in_context(driver).map(|()| StepKind::Look);
    watch.step(driver, "the housing shown in context of the lid", shown);
    let lid_sketch = RectangleSketch { name: "the lid's sketch on the housing's side", place: side, corners };
    let opened = sketch_on(driver, lid_sketch.place.clone()).map(|()| StepKind::Edit);
    watch.step(driver, "the lid's sketch on the housing's side: opened", opened);
    let hidden = in_context(driver).map(|()| StepKind::Look);
    watch.step(driver, "the housing out of context again", hidden);
    sketches::rectangle_drawn(driver, watch, &lid_sketch);
    let extruded = driver
        .last_node(Some(FeatureCode::Sketch))
        .and_then(|sketch| driver.select_row(sketch))
        .and_then(|()| part_tool(driver, code!("extrude"), Vec::new(), vec![Typed::number(code!("length"), 5.0)]));
    watch.step(driver, "the lid extruded 5 from its sketch", extruded);
    // the outer face of the lid, 5 off the side, taken as the profile with no sketch drawn on it; (15, 15) lies on the
    // lid whichever axis of the sheet runs along which side
    let outer = Aim::Face(Point3 { x: HOUSING_WIDTH + 5.0, y: 15.0, z: 15.0 });
    let thicker = part_tool(driver, code!("extrude"), vec![outer], vec![Typed::number(code!("length"), 2.0)]);
    watch.step(driver, "the outer face of the lid extruded 2 as it is", thicker);
    let corner = lid_corner(driver, part);
    watch.step(driver, "a corner of the lid rounded 1, its corner set back 1.5", corner);
    let blended = lid_blended(driver, part);
    watch.step(driver, "the opposite corner of the lid bevelled 0.5, its corner blended standing back 1", blended);
    sketches::row_along_a_line(driver, watch);
    let left = driver.finish_open().map(|()| StepKind::Look);
    watch.step(driver, "the lid left", left);
    Ok(part)
}

/// A CORNER OF THE LID ROUNDED, SET BACK: the three edges meeting at its outer corner nearest the origin, clicked 1
/// from the corner along each, rounded R1 with the corner set back 1.5 - less than the 2 of the edge across the
/// thickness the outer face was extruded by, more than the radius.
fn lid_corner(driver: &mut Driver, part: AnyId) -> Result<StepKind, DriverError> {
    let lid = body_box(driver, part).ok_or(DriverError::NotRunning)?;
    let at = |x: f64, y: f64, z: f64| Aim::Edge(Point3 { x, y, z });
    let picks = vec![
        at(lid.max.x - 1.0, lid.min.y, lid.min.z),
        at(lid.max.x, lid.min.y + 1.0, lid.min.z),
        at(lid.max.x, lid.min.y, lid.min.z + 1.0),
    ];
    let values = vec![Typed::number(code!("radius"), 1.0), Typed::number(code!("setback"), 1.5)];
    let switches = vec![switch(code!("setback-corners"), qymcad_tool::Lit::On)];
    let modes = vec![
        mode_of(qymcad_tool::ModeKey::of(code!("edges-by")), code!("edges-picked")),
        mode_of(qymcad_tool::ModeKey::of(code!("by")), code!("by-radius")),
        mode_of(qymcad_tool::ModeKey::of(code!("profile")), code!("circular")),
    ];
    part_tool_switched(driver, code!("fillet"), Switched { picks, values, switches, modes })
}

/// THE INNER EDGES OF THE FLOOR OF THE SHELLED HOUSING ROUNDED 0.5 BY RULE, ONLY THE FACES PICKED: the rule "the inner
/// edges" chosen, "On the faces picked" ticked, the floor inside the housing clicked - the four edges where the floor
/// meets the walls are rounded, the upright inner edges are not.
fn floor_rounded(driver: &mut Driver) -> Result<StepKind, DriverError> {
    // a place of the floor the home view sees through the open top, by the back wall: the front wall hides the rest
    let floor = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0 - 10.0, y: HOUSING_DEPTH - 5.0, z: 2.0 });
    part_tool_switched(
        driver,
        code!("fillet"),
        Switched {
            picks: vec![floor],
            values: vec![Typed::number(code!("radius"), 0.5)],
            switches: vec![switch(code!("rule-on-faces"), qymcad_tool::Lit::On)],
            modes: vec![
                mode_of(qymcad_tool::ModeKey::of(code!("edges-by")), code!("edges-inner")),
                mode_of(qymcad_tool::ModeKey::of(code!("by")), code!("by-radius")),
                mode_of(qymcad_tool::ModeKey::of(code!("profile")), code!("circular")),
            ],
        },
    )
}

/// THE INNER EDGES OF THE SHELLED HOUSING ROUNDED 0.5 BY RULE: the rule "the inner edges" chosen in the list of the
/// bar, the housing clicked by its front, every concave edge inside it rounded - the set follows the housing when it is
/// made taller later.
fn inner_rounded(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let front = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: 0.0, z: HOUSING_HEIGHT / 2.0 });
    part_tool_switched(
        driver,
        code!("fillet"),
        Switched {
            picks: vec![front],
            values: vec![Typed::number(code!("radius"), 0.5)],
            // the rule over the whole housing, not over the faces picked alone, which the rounding of the floor
            // before it left on: the rounding remembers its switches between takes
            switches: vec![
                switch(code!("rule-on-faces"), qymcad_tool::Lit::Off),
                switch(code!("tangent"), qymcad_tool::Lit::On),
            ],
            modes: vec![
                mode_of(qymcad_tool::ModeKey::of(code!("edges-by")), code!("edges-inner")),
                mode_of(qymcad_tool::ModeKey::of(code!("by")), code!("by-radius")),
                mode_of(qymcad_tool::ModeKey::of(code!("profile")), code!("circular")),
            ],
        },
    )
}

/// THE INNER EDGES OF THE SHELLED HOUSING BEVELLED 0.5 BY RULE: the rule "the inner edges" chosen in the list of the
/// chamfer's bar, the housing clicked by its front; the rounding by rule after it takes the inner edges the bevels
/// leave at their feet.
fn inner_bevelled(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let front = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: 0.0, z: HOUSING_HEIGHT / 2.0 });
    part_tool_switched(
        driver,
        code!("chamfer"),
        Switched {
            picks: vec![front],
            values: vec![Typed::number(code!("leg"), 0.5)],
            switches: vec![switch(code!("tangent"), qymcad_tool::Lit::On)],
            modes: vec![
                mode_of(qymcad_tool::ModeKey::of(code!("edges-by")), code!("edges-inner")),
                mode_of(qymcad_tool::ModeKey::of(code!("size")), code!("symmetric")),
                mode_of(qymcad_tool::ModeKey::of(code!("corner")), code!("flat")),
            ],
        },
    )
}

/// A CORNER OF THE LID BEVELLED, BLENDED: the three edges meeting at its outer corner farthest from the origin, clicked
/// 0.5 from the corner along each, bevelled 0.5 with the corner blended standing back 1 - past the leg, short of the 2
/// of the edge across the thickness the outer face was extruded by.
///
/// The rule "picked" is named: the chamfer keeps the rule it was last used with, the inner edges of the housing.
fn lid_blended(driver: &mut Driver, part: AnyId) -> Result<StepKind, DriverError> {
    let lid = body_box(driver, part).ok_or(DriverError::NotRunning)?;
    let at = |x: f64, y: f64, z: f64| Aim::Edge(Point3 { x, y, z });
    let picks = vec![
        at(lid.max.x - 0.5, lid.max.y, lid.max.z),
        at(lid.max.x, lid.max.y - 0.5, lid.max.z),
        at(lid.max.x, lid.max.y, lid.max.z - 0.5),
    ];
    let values = vec![Typed::number(code!("leg"), 0.5), Typed::number(code!("setback"), 1.0)];
    let modes = vec![
        mode_of(qymcad_tool::ModeKey::of(code!("edges-by")), code!("edges-picked")),
        mode_of(qymcad_tool::ModeKey::of(code!("size")), code!("symmetric")),
        mode_of(qymcad_tool::ModeKey::of(code!("corner")), code!("blend")),
    ];
    part_tool_switched(driver, code!("chamfer"), Switched { picks, values, switches: Vec::new(), modes })
}

/// THE LID JOINED TO THE HOUSING: a rigid joint from the front of the housing to the outer face of the lid, found on
/// the body the scene shows for the lid.
fn join(driver: &mut Driver, pair: Pair) -> Result<StepKind, DriverError> {
    let housing_box = body_box(driver, pair.housing).ok_or(DriverError::NotRunning)?;
    let lid_box = body_box(driver, pair.lid).ok_or(DriverError::NotRunning)?;
    // A quarter of the way along the front, clear of the hole of 6 drilled in its middle.
    let front = Point3 {
        x: housing_box.min.x + (housing_box.max.x - housing_box.min.x) / 4.0,
        y: housing_box.min.y,
        z: f64::midpoint(housing_box.min.z, housing_box.max.z),
    };
    let outer = Point3 {
        x: lid_box.max.x,
        y: f64::midpoint(lid_box.min.y, lid_box.max.y),
        z: f64::midpoint(lid_box.min.z, lid_box.max.z),
    };
    let tool = driver.tool(ASSEMBLY, code!("joint"))?;
    // left in hand: the next step makes it a slider on its bar, then Enter
    let using = ToolUse { end: End::InHand, ..ToolUse::of(tool, vec![Aim::Face(front), Aim::Face(outer)], Vec::new()) };
    driver.use_tool(&using)?;
    Ok(StepKind::Edit)
}

/// A DATUM PLANE OF THE ASSEMBLY ON A FACE OF A PART: the datum plane taken in the assembly, the view turned to the
/// left, the left side of the housing clicked where the scene shows it, 10 off it; the plane stands in the assembly and
/// follows the housing.
fn assembly_datum(driver: &mut Driver, housing: AnyId) -> Result<StepKind, DriverError> {
    let at = body_box(driver, housing).ok_or(DriverError::NotRunning)?;
    let left = Point3 { x: at.min.x, y: f64::midpoint(at.min.y, at.max.y), z: f64::midpoint(at.min.z, at.max.z) };
    // the left side, which the home view hides, turned to first, and the view turned home after
    driver.looking_from(StandardView::Left, |driver| {
        part_tool(driver, code!("datum-plane"), vec![Aim::Face(left)], vec![Typed::number(code!("offset"), 10.0)])
    })
}

/// THE JOINT MADE A SLIDER SLIDING ALONG X: the joint of the lid, still in hand after its second click, made a slider
/// and given the axis it slides along on its bar; Enter, put down.
fn slide(driver: &mut Driver) -> Result<StepKind, DriverError> {
    driver.set_mode(&mode_of(qymcad_tool::ModeKey::of(code!("kind")), code!("slider")))?;
    driver.set_mode(&mode_of(qymcad_tool::ModeKey::of(code!("slide")), code!("x")))?;
    driver.enter()?;
    driver.put_down()?;
    Ok(StepKind::Edit)
}

/// The two parts of the chain, by their components.
#[derive(Clone, Copy)]
struct Pair {
    housing: AnyId,
    lid: AnyId,
}

/// The box of the body the scene shows for a part.
fn body_box(driver: &mut Driver, part: AnyId) -> Option<Span3> {
    let AnyId::Component(part) = part else { return None };
    let view = driver.view().ok()?;
    view.scene
        .items()
        .iter()
        .filter(|item| item.owner() == part && item.standing() == Standing::Own)
        .find_map(qymcad_scene::SceneItem::full_bounds)
}

/// THE HOUSING MADE TALLER in the middle of the history: its extrusion reopened by a double click on its row and given
/// 35; the fillet, the shell, the hole, the datum and the lid after it follow.
/// The extrusion of the housing reopened as a person reaches it from the assembly: the housing stepped into, the
/// node's row double-clicked, the height typed, Enter; the housing left. The tree of an assembly lists its components,
/// not the nodes inside them.
fn taller(driver: &mut Driver, housing: AnyId) -> Result<StepKind, DriverError> {
    driver.open_row(housing)?;
    let first = driver
        .harness()
        .read(|read| {
            read.doc().timeline().in_order().find(|node| node.kind.code() == FeatureCode::Prism).map(|node| node.id)
        })
        .flatten()
        .ok_or(DriverError::NoSuchNode { kind: FeatureCode::Prism })?;
    driver.open_row(AnyId::Node(first))?;
    driver.type_field(&qymcad_tool::FieldKey::of(code!("length")), &format!("{HOUSING_TALLER}"))?;
    driver.enter()?;
    driver.put_down()?;
    driver.finish_open()?;
    Ok(StepKind::Edit)
}

/// A tool of the part used with these clicks and values, applied by Enter.
fn part_tool(
    driver: &mut Driver,
    tool: qymcad_tool::Code,
    picks: Vec<Aim>,
    values: Vec<Typed>,
) -> Result<StepKind, DriverError> {
    let tool = driver.tool(PART, tool)?;
    driver.use_tool(&ToolUse::of(tool, picks, values))?;
    Ok(StepKind::Edit)
}

/// THE TANGENT CHAIN LIT BEFORE ENTER: the chamfer along tangent edges on the bottom front edge of the housing, whose
/// left end goes on into the rounded upright, lights the edges of the chain beyond the click before anything is
/// applied; let go by Esc.
fn chain_lit(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let chamfer = driver.tool(PART, code!("chamfer"))?;
    driver.clear_selection()?;
    let mut using = ToolUse::of(
        chamfer.clone(),
        vec![Aim::Edge(Point3 { x: HOUSING_WIDTH / 2.0, y: 0.0, z: 0.0 })],
        vec![Typed::number(code!("leg"), 1.0)],
    );
    using.switches = vec![switch(code!("tangent"), qymcad_tool::Lit::On)];
    using.end = End::InHand;
    driver.use_tool(&using)?;
    driver.settle()?;
    let lit = driver.edges_lit();
    driver.put_down()?;
    if lit != CHAIN_BEYOND_THE_BOTTOM {
        return Err(DriverError::LitOther { tool: chamfer, expected: CHAIN_BEYOND_THE_BOTTOM, lit });
    }
    Ok(StepKind::Look)
}

/// How many edges the tangent chain of the bottom front edge of the housing runs on to beyond it, its uprights rounded
/// but its bottom right edge not yet: to the left the arc of the front left rounding and the bottom left edge, ending
/// at the sharp back left corner; to the right the arc of the conic, the bottom right edge, the arc of the chord
/// rounding and the bottom back edge.
const CHAIN_BEYOND_THE_BOTTOM: usize = 6;

/// The top front edge of the housing bevelled by a leg of its own, 1.5, the chamfer's 0.5: the switch "Size per edge"
/// ticked, the edge not followed along the rounded corner.
fn own_legged_chamfer(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let top_front = Aim::Edge(Point3 { x: HOUSING_WIDTH / 2.0, y: 0.0, z: HOUSING_HEIGHT });
    part_tool_switched(
        driver,
        code!("chamfer"),
        Switched {
            picks: vec![top_front],
            values: vec![Typed::number(code!("leg"), 0.5), Typed::number(code!("edge-leg"), 1.5)],
            switches: vec![
                switch(code!("tangent"), qymcad_tool::Lit::Off),
                switch(code!("size-per-edge"), qymcad_tool::Lit::On),
            ],
            modes: Vec::new(),
        },
    )
}

/// THE BOTTOM RIGHT EDGE OF THE HOUSING ROUNDED 3, AND 4 AT A POINT IN ITS MIDDLE: the edge clicked, then "Add a point"
/// pressed and the middle of the edge clicked, which puts a point there.
fn pointed_fillet(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let bottom_right = Aim::Edge(Point3 { x: HOUSING_WIDTH, y: HOUSING_DEPTH / 2.0, z: 0.0 });
    part_tool_switched(
        driver,
        code!("fillet"),
        Switched {
            picks: vec![bottom_right.clone(), Aim::Press(qymcad_tool::PressKey::of(code!("add-point"))), bottom_right],
            values: vec![Typed::number(code!("radius"), 3.0), Typed::number(code!("point-radius"), 4.0)],
            // the fillet keeps "Radius per edge" from the step before, which hides "Add a point": a person unticks it
            switches: vec![
                switch(code!("tangent"), qymcad_tool::Lit::Off),
                switch(code!("radius-per-edge"), qymcad_tool::Lit::Off),
            ],
            modes: vec![
                mode_of(qymcad_tool::ModeKey::of(code!("by")), code!("by-radius")),
                mode_of(qymcad_tool::ModeKey::of(code!("profile")), code!("circular")),
            ],
        },
    )
}

/// A tool of the part used with these clicks, values, and switches and modes set on its bar, applied by Enter, with
/// nothing selected before it.
fn part_tool_switched(driver: &mut Driver, tool: qymcad_tool::Code, using: Switched) -> Result<StepKind, DriverError> {
    let tool = driver.tool(PART, tool)?;
    driver.clear_selection()?;
    let mut asked = ToolUse::of(tool, using.picks, using.values);
    asked.switches = using.switches;
    asked.modes = using.modes;
    driver.use_tool(&asked)?;
    Ok(StepKind::Edit)
}

/// The clicks, values, switches and modes of a tool used by [`part_tool_switched`].
struct Switched {
    picks: Vec<Aim>,
    values: Vec<Typed>,
    switches: Vec<qymcad_tool::SwitchIs>,
    modes: Vec<qymcad_tool::ModeIs>,
}

/// A switch of a tool's bar set to `is`.
fn switch(code: qymcad_tool::Code, is: qymcad_tool::Lit) -> qymcad_tool::SwitchIs {
    qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code), is }
}

/// EVERY TOOL A STEP: its contract's fixture built afresh, its ordinary clicks made, applied the way it applies.
fn tour(driver: &mut Driver, watch: &mut Watch, contracts: Vec<qymcad_tool::ToolContract>) {
    for contract in contracts {
        let Some(fixture) = Fixture::of(&contract.fixture) else {
            let missing = Err(DriverError::NoSuchFixture { fixture: contract.fixture.clone() });
            watch.step(driver, &format!("{:?}: its fixture", contract.tool), missing);
            continue;
        };
        let built = driver.put_down().and_then(|()| fixture.build(driver)).map(|()| StepKind::File);
        watch.step(driver, &format!("{:?}: {}", contract.tool, fixture.code()), built);
        let at_take = watch.now().key;
        let tool = format!("{:?}", contract.tool);
        let taking = taken(driver, &contract);
        let left = taking.as_ref().ok().cloned();
        watch.step(driver, &format!("{tool}: taken"), taking.map(|_| StepKind::Edit));
        let Some(left) = left else {
            continue;
        };
        for (number, aim) in left.iter().enumerate() {
            let clicked = driver.click_aim(aim).map(|()| StepKind::Edit);
            watch.step(driver, &format!("{tool}: click {}", number + 1), clicked);
        }
        let used = applied(driver, at_take);
        watch.step(driver, &format!("{tool}: applied"), used);
    }
}

/// THE TOOL OF `contract` TAKEN AS ITS CONTRACT TAKES IT, as a person takes it: by its command, by a press of the view
/// on its first pick (Shift held for a part of an assembly), by the button of its panel, or by reopening the last node
/// of its kind. Answers the clicks left to make: a press takes the first.
fn taken(driver: &mut Driver, contract: &qymcad_tool::ToolContract) -> Result<Vec<Aim>, DriverError> {
    use qymcad_tool::TakenBy;
    match &contract.taken {
        TakenBy::Command => driver.take(&contract.tool).map(|()| contract.picks.clone()),
        TakenBy::Grab(by) | TakenBy::ShiftGrab(by) => {
            let Some((first, rest)) = contract.picks.split_first() else {
                return Err(DriverError::NotTaken { tool: contract.tool.clone() });
            };
            let keys = crate::contract::held_for(&contract.taken);
            let press = crate::driver::Press { by: *by, at: first, toward: rest.first(), keys };
            driver.grab_with(&contract.tool, &press)?;
            Ok(rest.to_vec())
        }
        TakenBy::Panel(words) => driver.take_by_panel(&contract.tool, words).map(|()| contract.picks.clone()),
        TakenBy::Reopen(kind) => {
            let node = driver.last_node(Some(*kind))?;
            driver.open_row(node)?;
            Ok(contract.picks.clone())
        }
    }
}

/// Apply the tool in hand the way it applies: Enter when its clicks left the document as it was at `taken` (a drawing
/// or an action has applied by its clicks), or when the step its clicks made waits for Enter and Esc would take it
/// back (a joint made at its second click); then put it down.
pub(crate) fn applied(driver: &mut Driver, taken: qymcad_doc::DocKey) -> Result<StepKind, DriverError> {
    let now = driver.harness().read(|read| read.state().key).ok_or(DriverError::NotRunning)?;
    if driver.holds_made_step() || (driver.tool_in_hand().is_some() && now == taken) {
        driver.enter()?;
    }
    driver.put_down()?;
    Ok(StepKind::Edit)
}

/// The mode group `group` of a bar set to the choice `choice`. A tool keeps the mode it was last used in, so a step
/// names every mode it relies on.
fn mode_of(group: qymcad_tool::ModeKey, choice: qymcad_tool::Code) -> qymcad_tool::ModeIs {
    qymcad_tool::ModeIs { group, choice: qymcad_tool::ChoiceKey::of(choice) }
}
