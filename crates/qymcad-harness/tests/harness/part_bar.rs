//! THE BAR OF A TOOL OF THE PART NAMES WHAT IT TAKES, as the released bar named its picks: the plane of a mirror or of a
//! datum plane, the diameter of the rim of a thread, the body a pattern copies, the two bodies of a boolean, the vertex
//! of a datum point, the sketch of a hole at its points, the profile and the path of a sweep; the recognition of a mesh
//! offers what comes out of it only when made anew, and counts what it finds on the bar.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, Code, code};

use crate::part_dress::{FRONT, TOP};
use crate::start;

/// A tool whose bar names the plane it takes: the clicks, the words its readout leads with, and the name it must say.
struct PlaneNamed {
    tool: Code,
    clicks: Vec<Aim>,
    head: qymcad_phrase::Key,
    named: Taken,
}

/// What a plane named on the bar was taken as.
enum Taken {
    /// A face of the block: named by its part.
    Face,
    /// The base plane XY: named "World XY".
    BaseXy,
}

/// THE BAR NAMES THE PLANE A TOOL TAKES, as the released bar said "Plane: ..." and "From: ..." (`cmd-plane-is`,
/// `cmd-from-is` by `plane_named`): the mirror with the block as its body and its front, then the base plane XY, as the
/// plane; the datum plane offset from the top, then from XY - the bar names a face of the part, or "World XY", and no
/// longer counts it. Red before: the bar said only "selected: 1".
#[test]
fn the_bar_names_the_plane_a_tool_takes() {
    let xy = crate::part_profile::PLANE_XY;
    let row = |tool: Code, clicks: Vec<Aim>, head, named| PlaneNamed { tool, clicks, head, named };
    let rows = [
        row(code!("mirror"), vec![Aim::Face(FRONT), Aim::Face(FRONT)], key!("cmd-plane-is"), Taken::Face),
        row(code!("mirror"), vec![Aim::Face(FRONT), xy.clone()], key!("cmd-plane-is"), Taken::BaseXy),
        row(code!("datum-plane"), vec![Aim::Face(TOP)], key!("cmd-from-is"), Taken::Face),
        row(code!("datum-plane"), vec![xy], key!("cmd-from-is"), Taken::BaseXy),
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("plane-named-{}", row.tool));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", row.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        for at in &row.clicks {
            driver.click_aim(at).expect("a click");
        }
        driver.settle().expect("settled");
        let drawn = crate::sketch::words_drawn(&driver);
        let head = driver.say(row.head);
        let head = head.split('{').next().unwrap_or_default().trim_end().to_owned();
        let named = match row.named {
            Taken::Face => "Part 1".to_owned(),
            Taken::BaseXy => driver.harness().say(
                &qymcad_phrase::Phrase::new(key!("cmd-world-plane"))
                    .with("plane", qymcad_phrase::Arg::Text("XY".to_owned())),
            ),
        };
        driver.quit();
        if !drawn.iter().any(|words| words.contains(&head) && words.contains(&named)) {
            faults.push(format!("{}: wanted {head} {named}, the bar {drawn:?}", row.tool));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BAR OF A THREAD NAMES THE DIAMETER IT TAKES, as the released bar said "Ø20.0 as the geometry has it"
/// (`cmd-actual-diameter`, one decimal; here the decimals the person set): the thread taken on the cylinder of 20 and its side clicked - the bar says the diameter of
/// the rim the geometry has, and no longer counts it. Red before: the bar said "selected: 1".
#[test]
fn the_bar_of_a_thread_names_the_diameter_it_takes() {
    let mut driver = start("thread-diameter-named");
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    let tool = driver.tool("part", code!("thread")).expect("the thread");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Face(Point3 { x: 30.0, y: 15.0, z: 5.0 })).expect("the side of the cylinder");
    driver.settle().expect("settled");
    let drawn = crate::sketch::words_drawn(&driver);
    let named = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("cmd-actual-diameter")).with("d", qymcad_phrase::Arg::length_digits(20.0)),
    );
    driver.quit();
    assert!(drawn.iter().any(|words| words.contains(&named)), "the bar {drawn:?}, wanted {named:?}");
}

