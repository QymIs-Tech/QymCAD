//! The Part and its 3D view driven by hand, in real frames, as the released program's window scenarios drove them:
//! what the view shows of a part whose last operation failed, from inside it, from beside it with "In context" on and
//! off, and with its tick off in the tree.

use qymcad_doc::{AnyId, ComponentRec, FeatureCode, Id};
use qymcad_harness::{Driver, Fixture, ToolUse, Typed};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_rebuild::NodeOutcome;
use qymcad_scene::Standing;
use qymcad_tool::{Aim, code};

use crate::start;

mod origins;
mod past_bar;
mod seat_axes;
mod sketch_context;

/// The middle of the top of the first block of the fixtures (40 x 30 x 10 at the origin).
const FIRST_TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// The wall the first block is shelled to, opened at its top, mm: well within the block's 10 of height.
const WALL: f64 = 3.0;

/// The height the block is cut down to so that the shell fails, mm: under the wall, so no wall of 3 stands inside a
/// block 2 high (a rounding of the edge of so low a block rolls on its far edge and builds).
const LOW: f64 = 2.0;

/// How the view shows the bodies of `part`: the standing of each of its items in the scene; empty when none is shown.
fn standing_of(driver: &mut Driver, part: Id<ComponentRec>) -> Vec<Standing> {
    let view = driver.view().expect("the program runs");
    view.scene.items().iter().filter(|item| item.owner() == part).map(qymcad_scene::SceneItem::standing).collect()
}

/// The centre of the tick on the row of the tree showing `row` ([`crate::tick_left_of`]).
fn tick_of(driver: &Driver, row: &str) -> egui::Pos2 {
    let line = driver.tree_row_showing(row).unwrap_or_else(|error| panic!("the row {row:?} is in the tree: {error:?}"));
    let tick = crate::tick_left_of(driver, line).and_then(|node| node.bounds);
    tick.map_or_else(|| panic!("the row {row:?} has a tick"), |rect| rect.center())
}

/// The outcome of the last node of `code`, as the rebuild left it.
pub(crate) fn outcome_of(driver: &mut Driver, code: FeatureCode) -> Option<NodeOutcome> {
    let node = driver.last_node(Some(code)).ok()?;
    let AnyId::Node(node) = node else { return None };
    driver.harness().read(|read| read.derived().node(node).map(|derived| derived.outcome.clone())).flatten()
}

/// What the view shows of a part with a failed last node, from where the person stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    /// Its bodies drawn solid: the part is the one worked in, or the view is of the whole assembly.
    Solid,
    /// Its bodies drawn as ghosts: a neighbour of the part worked in.
    Ghost,
    /// Not drawn.
    Nothing,
}

/// The way the scene shows the bodies of a part, told as [`Seen`].
fn seen(standings: &[Standing]) -> Seen {
    match standings.first() {
        None => Seen::Nothing,
        Some(Standing::Own) => Seen::Solid,
        Some(Standing::Neighbour) => Seen::Ghost,
    }
}