/// A tool that counts the faces it takes in words of its own: its code and the key of its readout.
struct FacesCounted {
    tool: Code,
    readout: qymcad_phrase::Key,
}

/// THE SHELL AND THE DRAFT COUNT THE FACES THEY TAKE IN THEIR OWN WORDS, as the released bars said "Faces to open: n"
/// and "Faces to tilt: n" (`cmd-open-faces-n`, `cmd-draft-faces-n`): the tool taken on the block and its front clicked
/// - the bar says one face in the words of the tool. Red before: both said "Faces: 1".
#[test]
fn the_shell_and_the_draft_count_the_faces_they_take_in_their_own_words() {
    let rows = [
        FacesCounted { tool: code!("shell"), readout: key!("cmd-open-faces-n") },
        FacesCounted { tool: code!("draft"), readout: key!("cmd-draft-faces-n") },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("faces-counted-{}", row.tool));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", row.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Face(FRONT)).expect("the front");
        driver.settle().expect("settled");
        let drawn = crate::sketch::words_drawn(&driver);
        let wanted = driver
            .harness()
            .say(&qymcad_phrase::Phrase::new(row.readout).with("n", qymcad_phrase::Arg::count(1_usize)));
        driver.quit();
        if !drawn.iter().any(|words| words.contains(&wanted)) {
            faults.push(format!("{}: wanted {wanted:?}, the bar {drawn:?}", row.tool));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BAR OF A CIRCULAR PATTERN NAMES THE DATUM AXIS IT TURNS ABOUT, as the released bar named the axis picked
/// ("Axis: name"): a datum axis laid along the top front edge of the block, then the circular pattern taken on the block
/// and the axis clicked - the bar names the axis by its row. Red before: the bar said "selected: 1".
#[test]
fn the_bar_of_a_circular_pattern_names_the_datum_axis() {
    let mut driver = start("circular-axis-named");
    Fixture::Block.build(&mut driver).expect("the block");
    let along = Point3 { x: 20.0, y: 0.0, z: 10.0 };
    let datum = driver.tool("part", code!("datum-axis")).expect("the datum axis");
    driver.take(&datum).expect("taken");
    driver.click_aim(&Aim::Edge(along)).expect("the top front edge");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let axis = driver.harness().read(|read| read.doc().axes().iter().last().map(|axis| axis.id)).flatten();
    let axis = axis.expect("a datum axis made");
    let array = driver.tool("part", code!("array-circular")).expect("the circular pattern");
    driver.take(&array).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the block");
    driver.settle().expect("settled");
    driver.calm_frames();
    driver.click_aim(&Aim::DatumAxis(along)).expect("the datum axis");
    driver.settle().expect("settled");
    let drawn = crate::sketch::words_drawn(&driver);
    let name = driver.row_words(qymcad_doc::AnyId::Axis(axis)).expect("the row of the axis");
    let wanted = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("cmd-axis-is")).with("what", qymcad_phrase::Arg::Text(name)));
    driver.quit();
    assert!(drawn.iter().any(|words| words.contains(&wanted)), "the bar {drawn:?}, wanted {wanted:?}");
}