/// A PART WHOSE LAST OPERATION FAILED IS SHOWN WHERE A PART IS SHOWN, AND ONLY THERE. Reported behaviour: with "In
/// context" off, the body of a part whose rounding failed was still drawn as a ghost from inside every other part, and
/// with the part's tick off it was still drawn. The two blocks of an assembly, the first shelled 3 from its top and
/// then its block cut too low for the shell, beside an empty second part: seen from the top, from inside the second
/// part with "In context" off and on, and from the top with the first part's tick off.
#[test]
fn a_part_whose_last_operation_failed_is_shown_only_where_a_part_is() {
    let mut driver = start("part-broken-ghost");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block is built");
    driver.run_named("assembly", code!("new-part")).expect("a second part");
    driver.finish_open().expect("back from the second part, entered as it is made");
    let [first, second] = crate::assembly::parts(&driver)[..] else { panic!("the assembly holds two parts") };

    driver.open_row(AnyId::Component(first)).expect("the first part is stepped into");
    let shell = driver.tool("part", code!("shell")).expect("the shell tool");
    let walled = ToolUse::of(shell, vec![Aim::Face(FIRST_TOP)], vec![Typed::number(code!("thickness"), WALL)]);
    driver.use_tool(&walled).expect("the block is shelled from its top");
    assert!(
        matches!(outcome_of(&mut driver, FeatureCode::Shell), Some(NodeOutcome::Built)),
        "setup: the shell is built"
    );
    let extrusion = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
    driver.open_row(extrusion).expect("the extrusion is reopened");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("length")), &LOW.to_string()).expect("the length is typed");
    driver.enter().expect("the extrusion is applied");
    driver.settle().expect("the rebuild lands");
    let AnyId::Node(prism) = extrusion else { panic!("the extrusion is a node") };
    let extent = driver.harness().read(|read| format!("{:?}", read.doc().node(prism).map(|node| &node.kind)));
    assert!(
        matches!(outcome_of(&mut driver, FeatureCode::Shell), Some(NodeOutcome::Failed { .. })),
        "setup: the shell fails on the low block: {:?}; the extrusion {extent:?}; told {:?}",
        outcome_of(&mut driver, FeatureCode::Shell),
        driver.harness().told().into_iter().map(|told| told.words).collect::<Vec<_>>()
    );
    let inside = seen(&standing_of(&mut driver, first));
    driver.finish_open().expect("the part is left");
    let top = seen(&standing_of(&mut driver, first));

    driver.open_row(AnyId::Component(second)).expect("the second part is stepped into");
    let alone = seen(&standing_of(&mut driver, first));
    let switch = driver.say(key!("wb-in-context"));
    driver.press_words(&switch).expect("the switch In context");
    driver.settle().expect("the view settles");
    let in_context = seen(&standing_of(&mut driver, first));
    driver.press_words(&switch).expect("the switch In context, off again");
    driver.finish_open().expect("the second part is left");

    let row = driver.row_words(AnyId::Component(first)).expect("the first part's row");
    let tick = tick_of(&driver, &row);
    driver.click(tick).expect("the tick of the first part");
    driver.settle().expect("the view settles");
    let hidden = seen(&standing_of(&mut driver, first));
    let visibility = driver.harness().read(|read| read.doc().component(first).map(|part| part.visibility));
    driver.quit();

    let got = [inside, top, alone, in_context, hidden];
    let want = [Seen::Solid, Seen::Solid, Seen::Nothing, Seen::Ghost, Seen::Nothing];
    assert_eq!(
        got, want,
        "inside the part, at the top, beside it alone, beside it in context, its tick off ({visibility:?}, the tick \
         at {tick:?})"
    );
}

/// The top of the cylinder of the fixtures (20 across and 10 high about (20, 15)), at its middle.
const CYLINDER_TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// A tool that takes a face as every edge of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FaceTaker {
    /// The rounding, its radius typed.
    Fillet,
    /// The chamfer, its setback typed.
    Chamfer,
    /// The patch, no size.
    Patch,
}

impl FaceTaker {
    const ALL: [FaceTaker; 3] = [FaceTaker::Fillet, FaceTaker::Chamfer, FaceTaker::Patch];

    /// The code of its command.
    fn tool(self) -> qymcad_tool::Code {
        match self {
            FaceTaker::Fillet => code!("fillet"),
            FaceTaker::Chamfer => code!("chamfer"),
            FaceTaker::Patch => code!("patch"),
        }
    }

    /// The code of the field of its size, none for the patch.
    fn size(self) -> Option<qymcad_tool::Code> {
        match self {
            FaceTaker::Fillet => Some(code!("radius")),
            FaceTaker::Chamfer => Some(code!("leg")),
            FaceTaker::Patch => None,
        }
    }

    /// The kind of node it lays.
    fn node(self) -> FeatureCode {
        match self {
            FaceTaker::Fillet => FeatureCode::Fillet,
            FaceTaker::Chamfer => FeatureCode::Chamfer,
            FaceTaker::Patch => FeatureCode::Patch,
        }
    }
}

/// Where a node laid by a face is reopened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reopened {
    /// In the session it was made in.
    InSession,
    /// After the document was saved and opened again.
    AfterOpening,
}

/// What a node laid by a face holds and how it built: whether its edges are "every edge of a face", and whether it
/// built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LaidByFace {
    /// How the edges are named.
    edges: EdgesNamed,
    /// Whether the node built.
    built: Built,
}

/// How the edges of a node laid by a face are named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EdgesNamed {
    /// As every edge of the faces picked.
    OfAFace,
    /// Otherwise, or no node.
    Otherwise,
}

/// Whether a node built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Built {
    Yes,
    No,
}