/// THE BAR OF A PATTERN OF A BODY NAMES THE BODY IT COPIES, as the released bar said "Body: name" (`cmd-taken-body` by
/// `taken_line`) for both patterns: the linear and the circular pattern taken and the top of the block clicked - the
/// bar names the block's body by the name its row bears, "Body 1". Red before: the bar said "selected: 1".
#[test]
fn the_bar_of_a_pattern_names_the_body_it_copies() {
    let mut driver = start("pattern-body-named");
    Fixture::Block.build(&mut driver).expect("the block");
    let wanted = body_named(&driver, key!("cmd-taken-body"), 1);
    let mut faults = Vec::new();
    for tool in [code!("array-linear"), code!("array-circular")] {
        let pattern = driver.tool("part", tool.clone()).expect("the pattern");
        driver.take(&pattern).expect("taken");
        driver.click_aim(&Aim::Face(TOP)).expect("the block");
        driver.settle().expect("settled");
        let drawn = crate::sketch::words_drawn(&driver);
        if !drawn.iter().any(|words| words.contains(&wanted)) {
            faults.push(format!("{tool:?}: the bar {drawn:?}, wanted {wanted:?}"));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The words of a body named on a bar: `key` with the made name of the body numbered `ordinal`.
fn body_named(driver: &Driver, key: qymcad_phrase::Key, ordinal: i64) -> String {
    let name = qymcad_phrase::Arg::Text(crate::body_words(driver, ordinal));
    driver.harness().say(&qymcad_phrase::Phrase::new(key).with("name", name))
}

/// THE BAR OF A BOOLEAN NAMES EACH OF ITS BODIES IN A PLACE OF ITS OWN ("A = name", "B = name"), as the released bar
/// named them (`cmd-bool-a-is`, `cmd-bool-a-b`), and a boolean reopened takes a new kind at Enter: the upper of the two
/// pieces selected before the boolean is A, "A = Body 3" (the fixture's split numbers its upper piece 3); the lower one
/// clicked is B, "B = Body 1"; no place says "selected: 1"; the boolean made and reopened by a double click on its row
/// names A and B again, Union chosen and Enter - the node unites. A body picked anew in the reopened boolean is not
/// checked here: the bodies it consumed are not drawn while it is edited. Red before: both places said "selected: 1".
#[test]
fn the_bar_of_a_boolean_names_each_of_its_bodies() {
    let mut driver = start("boolean-bodies-named");
    Fixture::OverlappingPiecesUpperPicked.build(&mut driver).expect("the two pieces");
    let a = body_named(&driver, key!("bool-body-a"), 3);
    let b = body_named(&driver, key!("bool-body-b"), 1);
    let boolean = driver.tool("part", code!("boolean")).expect("the boolean");
    driver.take(&boolean).expect("the boolean taken");
    driver.settle().expect("settled");
    let mut faults = Vec::new();
    let shown = |driver: &Driver, words: &str| crate::sketch::words_drawn(driver).iter().any(|w| w.contains(words));
    let counted = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("opt-selected-n")).with("n", qymcad_phrase::Arg::Count(1)));
    if !shown(&driver, &a) {
        faults.push(format!("A alone: no {a:?} on {:?}", crate::sketch::words_drawn(&driver)));
    }
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 0.0, z: 2.5 })).expect("the lower piece clicked");
    driver.settle().expect("settled");
    if !shown(&driver, &a) || !shown(&driver, &b) || shown(&driver, &counted) {
        faults
            .push(format!("A and B: no {a:?} or {b:?}, or {counted:?}, on {:?}", crate::sketch::words_drawn(&driver)));
    }
    driver.enter().expect("Enter");
    driver.settle().expect("the boolean built");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::BodyBoolean)).expect("Enter built no boolean");
    let qymcad_doc::AnyId::Node(node) = made else { panic!("the boolean is no node: {made:?}") };
    driver.double_click(crate::row_rect(&driver, made).center()).expect("the row reopens the boolean");
    driver.settle().expect("settled");
    if !shown(&driver, &a) || !shown(&driver, &b) {
        faults.push(format!("reopened: no {a:?} or {b:?} on {:?}", crate::sketch::words_drawn(&driver)));
    }
    let union = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("op")),
        choice: qymcad_tool::ChoiceKey::of(code!("union")),
    };
    driver.set_mode(&union).expect("Union chosen");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let op = driver.harness().read(|read| match read.doc().timeline().node(node).map(|held| &held.kind) {
        Some(qymcad_doc::FeatureKind::BodyBoolean(boolean)) => Some(boolean.op),
        _ => None,
    });
    driver.quit();
    if op.flatten() != Some(qymcad_doc::BodyOp::Union) {
        faults.push(format!("the boolean reopened, Union and Enter: the node makes {op:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The boolean the node `node` makes: its base, its tool and the kind.
fn boolean_of(driver: &Driver, node: qymcad_doc::Id<qymcad_doc::Node>) -> Option<qymcad_doc::BodyBooleanFeature> {
    driver
        .harness()
        .read(|read| match read.doc().timeline().node(node).map(|held| &held.kind) {
            Some(qymcad_doc::FeatureKind::BodyBoolean(boolean)) => Some(boolean.clone()),
            _ => None,
        })
        .flatten()
}

/// The bodies the 3D view draws now.
fn drawn_bodies(driver: &mut Driver) -> Vec<qymcad_doc::BodyRef> {
    let view = driver.view().expect("the view");
    view.scene.items().iter().filter_map(qymcad_scene::SceneItem::body).collect()
}

/// A BOOLEAN REOPENED SHOWS THE BODIES IT CONSUMED, AND THEY ARE PICKED ANEW: while a node is edited the view draws
/// the bodies it consumes and hides its outputs and what is built on them (the released program showed
/// the source of a feature edited, `edit_hidden_bodies`). The upper piece cut by the lower one, the boolean reopened
/// by a double click on its row - both pieces are drawn; Esc until it is put down - the view draws what it drew before
/// the reopen; reopened again, A and B let go by their resets, the lower piece clicked, then the upper one, and Enter -
/// the node cuts the lower piece by the upper one. Red before: the bodies consumed were not drawn, a click took
/// nothing, and Enter left the node as it was.
#[test]
fn a_boolean_reopened_shows_the_bodies_it_consumed_and_takes_them_anew() {
    let mut driver = start("boolean-reopened-picks");
    Fixture::OverlappingPiecesUpperPicked.build(&mut driver).expect("the two pieces");
    let lower = Aim::Face(Point3 { x: 20.0, y: 0.0, z: 2.5 });
    let upper = Aim::Face(Point3 { x: 5.0, y: 15.0, z: 10.0 });
    let boolean = driver.tool("part", code!("boolean")).expect("the boolean");
    driver.take(&boolean).expect("the boolean taken");
    driver.click_aim(&lower).expect("the lower piece clicked");
    driver.enter().expect("Enter");
    driver.settle().expect("the boolean built");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::BodyBoolean)).expect("Enter built no boolean");
    let qymcad_doc::AnyId::Node(node) = made else { panic!("the boolean is no node: {made:?}") };
    let before = boolean_of(&driver, node).expect("the boolean of the node");
    let at_end = drawn_bodies(&mut driver);
    let a = body_named(&driver, key!("bool-body-a"), 3);
    let b = body_named(&driver, key!("bool-body-b"), 1);
    let mut faults = Vec::new();
    driver.double_click(crate::row_rect(&driver, made).center()).expect("the row reopens the boolean");
    driver.settle().expect("settled");
    let editing = drawn_bodies(&mut driver);
    if !editing.contains(&before.base) || !editing.contains(&before.tool) {
        faults.push(format!("reopened: the view draws {editing:?}, not both {:?} and {:?}", before.base, before.tool));
    }
    // Esc steps back the last pick first, then puts the tool down
    let mut presses = 0;
    while driver.tool_in_hand().is_some() && presses < 5 {
        driver.escape().expect("Esc");
        presses += 1;
    }
    driver.settle().expect("settled");
    let after_esc = drawn_bodies(&mut driver);
    if driver.tool_in_hand().is_some() || after_esc != at_end {
        faults.push(format!("after Esc the view draws {after_esc:?}, at the end it drew {at_end:?}"));
    }
    driver.double_click(crate::row_rect(&driver, made).center()).expect("the row reopens the boolean again");
    driver.settle().expect("settled");
    for words in [&b, &a] {
        let reset = driver.slot_reset(words).unwrap_or_else(|| panic!("the reset of {words:?}"));
        driver.click(reset.center()).expect("let go");
        driver.settle().expect("settled");
    }
    driver.click_aim(&lower).expect("the lower piece clicked as A");
    driver.settle().expect("settled");
    driver.click_aim(&upper).expect("the upper piece clicked as B");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let after = boolean_of(&driver, node).expect("the boolean of the node");
    driver.quit();
    if after.base != before.tool || after.tool != before.base {
        faults.push(format!("the lower piece then the upper one picked and Enter: {after:?}, was {before:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BAR OF A DATUM POINT AT A VERTEX ASKS FOR A VERTEX, THEN SAYS IT IS PICKED, as the released bar said "- click a
/// body vertex -" and "vertex picked" (`cmd-pick-vertex`, `cmd-vertex-picked`, `datum_point_opts`): the datum point
/// taken on the block and "To a vertex" chosen - the bar asks for a vertex; the top back right corner clicked - it
/// says "vertex picked". Red before: it asked in the words of the plate and then said "selected: 1".
#[test]
fn the_bar_of_a_datum_point_at_a_vertex_says_it_is_picked() {
    let mut driver = start("datum-point-vertex-picked");
    Fixture::Block.build(&mut driver).expect("the block");
    let point = driver.tool("part", code!("datum-point")).expect("the datum point");
    driver.take(&point).expect("the datum point taken");
    let vertex = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("by")),
        choice: qymcad_tool::ChoiceKey::of(code!("vertex")),
    };
    crate::part_dress::choose(&mut driver, &vertex);
    driver.settle().expect("settled");
    let ask = driver.say(key!("cmd-pick-vertex"));
    let asked = crate::sketch::words_drawn(&driver).iter().any(|words| words.contains(&ask));
    driver.click_aim(&Aim::Vertex(Point3 { x: 40.0, y: 30.0, z: 10.0 })).expect("a vertex clicked");
    driver.settle().expect("settled");
    driver.calm_frames();
    let picked = driver.say(key!("cmd-vertex-picked"));
    let drawn = crate::sketch::words_drawn(&driver);
    driver.quit();
    let said = drawn.iter().any(|words| words.contains(&picked));
    assert!(asked && said, "asked {ask:?}: {asked}; then {picked:?}: {said} on {drawn:?}");
}

/// THE BAR OF A HOLE AT A SKETCH'S POINTS NAMES THE SKETCH AND COUNTS ITS POINTS, as the released bar said "Sketch:
/// name - points: N" (`cmd-sketch-points`, `hole_opts`): two lone points laid in a sketch on the top of the block, the
/// hole taken, "by sketch" chosen and the row of the sketch clicked - the bar names the sketch as its row reads, with
/// 2 points; the hole drilled into the block, its sketch deleted and the hole reopened by its row - the bar says the sketch is unset
/// ("Sketch?", `cmd-sketch-unset`). Red before: it said "selected: 1".
#[test]
fn the_bar_of_a_hole_at_a_sketchs_points_names_the_sketch_and_counts_them() {
    let mut driver = start("hole-sketch-points");
    Fixture::SketchOnBlockTop.build(&mut driver).expect("a sketch on the block");
    let point = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&point).expect("taken");
    for at in [qymcad_math::Point2 { x: 10.0, y: 10.0 }, qymcad_math::Point2 { x: 30.0, y: 20.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a point put");
    }
    driver.put_down().expect("put down");
    driver.finish_open().expect("the sketch finished");
    let sketch = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch)).expect("the sketch");
    let hole = driver.tool("part", code!("hole")).expect("the hole");
    driver.take(&hole).expect("the hole taken");
    let by_sketch = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("place")),
        choice: qymcad_tool::ChoiceKey::of(code!("by-sketch")),
    };
    crate::part_dress::choose(&mut driver, &by_sketch);
    driver.click(crate::row_rect(&driver, sketch).center()).expect("the row of the sketch clicked");
    driver.settle().expect("settled");
    let name = qymcad_phrase::Arg::Text(driver.row_words(sketch).expect("the words of the row"));
    let wanted = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("cmd-sketch-points"))
            .with("name", name)
            .with("n", qymcad_phrase::Arg::Count(2)),
    );
    let drawn = crate::sketch::words_drawn(&driver);
    let mut faults = Vec::new();
    if !drawn.iter().any(|words| words.contains(&wanted)) {
        faults.push(format!("the sketch taken: the bar {drawn:?}, wanted {wanted:?}"));
    }
    if driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("body"))).is_empty())
        == Some(true)
    {
        driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the block clicked to drill");
        driver.settle().expect("settled");
    }
    // the points stand on the top, and the hole goes along the normal of the sketch unless flipped into the block
    let into = qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code!("flip")), is: qymcad_tool::Lit::On };
    driver.set_switch(&into).expect("the flip into the block");
    driver.enter().expect("Enter");
    driver.settle().expect("the hole drilled");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::Hole)).expect("Enter drilled no hole");
    driver.select_row(sketch).expect("the row of the sketch pressed");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.enter().expect("the question answered yes");
    driver.settle().expect("settled");
    driver.double_click(crate::row_rect(&driver, made).center()).expect("the row reopens the hole");
    driver.settle().expect("settled");
    let unset = driver.say(key!("cmd-sketch-unset"));
    let drawn = crate::sketch::words_drawn(&driver);
    driver.quit();
    if !drawn.iter().any(|words| words.contains(&unset)) {
        faults.push(format!("the sketch deleted, the hole reopened: the bar {drawn:?}, wanted {unset:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BAR OF A SWEEP NAMES ITS PROFILE AND ITS PATH, as the released bar said "Profile: name" (`cmd-profile-is`) and
/// named the path sketch it took (`sweep_opts`): the square and the line selected in that order, the sweep taken - the
/// bar says "Profile:" with the name of the square's sketch as its row reads, and the name of the line's sketch; the
/// sweep made and reopened by a double click on its row, its path held as the contour of the line - the bar names the
/// line's sketch still. Red before: both said "selected: 1"; reopened, the path said "Contour".
#[test]
fn the_bar_of_a_sweep_names_its_profile_and_its_path() {
    let mut driver = start("sweep-named");
    Fixture::SweepStraight.build(&mut driver).expect("the square and the line");
    let [square, line] = crate::part_profile::sketches(&driver)[..] else { panic!("two sketches") };
    let sweep = driver.tool("part", code!("sweep")).expect("the sweep");
    driver.take(&sweep).expect("the sweep taken");
    driver.settle().expect("settled");
    let profile = qymcad_phrase::Arg::Text(driver.row_words(square).expect("the row of the square"));
    let profile = driver.harness().say(&qymcad_phrase::Phrase::new(key!("cmd-profile-is")).with("name", profile));
    let path = driver.row_words(line).expect("the row of the line");
    let bar = crate::ToolBar { head: driver.say(key!("cmd-sweep")) };
    let mut faults = Vec::new();
    if !(bar.shows(&driver, &profile) && bar.shows(&driver, &path)) {
        faults.push(format!("taken: {:?}, wanted {profile:?} and {path:?}", crate::sketch::words_drawn(&driver)));
    }
    driver.enter().expect("Enter");
    driver.settle().expect("the sweep made");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::Sweep)).expect("Enter made no sweep");
    driver.double_click(crate::row_rect(&driver, made).center()).expect("the row reopens the sweep");
    driver.settle().expect("settled");
    if !bar.shows(&driver, &path) {
        faults.push(format!("reopened: {:?}, wanted {path:?}", crate::sketch::words_drawn(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A RECOGNITION REOPENED OFFERS NO CHOICE OF WHAT COMES OUT OF THE MESH, as the released bar left the operation out
/// of a recognition reopened (`recognise_opts`, `cmd.edit`): the mesh of the block recognised by its body clicked and
/// Enter - the bar offered "exact surfaces"; the recognition reopened by a double click on its row - the bar offers no
/// such choice. Red before: the choice stood on the reopened bar too.
#[test]
fn a_recognition_reopened_offers_no_choice_of_what_comes_out() {
    let mut driver = start("recognise-reopened-bar");
    Fixture::MeshOfBlock.build(&mut driver).expect("the mesh of the block");
    let recognise = driver.tool("part", code!("recognise")).expect("the recognition");
    driver.take(&recognise).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the mesh clicked");
    driver.settle().expect("settled");
    let exact = driver.say(key!("cmd-recognise-exact"));
    let offered = |driver: &Driver| crate::sketch::words_drawn(driver).iter().any(|words| words.contains(&exact));
    let new = offered(&driver);
    driver.enter().expect("Enter");
    driver.settle().expect("recognised");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::MeshRecognised)).expect("Enter recognised nothing");
    driver.double_click(crate::row_rect(&driver, made).center()).expect("the row reopens the recognition");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().as_ref() == Some(&recognise);
    let reopened = offered(&driver);
    driver.quit();
    assert!(new && in_hand && !reopened, "offered new {new}, reopened in hand {in_hand}, offered reopened {reopened}");
}

/// The most times the program is let settle while the count of the surfaces of a mesh is waited for: the count is a
/// job started on the tick after it is asked.
pub(crate) const COUNT_WAIT: u32 = 10;

/// THE RECOGNITION COUNTS WHAT IT FINDS ON THE BAR, as the released bar read one count per kind of surface found
/// ("Planes: 6", `recognise_opts`): the mesh of the block taken by the recognition - once the count lands, with no
/// click after it, the bar says its six planes, the plate does not. Red before: the plate counted them, and said
/// "Looking for surfaces..." until the next click, the count landed.
#[test]
fn the_recognition_counts_what_it_finds_on_the_bar() {
    let mut driver = start("recognise-counts-on-bar");
    Fixture::MeshOfBlock.build(&mut driver).expect("the mesh of the block");
    let recognise = driver.tool("part", code!("recognise")).expect("the recognition");
    driver.take(&recognise).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the mesh clicked");
    driver.settle().expect("settled");
    let planes = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("recognise-planes")).with("n", qymcad_phrase::Arg::Count(6)));
    let bar = crate::ToolBar { head: driver.say(key!("f-recognise")) };
    // the surfaces are counted off the window's thread: the bar says "Looking for surfaces..." until they are
    let mut waited = 0;
    while !bar.shows(&driver, &planes) && waited < COUNT_WAIT {
        driver.settle().expect("settled");
        waited += 1;
    }
    let on_bar = bar.shows(&driver, &planes);
    let plate: Vec<String> = driver
        .harness()
        .held(|held| held.derived.says.iter().map(|said| driver.harness().say(&said.phrase)).collect())
        .unwrap_or_default();
    let drawn = crate::sketch::words_drawn(&driver);
    driver.quit();
    assert!(on_bar && !plate.contains(&planes), "{planes:?} on the bar {on_bar}, the plate {plate:?}: {drawn:?}");
}

/// The first buttons of the bar of the Part as the released bar laid them, group by group: "Create" - sketch, datum
/// plane, point and axis; "From sketch" - extrude, revolve, sweep, loft; "Primitives" - box, cylinder, sphere, cone,
/// torus, prism. "Body" holds the rest after them.
const RELEASED_FIRST: [qymcad_phrase::Key; 14] = [
    key!("cmdname-new-sketch"),
    key!("cmdname-datum-plane"),
    key!("cmdname-datum-point"),
    key!("cmdname-datum-axis"),
    key!("cmd-extrude"),
    key!("cmd-revolve"),
    key!("cmd-sweep"),
    key!("cmd-loft"),
    key!("cmdname-box"),
    key!("cmdname-cylinder"),
    key!("cmdname-sphere"),
    key!("cmdname-cone"),
    key!("cmdname-torus"),
    key!("cmdname-prism"),
];

/// THE BAR OF THE PART LAYS ITS GROUPS IN THE RELEASED ORDER: "Create", "From sketch"
/// and "Primitives" stand first on the bar, each button where the released bar laid it, and every other button of the
/// bar ("Body") after them. The lines the bar draws between its groups are not read: the groups hold 4, 4 and 6
/// buttons, so at two lanes every bound of a group is a bound of a row, and the order alone cannot show a group.
#[test]
fn the_bar_of_the_part_lays_its_groups_in_the_released_order() {
    let mut driver = start("part-bar-groups");
    Fixture::Block.build(&mut driver).expect("the block");
    let first: Vec<String> = RELEASED_FIRST.iter().map(|key| driver.say(*key)).collect();
    let laid: Vec<String> = driver.command_buttons().into_iter().map(|button| button.words).collect();
    let crate::BarHolds { missing, .. } = crate::bar_holds(&mut driver, &first);
    driver.quit();
    assert!(missing.is_empty(), "neither the bar nor its More list holds {missing:?}");
    let head: Vec<&String> = laid.iter().take(first.len()).collect();
    assert_eq!(
        head,
        first.iter().collect::<Vec<_>>(),
        "the bar of the Part begins out of the released order: {laid:?}"
    );
}