/// What the last node of `taker` holds.
fn laid(driver: &mut Driver, taker: FaceTaker) -> LaidByFace {
    let Ok(AnyId::Node(node)) = driver.last_node(Some(taker.node())) else {
        return LaidByFace { edges: EdgesNamed::Otherwise, built: Built::No };
    };
    let of_a_face = driver
        .harness()
        .read(|read| {
            let query = match read.doc().node(node).map(|node| &node.kind) {
                Some(qymcad_doc::FeatureKind::Fillet(fillet)) => Some(fillet.edges.query.clone()),
                Some(qymcad_doc::FeatureKind::Chamfer(chamfer)) => Some(chamfer.edges.query.clone()),
                Some(qymcad_doc::FeatureKind::Patch(patch)) => Some(patch.edges.query.clone()),
                _ => None,
            };
            matches!(query, Some(qymcad_doc::TopoQuery::Adjacent { .. }))
        })
        .unwrap_or(false);
    let edges = if of_a_face { EdgesNamed::OfAFace } else { EdgesNamed::Otherwise };
    let built =
        if matches!(outcome_of(driver, taker.node()), Some(NodeOutcome::Built)) { Built::Yes } else { Built::No };
    LaidByFace { edges, built }
}

/// The faces the tool in hand holds in its slots.
fn faces_in_hand(driver: &Driver) -> usize {
    driver
        .harness()
        .held(|tool| {
            tool.state
                .slots
                .values()
                .flat_map(|fill| fill.values().iter())
                .filter(|value| {
                    matches!(value, qymcad_tool::SlotValue::Item(picked)
                        if picked.sub.is_some_and(|sub| sub.kind() == qymcad_doc::TopoKind::Face))
                })
                .count()
        })
        .unwrap_or(0)
}

/// A ROUNDING, A CHAMFER OR A PATCH LAID BY A CLICK ON A FACE REOPENS WITH THAT FACE, in the session and after the file
/// is opened again: the face is in its slot, the node built as it stands, and Enter with a new size keeps "every edge
/// of this face". Reported behaviour: a rounding laid on the top of a cylinder reopened with no edge picked and
/// previewed both rims, and Enter wrote the edges back as a list.
#[test]
fn a_node_laid_by_a_face_reopens_with_that_face() {
    let mut faults = Vec::new();
    for taker in FaceTaker::ALL {
        for reopened in [Reopened::InSession, Reopened::AfterOpening] {
            let mut driver = start(&format!("part-face-reopen-{taker:?}-{reopened:?}"));
            Fixture::CylinderBody.build(&mut driver).expect("the cylinder is built");
            let tool = driver.tool("part", taker.tool()).expect("the tool");
            let sizes = taker.size().map(|field| Typed::number(field, 2.0)).into_iter().collect();
            driver.use_tool(&ToolUse::of(tool, vec![Aim::Face(CYLINDER_TOP)], sizes)).expect("the top face is taken");
            let made = laid(&mut driver, taker);
            if reopened == Reopened::AfterOpening {
                let path = driver.home().path().join("face-reopen.qcad");
                driver.save_as(&path).expect("saved");
                driver.open(&path).expect("opened");
                // A file opens at the top of its assembly: the part is stepped into, as a person reaches its rows.
                let part = driver.last_component().expect("the part");
                driver.open_row(part).expect("the part is stepped into");
            }
            let node = driver.last_node(Some(taker.node()));
            let words = node.as_ref().ok().and_then(|node| driver.row_words(*node).ok());
            let opened = node.and_then(|node| driver.open_row(node));
            let faces = faces_in_hand(&driver);
            let typed = match taker.size() {
                Some(field) => driver.type_field(&qymcad_tool::FieldKey::of(field), "3"),
                None => Ok(()),
            };
            let entered = driver.enter().and_then(|()| driver.settle());
            let after = laid(&mut driver, taker);
            let told: Vec<String> = driver.harness().told().into_iter().map(|told| told.words).collect();
            driver.quit();
            if let Err(error) = opened.and(typed).and(entered) {
                faults.push(format!("{taker:?} {reopened:?}: laid {made:?}, row {words:?}: {error:?}; told {told:?}"));
                continue;
            }
            let want = LaidByFace { edges: EdgesNamed::OfAFace, built: Built::Yes };
            if (made, faces, after) != (want, 1, want) {
                faults.push(format!(
                    "{taker:?} {reopened:?}: laid {made:?}, reopened with {faces} faces, then {after:?}"
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A point of each base plane clear of the block of the fixtures (40 x 30 x 10 from the origin), where the ray of
/// sight through it meets no body and no other plane before it: the camera looks along (-1, 1, -1).
const BESIDE_THE_BLOCK: [PlaneSpot; 3] = [
    PlaneSpot { plane: qymcad_doc::BasePlane::Xy, at: Point3 { x: 20.0, y: -25.0, z: 0.0 } },
    PlaneSpot { plane: qymcad_doc::BasePlane::Xz, at: Point3 { x: 58.0, y: 0.0, z: 8.0 } },
    PlaneSpot { plane: qymcad_doc::BasePlane::Yz, at: Point3 { x: 0.0, y: -15.0, z: 25.0 } },
];

/// A base plane and a point of it.
struct PlaneSpot {
    plane: qymcad_doc::BasePlane,
    at: Point3,
}

/// THE BASE PLANES TAKE A SKETCH BESIDE A BODY, and are no thing of the view at rest: with the block built, the sketch
/// tool takes each base plane by a click on it clear of the block, as the released program took it; a click with
/// nothing in hand on the same spot takes nothing.
#[test]
fn a_base_plane_takes_a_sketch_beside_a_body() {
    let mut faults = Vec::new();
    for PlaneSpot { plane, at } in BESIDE_THE_BLOCK {
        let mut driver = start(&format!("part-base-plane-{plane:?}"));
        Fixture::Block.build(&mut driver).expect("the block is built");
        driver.click_aim(&Aim::Space(at)).expect("a click with nothing in hand");
        let selected = driver.harness().read(|read| read.selection().items().len()).unwrap_or(0);
        let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
        let using = ToolUse { end: qymcad_harness::End::InHand, ..ToolUse::of(tool, vec![Aim::Space(at)], Vec::new()) };
        let laid = driver.use_tool(&using);
        if driver.tool_in_hand().is_some() && driver.view().map_or(true, |view| view.sketch.is_none()) {
            let _ = driver.enter();
        }
        let sketch = driver.view().ok().and_then(|view| view.sketch);
        let on = sketch
            .and_then(|sketch| driver.harness().read(|read| read.doc().sketch(sketch).map(|rec| rec.plane.clone())))
            .flatten();
        driver.quit();
        if selected != 0 || on != Some(qymcad_doc::SketchPlane::World(plane)) {
            faults
                .push(format!("{plane:?}: {selected} selected by the arrow, the sketch tool {laid:?} laid on {on:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How the axis of a circular pattern is picked in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AxisBy {
    /// A straight edge of the body.
    Edge,
    /// Two vertices, one after the other.
    TwoVertices,
    /// "Pick an axis" chosen in the list of the axis, then a straight edge.
    Listed,
}

/// The top of the block of the fixtures (40 x 30 x 10 from the origin).
const BLOCK_TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };
/// The upright edge of the block at its corner (40, 0), at its middle.
const BLOCK_UPRIGHT: Point3 = Point3 { x: 40.0, y: 0.0, z: 5.0 };
/// The foot of that edge.
const BLOCK_FOOT: Point3 = Point3 { x: 40.0, y: 0.0, z: 0.0 };
/// The head of that edge.
const BLOCK_HEAD: Point3 = Point3 { x: 40.0, y: 0.0, z: 10.0 };

/// THE AXIS OF A CIRCULAR PATTERN IS PICKED IN THE VIEW: a straight edge, two vertices one after the other, or "Pick an
/// axis" chosen in the list of the axis and an edge then, give an axis read on the body (followed through every
/// rebuild), never the part's Z axis, and the pattern builds about it.
#[test]
fn the_axis_of_a_circular_pattern_is_picked_in_the_view() {
    let mut faults = Vec::new();
    for by in [AxisBy::Edge, AxisBy::TwoVertices, AxisBy::Listed] {
        let mut driver = start(&format!("part-array-axis-{by:?}"));
        Fixture::Block.build(&mut driver).expect("the block is built");
        let tool = driver.tool("part", code!("array-circular")).expect("the circular pattern");
        let axis = match by {
            AxisBy::Edge | AxisBy::Listed => vec![Aim::Edge(BLOCK_UPRIGHT)],
            AxisBy::TwoVertices => vec![Aim::Vertex(BLOCK_FOOT), Aim::Vertex(BLOCK_HEAD)],
        };
        let mut picks = vec![Aim::Face(BLOCK_TOP)];
        picks.extend(axis);
        let pick = qymcad_tool::ModeIs {
            group: qymcad_tool::ModeKey::of(code!("about")),
            choice: qymcad_tool::ChoiceKey::of(code!("pick")),
        };
        let modes = if by == AxisBy::Listed { vec![pick] } else { Vec::new() };
        let applied = driver.use_tool(&ToolUse { modes, ..ToolUse::of(tool, picks, Vec::new()) });
        let node = driver.last_node(Some(FeatureCode::CircularArray));
        let read = match node {
            Ok(AnyId::Node(node)) => driver
                .harness()
                .read(|read| match read.doc().node(node).map(|node| &node.kind) {
                    Some(qymcad_doc::FeatureKind::CircularArray(array)) => Some(match (&array.axis, by) {
                        (qymcad_doc::ArrayAxis::Body(on), AxisBy::Edge | AxisBy::Listed) => {
                            matches!(on.axis, qymcad_doc::BodyAxis::Edge(_))
                        }
                        (qymcad_doc::ArrayAxis::Body(on), AxisBy::TwoVertices) => {
                            matches!(on.axis, qymcad_doc::BodyAxis::Vertices(_))
                        }
                        (
                            qymcad_doc::ArrayAxis::Part(_)
                            | qymcad_doc::ArrayAxis::Datum(_)
                            | qymcad_doc::ArrayAxis::Line(_),
                            _,
                        ) => false,
                    }),
                    _ => None,
                })
                .flatten(),
            _ => None,
        };
        let built = matches!(outcome_of(&mut driver, FeatureCode::CircularArray), Some(NodeOutcome::Built));
        let axis_words = match driver.last_node(Some(FeatureCode::CircularArray)) {
            Ok(AnyId::Node(node)) => driver.harness().read(|read| match read.doc().node(node).map(|node| &node.kind) {
                Some(qymcad_doc::FeatureKind::CircularArray(array)) => format!("{:?}", array.axis),
                _ => String::new(),
            }),
            _ => None,
        };
        let told: Vec<String> = driver.harness().told().into_iter().map(|told| told.words).collect();
        driver.quit();
        if !(read == Some(true) && built) {
            faults.push(format!("{by:?}: applied {applied:?}, axis {axis_words:?}, built {built}; told {told:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CLICK ON A BODY OF THE PART STANDS ITS GIZMO, A DRAG TURNS THE VIEW: with the block built, a click on its top with
/// nothing in hand selects the face and takes the move of the body, its gizmo at it, as a click on a part does in an
/// assembly; Esc lets it go, and a drag on the top turns the view, takes no tool and changes nothing of the document.
/// Reported behaviour: a body of a part could be moved only by the command, a click on it showed no gizmo.
#[test]
fn a_click_on_the_body_of_a_part_stands_its_gizmo_and_a_drag_turns_the_view() {
    let mut driver = start("part-body-no-gizmo");
    Fixture::Block.build(&mut driver).expect("the block is built");
    let head = |driver: &Driver| driver.harness().read(|read| read.head().key);
    let before = head(&driver);
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("a click on the top");
    let clicked_holds = driver.tool_in_hand();
    let selected = driver.harness().read(|read| read.selection().items().len()).unwrap_or(0);
    let gizmo = driver.harness().held(|tool| tool.derived.handles.len()).unwrap_or(0);
    // Esc leaves a field, then lets the tool go: twice at most
    for _ in 0..2 {
        if driver.tool_in_hand().is_some() {
            driver.escape().expect("Esc");
        }
    }
    let camera = driver.view().expect("the program runs").camera;
    let from = driver.aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the top is seen");
    let path = qymcad_harness::DragPath {
        from,
        to: from + egui::vec2(120.0, 40.0),
        button: qymcad_harness::Button::Primary,
        steps: None,
    };
    driver.drag(&path).expect("a drag on the top");
    let dragged_holds = driver.tool_in_hand();
    let now = driver.view().expect("the program runs").camera;
    let turned = now.orbit != camera.orbit || now.target != camera.target;
    let after = head(&driver);
    driver.quit();
    let mut faults = Vec::new();
    let moves = clicked_holds.as_ref().is_some_and(|tool| tool.tool.as_str() == "gizmo-step");
    if !moves || gizmo == 0 || selected != 1 {
        faults.push(format!("the click took {clicked_holds:?} with {gizmo} handles, {selected} selected"));
    }
    if dragged_holds.is_some() || !turned || after != before {
        faults.push(format!(
            "the drag took {dragged_holds:?}, the view turned: {turned}, the document kept: {}",
            after == before
        ));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A DOUBLE CLICK ON A BODY TAKES THE WHOLE BODY: one click selects the face, two the body it belongs to, and nothing
/// is taken into hand - the released program selected the body (`whole_body_on_double_click`) and reopened a node only
/// from its row of the tree. A double click on the top of the block reopened the extrusion that made it.
#[test]
fn a_double_click_on_a_body_selects_the_whole_body_and_reopens_nothing() {
    let mut driver = start("double-click-takes-the-body");
    Fixture::Block.build(&mut driver).expect("the block is built");
    driver.put_down().expect("nothing in hand");
    let top = driver.aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the top is seen");
    driver.double_click(top).expect("a double click on the top");
    let held = driver.tool_in_hand();
    let whole = driver
        .harness()
        .read(|read| {
            let items = read.selection().items();
            items.len() == 1 && items.iter().all(|picked| picked.sub.is_none())
        })
        .unwrap_or(false);
    driver.quit();
    assert!(held.is_none() && whole, "a double click on the top took {held:?} and selected the whole body: {whole}");
}

/// A BOSS ON A BLOCK WHOSE TOP WAS COPIED OUT AS A SHEET JOINS THE BLOCK: a sheet stands beside the part's solid and
/// is never the body an operation of the part lands on, as the released program held (`active_body` passed over
/// `is_sheet_body`). The boss joined the sheet, the last body made, and was refused: "the operation produced nothing".
#[test]
fn a_boss_on_a_block_whose_top_was_copied_out_joins_the_block_not_the_sheet() {
    let mut driver = start("boss-beside-a-sheet");
    Fixture::BlockSheetAndBoss.build(&mut driver).expect("the block, its top copied out and a boss on it");
    let boss = outcome_of(&mut driver, FeatureCode::Prism);
    driver.quit();
    assert!(matches!(boss, Some(NodeOutcome::Built)), "the boss on the block: {boss:?}");
}

/// A DATUM PLANE CLICKED IN THE TREE WITH THE SKETCH IN HAND IS THE PLANE IT STANDS ON: a reference is a pick, the row
/// as the view, as the released tree gave the plane to the tool waiting for one (the slot of a plane takes "a datum
/// plane, in the view or as its tree row"). The click on the row only selected the plane and the sketch waited on.
#[test]
fn a_datum_plane_clicked_in_the_tree_with_the_sketch_in_hand_is_the_plane_it_stands_on() {
    let mut driver = start("datum-plane-row-takes-the-sketch");
    Fixture::LoftSquares.build(&mut driver).expect("two squares, one on a datum plane");
    let on_datum = |driver: &Driver| {
        driver
            .harness()
            .read(|read| {
                read.doc().sketches().iter().filter(|s| matches!(s.plane, qymcad_doc::SketchPlane::Datum(_))).count()
            })
            .unwrap_or(0)
    };
    let before = on_datum(&driver);
    let plane = driver.last_node(Some(FeatureCode::Plane)).expect("the datum plane");
    driver.clear_selection().expect("nothing selected");
    let sketch = driver.tool("part", code!("sketch")).expect("the sketch tool");
    driver.take(&sketch).expect("the sketch in hand, waiting for its plane");
    let words = driver.row_words(plane).expect("the row of the plane");
    let at = driver.place_of(&words).expect("the row on screen");
    driver.click(at).expect("the row of the plane clicked");
    let after = on_datum(&driver);
    driver.quit();
    assert_eq!(after, before + 1, "a click on the row of the datum plane laid {} sketches on it", after - before);
}

/// A FEATURE PICKED IN THE TREE LIGHTS THE FACES IT MADE: the extrusion of the block selected by its row, the top of
/// the block, away from the pointer, is painted otherwise than with nothing selected. Reported behaviour: a feature
/// selected in the tree did not light in the view what it made.
#[test]
fn a_feature_picked_in_the_tree_lights_the_faces_it_made() {
    let mut driver = start("feature-lit");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.put_down().expect("nothing in hand");
    let prism = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion of the block");
    let away = driver.on_screen(Point3 { x: -40.0, y: -40.0, z: 0.0 }).expect("a place beside the block");
    let top = driver.on_screen(Point3 { x: 20.0, y: 15.0, z: 10.0 }).expect("the top of the block");
    let before = crate::sketch::resting_at(&mut driver, away);
    driver.select_row(prism).expect("the extrusion's row selected");
    let after = crate::sketch::resting_at(&mut driver, away);
    let changed = crate::sketch::changed_near(&crate::sketch::Shots { before: &before, after: &after }, top, 6.0);
    driver.quit();
    assert!(changed > 0, "the top of the block is painted as with nothing selected");
}

/// THE BODIES BEHIND A SKETCH OPEN ARE PUT ASIDE BY ITS SWITCH: the block's sketch opened by its row, the block stands
/// behind it; "Show bodies" pressed on the bar, no body is drawn. Reported behaviour: in a sketch the body could not be
/// switched off from view.
#[test]
fn the_bodies_behind_a_sketch_open_are_put_aside_by_its_switch() {
    let mut driver = start("sketch-bodies-switch");
    Fixture::Block.build(&mut driver).expect("the block");
    let sketch =
        driver.harness().read(|read| read.doc().sketches().ids().next()).flatten().expect("the block's sketch");
    driver.open_row(AnyId::Sketch(sketch)).expect("the sketch opened");
    driver.settle().expect("settled");
    let bodies = |driver: &mut Driver| driver.view().map(|view| view.scene.items().len()).unwrap_or_default();
    let before = bodies(&mut driver);
    let switch = driver.say(key!("sk-show-bodies"));
    let pressed = driver.press_words(&switch);
    driver.settle().expect("settled");
    let after = bodies(&mut driver);
    driver.quit();
    assert!(before > 0, "no body behind the sketch open");
    assert!(pressed.is_ok() && after == 0, "\"Show bodies\" pressed ({pressed:?}): {after} bodies still drawn");
}

/// A BASE PLANE CLICKED UNDER THE ORIGIN WITH A TOOL IN HAND IS THE TOOL'S PLANE, as a click on the plane in the view
/// is: for each of the three base planes, the sketch in hand and the Origin unfolded, a click on the plane's row lays
/// the sketch on that plane; the section in hand cuts the view on XY. With nothing in hand the row keeps making a
/// sketch on its plane
/// (`the_origin_lists_the_base_planes_and_a_click_on_one_makes_a_sketch`).
///
/// Reported behaviour: a base plane under the Origin clicked with the section in hand made a sketch, the section took
/// nothing.
#[test]
fn a_base_plane_clicked_under_the_origin_with_a_tool_in_hand_is_the_tools_plane() {
    let mut faults = Vec::new();
    for BaseRow { base, words } in [
        BaseRow { base: qymcad_doc::BasePlane::Xy, words: key!("plane-xy") },
        BaseRow { base: qymcad_doc::BasePlane::Xz, words: key!("plane-xz") },
        BaseRow { base: qymcad_doc::BasePlane::Yz, words: key!("plane-yz") },
    ] {
        let mut driver = start("base-plane-row-takes-the-sketch");
        Fixture::FirstPart.build(&mut driver).expect("a part");
        let on = |driver: &Driver| {
            driver
                .harness()
                .read(|read| {
                    read.doc().sketches().iter().filter(|s| s.plane == qymcad_doc::SketchPlane::World(base)).count()
                })
                .unwrap_or(0)
        };
        let before = on(&driver);
        let sketch = driver.tool("part", code!("sketch")).expect("the sketch tool");
        driver.take(&sketch).expect("the sketch in hand, waiting for its plane");
        unfold_the_origin(&mut driver);
        driver.press(words).expect("the row of the base plane clicked");
        let laid = on(&driver) - before;
        driver.quit();
        if laid != 1 {
            faults.push(format!("{base:?}: {laid} sketches laid on it"));
        }
    }
    let mut driver = start("base-plane-row-takes-the-section");
    Fixture::FirstPart.build(&mut driver).expect("a part");
    let section = driver.tool("part", code!("section")).expect("the section");
    driver.take(&section).expect("the section in hand");
    unfold_the_origin(&mut driver);
    driver.press(key!("plane-xy")).expect("the row of XY clicked");
    driver.settle().expect("settled");
    let cut = driver.view().expect("the view").scene.section().is_some();
    driver.quit();
    if !cut {
        faults.push("the section in hand: XY clicked under the Origin cuts nothing".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A base plane and the words of its row under the Origin.
struct BaseRow {
    base: qymcad_doc::BasePlane,
    words: qymcad_phrase::Key,
}

/// The Origin of the tree unfolded by its heading, as a person opens it to reach the base planes.
fn unfold_the_origin(driver: &mut Driver) {
    let origin = driver.say(key!("tree-origin-node"));
    let heading = driver.tree_row_showing(&origin).expect("the Origin heading");
    driver.click(heading.center()).expect("the Origin unfolded");
}

/// THE CAMERA STAYS WHERE IT WAS LEFT AFTER A FEATURE IS APPLIED: the block, the fillet taken, the view zoomed in by
/// the wheel while the tool is in hand, the top front edge clicked and Enter - the corner of the block stands on the
/// screen where it stood after the zoom, not where it stood when the tool was taken. Reported behaviour: after a
/// feature was applied the camera jumped instead of staying where it was.
#[test]
fn the_camera_stays_where_it_was_left_after_a_feature_is_applied() {
    let mut driver = start("camera-after-apply");
    Fixture::Block.build(&mut driver).expect("the block");
    let corner = Point3 { x: 40.0, y: 30.0, z: 10.0 };
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.settle().expect("settled");
    let taken = driver.on_screen(corner).expect("the corner on the screen");
    let middle = driver.on_screen(Point3 { x: 20.0, y: 15.0, z: 5.0 }).expect("the block on the screen");
    driver.wheel(middle, 3.0).expect("zoomed in");
    driver.settle().expect("settled");
    let zoomed = driver.on_screen(corner).expect("the corner on the screen");
    driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the edge");
    driver.settle().expect("settled");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    driver.frames_seen(10, |_| {});
    let after = driver.on_screen(corner).expect("the corner on the screen");
    driver.quit();
    assert!(
        // the zoom of the wheel eases in over a few frames: after Apply the corner stands by its zoomed place, far from
        // where the tool was taken
        applied && taken.distance(zoomed) > 5.0 && after.distance(zoomed) * 4.0 < after.distance(taken),
        "the corner at {taken:?} when taken, {zoomed:?} zoomed, {after:?} after Apply"
    );
}

/// A way a sketch is entered while a tool of the part is in hand.
#[derive(Clone, Copy, Debug)]
enum Entered {
    /// A double click on the row of the sketch.
    RowDoubleClicked,
    /// A new sketch on the top of the block, from its card.
    NewOnAFace,
}

/// A TOOL OF THE PART IS PUT DOWN WHEN A SKETCH IS ENTERED: a block with a sketch on its top, the extrusion taken; the
/// sketch entered by a double click on its row, or a new sketch made on the face - the extrusion is no longer in hand,
/// and the sheet of the sketch is shown flat, the eye square on it. Reported behaviour: a tool taken in the part stayed
/// in the 3D view after a sketch was entered; the tools were not let go between the workbenches, the sketch opened with
/// the 3D view.
#[test]
fn a_tool_of_the_part_is_put_down_when_a_sketch_is_entered() {
    let mut faults = Vec::new();
    for way in [Entered::RowDoubleClicked, Entered::NewOnAFace] {
        let mut driver = start(&format!("tool-down-on-sketch-{way:?}"));
        Fixture::SketchOnBlockTop.build(&mut driver).expect("a sketch on the top of the block");
        driver.finish_open().expect("the sketch finished");
        let sketch = driver.harness().read(|read| read.doc().sketches().ids().last()).flatten().expect("the sketch");
        let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
        driver.take(&extrude).expect("taken");
        driver.settle().expect("settled");
        match way {
            Entered::RowDoubleClicked => {
                let row = crate::row_rect(&driver, AnyId::Sketch(sketch)).center();
                driver.double_click(row).expect("the row of the sketch double-clicked");
            }
            Entered::NewOnAFace => {
                let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
                driver.take(&tool).expect("the sketch tool taken");
                driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the top clicked");
            }
        }
        driver.settle().expect("settled");
        driver.frames_seen(20, |_| {});
        let view = driver.view().expect("the view");
        let open = view.sketch.is_some();
        // the sheet of the sketch on the top is shown flat: the eye looks straight down on it
        let square = Some(-view.camera.basis().forward.get().z);
        let in_hand = driver.tool_in_hand();
        // the sketch left, the 3D view comes back as it stood before the tool: not the sheet
        driver.finish_open().expect("the sketch finished");
        driver.frames_seen(20, |_| {});
        let back = -driver.view().expect("the view").camera.basis().forward.get().z;
        driver.quit();
        if !open || in_hand.as_ref() == Some(&extrude) || !square.is_some_and(|z| z > 0.999) || back > 0.99 {
            faults.push(format!(
                "{way:?}: a sketch open {open}, in hand {in_hand:?}, the eye's way up the sheet {square:?}, after \
                 the sketch {back}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
