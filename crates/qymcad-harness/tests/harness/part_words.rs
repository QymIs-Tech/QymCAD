//! THE PART'S REFUSALS read against the released program's words: a plane that cuts nothing refused before a split is
//! made, an edge of another part refused at the click, edges that do not close refused for a patch, a sheet that does
//! not close refused for a replacement; the order a trim takes its sheet and its tool in.

use qymcad_harness::Fixture;
use qymcad_math::Point3;
use qymcad_phrase::{Tone, key};
use qymcad_tool::{Aim, Code, code};

use crate::start;

/// The top of the block 40 x 30 x 10 from the origin.
const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// A split by a plane that cuts nothing, and the words the released command refused it in.
struct CutsNothing {
    tool: Code,
    node: qymcad_doc::FeatureCode,
    words: qymcad_phrase::Key,
}

/// A PLANE THAT CUTS NOTHING IS REFUSED BEFORE A SPLIT IS MADE, IN THE WORDS OF THE RELEASED COMMAND, not the
/// kernel's: the top of the block taken as the plane at the offset 0 lies on the body. The released split of a body
/// refused it "This plane does not cut the body - offset it or pick another" (`apply_split_cmd`,
/// `msg-plane-cuts-nothing`), the split of faces "This plane does not divide the faces - offset it or pick another"
/// (`apply_split_face_cmd`, `msg-plane-splits-nothing`); Enter makes no node.
#[test]
fn a_plane_that_cuts_nothing_is_refused_in_the_words_of_the_released_split() {
    let rows = [
        CutsNothing {
            tool: code!("split-body"),
            node: qymcad_doc::FeatureCode::SplitBody,
            words: key!("msg-plane-cuts-nothing"),
        },
        CutsNothing {
            tool: code!("split-face"),
            node: qymcad_doc::FeatureCode::SplitFace,
            words: key!("msg-plane-splits-nothing"),
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("cuts-nothing-{}", row.tool));
        Fixture::Block.build(&mut driver).expect("the block");
        let split = driver.tool("part", row.tool.clone()).expect("the split");
        driver.take(&split).expect("taken");
        driver.click_aim(&Aim::Face(TOP)).expect("the top clicked");
        driver.settle().expect("settled");
        let taken = driver.held_count("plane");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let refused: Vec<String> =
            driver.harness().told().into_iter().filter(|t| t.tone == Tone::Refusal).map(|t| t.words).collect();
        let made = driver.last_node(Some(row.node)).is_ok();
        let words = driver.say(row.words);
        if taken != 1 || made || refused.last() != Some(&words) {
            faults.push(format!(
                "{}: the plane held {taken}, made {made}, refused {refused:?}, released {words:?}",
                row.tool
            ));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN EDGE OF ANOTHER PART IS REFUSED AT THE CLICK IN THE RELEASED WORDS AND NOTHING IS TAKEN: from inside the first of
/// two blocks of an assembly with the parts beside shown ("In context" on), an edge of the second block clicked with the
/// fillet or the chamfer in hand is refused "The edge belongs to another part - step into its context"
/// (`msg-edge-other-part`, the released `apply_edge_cmd`) and the edges stay empty. The released command took the edge
/// and refused it at Apply; every reference of the frame is refused at the click.
#[test]
fn an_edge_of_another_part_is_refused_at_the_click_and_nothing_is_taken() {
    let mut faults = Vec::new();
    for tool in [code!("fillet"), code!("chamfer")] {
        let mut driver = start(&format!("other-part-{tool}"));
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        let first = driver
            .harness()
            .read(|read| {
                let doc = read.doc();
                doc.components().children(doc.root()).find(|c| c.kind == qymcad_doc::ComponentKind::Part).map(|c| c.id)
            })
            .flatten()
            .expect("the first part");
        driver.open_row(qymcad_doc::AnyId::Component(first)).expect("the first part is stepped into");
        let switch = driver.say(key!("wb-in-context"));
        driver.press_words(&switch).expect("the switch In context");
        driver.settle().expect("settled");
        let taken = driver.tool("part", tool.clone()).expect("the tool");
        driver.take(&taken).expect("taken");
        let before = driver.harness().told_count();
        driver.click_aim(&Aim::Edge(Point3 { x: 80.0, y: 0.0, z: 10.0 })).expect("an edge of the second block");
        driver.settle().expect("settled");
        let refused: Vec<String> = driver
            .harness()
            .told_since(before)
            .into_iter()
            .filter(|t| t.tone == Tone::Refusal)
            .map(|t| t.words)
            .collect();
        let words = driver.say(key!("msg-edge-other-part"));
        let edges = driver.held_count("edges");
        if edges != 0 || refused.last() != Some(&words) {
            faults.push(format!("{tool}: {edges} edges held, refused {refused:?}, expected {words:?}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PLANE GIVEN OUTRIGHT IS NOT REOPENED BY A DOUBLE CLICK, AND THE PERSON IS TOLD WHERE IT IS EDITED, as the released
/// `start_feat_cmd_edit` answered a plane set by hand, or one whose face or plane was lost: no command opened, and once the
/// information "The plane is set by hand - edit its coordinates in the panel on the right" (`msg-plane-manual`, tone
/// of information). The plane comes from a file of the released program.
#[test]
fn a_plane_given_outright_is_not_reopened_and_the_person_is_told_where_it_is_edited() {
    let mut driver = start("plane-by-hand");
    Fixture::PlaneByHandInFile.build(&mut driver).expect("the file opened");
    let plane = driver.last_node(Some(qymcad_doc::FeatureCode::Plane)).expect("the plane");
    let before = driver.harness().told_count();
    let _reopened = driver.open_row(plane);
    driver.settle().expect("settled");
    let said: Vec<String> = driver
        .harness()
        .told_since(before)
        .into_iter()
        .map(|told| format!("{:?}: {}", told.tone, told.words))
        .collect();
    let in_hand = driver.tool_in_hand();
    let words = driver.say(key!("msg-plane-manual"));
    driver.quit();
    let told = format!("{:?}: {words}", Tone::Info);
    assert!(
        in_hand.is_none() && said == [told],
        "5.2.89: in hand {in_hand:?}, said {said:?}, released {words:?} as information"
    );
}

/// The refusals said since `from` events of the plate, in words.
fn refused_since(driver: &qymcad_harness::Driver, from: u64) -> Vec<String> {
    driver.harness().words_since_in(from, Tone::Refusal)
}

/// EDGES THAT DO NOT CLOSE ARE REFUSED FOR A PATCH IN THE RELEASED WORDS: two edges of the top of the block meeting at
/// a corner, an L of open ends, Enter refused "The edges do not close: pick edges that run all the way round the
/// opening, or one ring" (`apply_patch_cmd`: `patch_boundary`, `msg-patch-needs-edges`), no patch made.
#[test]
fn edges_that_do_not_close_are_refused_for_a_patch_in_the_released_words() {
    let mut driver = start("patch-open-edges");
    Fixture::Block.build(&mut driver).expect("the block");
    let patch = driver.tool("part", code!("patch")).expect("the patch");
    driver.take(&patch).expect("taken");
    driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the top front edge");
    driver.click_aim(&Aim::Edge(Point3 { x: 40.0, y: 15.0, z: 10.0 })).expect("the top right edge");
    driver.settle().expect("settled");
    let edges = driver.held_count("edges");
    let before = driver.harness().told_count();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let refused = refused_since(&driver, before);
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::Patch)).is_ok();
    let words = driver.say(key!("msg-patch-needs-edges"));
    driver.quit();
    assert!(
        edges == 2 && !made && refused.last() == Some(&words),
        "5.2.90: {edges} edges held, made {made}, refused {refused:?}, released {words:?}"
    );
}

/// A SHEET THAT DOES NOT CLOSE THE FACES IT REPLACES IS REFUSED IN THE RELEASED WORDS: the top of the block taken, the
/// sheet copied off its front clicked as the surface, Enter refused "The surface does not match the opening: N edges
/// are left unpaired..." (`apply_surface_replace_cmd`: `sheet_closes`, `error-surface-does-not-close`), no node made.
#[test]
fn a_sheet_that_does_not_close_the_faces_it_replaces_is_refused_in_the_released_words() {
    let mut driver = start("replace-not-closing");
    Fixture::BlockAndTwoSheets.build(&mut driver).expect("the block and two sheets");
    let replace = driver.tool("part", code!("surface-replace")).expect("the replacement");
    driver.take(&replace).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the top");
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })).expect("the sheet on the front");
    driver.settle().expect("settled");
    let (faces, surface) = (driver.held_count("faces"), driver.held_count("surface"));
    let before = driver.harness().told_count();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let refused = refused_since(&driver, before);
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::SurfaceReplace)).is_ok();
    let released: Vec<String> = (1..=24)
        .map(|n| {
            let phrase = qymcad_phrase::Phrase::new(key!("error-surface-does-not-close"))
                .with("n", qymcad_phrase::Arg::Count(n));
            driver.harness().say(&phrase)
        })
        .collect();
    driver.quit();
    let said = refused.last().is_some_and(|last| released.contains(last));
    assert!(
        faces == 1 && surface == 1 && !made && said,
        "5.2.93: {faces} faces and {surface} surface held, made {made}, refused {refused:?}, released {:?}",
        released.first()
    );
}

/// THE TRIM TAKES A SHEET FIRST, A BODY CLICKED BEFORE IT IS THE TOOL, AND THE SHEET CLICKED AGAIN STARTS AFRESH, as the
/// released trim did (`click_on_body`): the boss's top clicked first, no sheet held, is the tool that cuts; the sheet
/// on the top clicked then is the sheet and the point it keeps; the sheet clicked again lets it go, the tool kept; the
/// sheet clicked once more is taken again and Enter makes the trim.
#[test]
fn the_trim_takes_a_sheet_first_and_a_body_clicked_before_it_is_the_tool() {
    let mut driver = start("trim-order");
    Fixture::BlockSheetAndBoss.build(&mut driver).expect("the block, the sheet and the boss");
    let trim = driver.tool("part", code!("trim")).expect("the trim");
    driver.take(&trim).expect("taken");
    let sheet_at = Aim::Face(Point3 { x: 5.0, y: 5.0, z: 10.0 });
    let mut seen = Vec::new();
    for aim in [Aim::Face(Point3 { x: 20.0, y: 15.0, z: 20.0 }), sheet_at.clone(), sheet_at.clone(), sheet_at] {
        driver.click_aim(&aim).expect("a click");
        driver.settle().expect("settled");
        seen.push((driver.held_count("sheet"), driver.held_count("tool")));
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::Trim)).is_ok();
    let told = refused_since(&driver, 0);
    driver.quit();
    assert!(
        seen == [(0, 1), (1, 1), (0, 1), (1, 1)] && made,
        "5.2.92: (sheet, tool) held after each click {seen:?}, made {made}; refused {told:?}"
    );
}

/// WHAT WAS PICKED IS GONE AFTER CTRL+Z: the pick is let go and the tool says so with what to pick, as the released
/// command cleared its picks and refused "What was picked is gone from the document - <what to pick>"
/// (`apply_feature_cmd`: `gone_inputs`, `cmd-picks-gone`). The top front edge of the block taken by the fillet, Undo
/// of the menu Edit takes the block away (Ctrl+Z stays with the radius field holding the keyboard, as it did in the
/// released box): the edges hold nothing and the words are told. Reported behaviour: the edge stayed held and the
/// draft stood refused by the operation's own check.
#[test]
fn what_was_picked_is_let_go_with_words_when_undo_takes_it_away() {
    let mut driver = start("picks-gone-undo");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the top front edge");
    driver.settle().expect("settled");
    let taken = driver.held_count("edges");
    let before = driver.harness().told_count();
    let steps = crate::undo_steps(&driver);
    let edit = driver.place_of(&driver.say(key!("menu-edit"))).expect("the menu Edit");
    driver.click(edit).expect("the menu Edit opened");
    let undo = driver.say(key!("menu-undo"));
    let item = driver.harness().seen().nodes.iter().rev().find_map(|node| {
        node.label.as_ref().filter(|label| label.contains(&undo)).and(node.bounds).map(|rect| rect.center())
    });
    driver.click(item.expect("the item Undo of the menu")).expect("Undo of the menu");
    driver.settle().expect("settled");
    assert_eq!(crate::undo_steps(&driver), steps - 1, "the menu took no step back");
    let edges = driver.held_count("edges");
    let refused: Vec<String> = driver.harness().words_since_in(before, Tone::Refusal);
    let gone = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("cmd-picks-gone")).with("ask", qymcad_phrase::Arg::Text(String::new())));
    let prefix = gone.trim_end();
    assert!(
        taken == 1 && edges == 0 && refused.last().is_some_and(|words| words.starts_with(prefix)),
        "edges held {taken} then {edges}, refused {refused:?}, released {prefix:?}"
    );
    driver.quit();
}

/// THE PLATE SAYS THE STANDING REFUSAL FIRST, the hint of the command after it, as the released plate laid the gate's
/// standing words first and the tool's after them (`tool_bar`): the split of a body taken, the top of the block
/// clicked - a plane that cuts nothing stands refused - the refusal stands above the hint of the command's row.
/// Reported behaviour: the hint of the row was laid first and the refusal under it.
#[test]
fn the_plate_says_the_standing_refusal_before_the_hint_of_the_command() {
    let mut driver = start("plate-refusal-first");
    Fixture::Block.build(&mut driver).expect("the block");
    let split = driver.tool("part", code!("split-body")).expect("the split");
    driver.take(&split).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the top clicked");
    driver.settle().expect("settled");
    driver.calm_frames();
    let refused = driver.say(key!("msg-plane-cuts-nothing"));
    let hint = driver.say(key!("tb-split-body-hint"));
    let painted = crate::sketch::painted_on_sheet(&mut driver);
    let top = |words: &str| painted.iter().find(|run| run.words.contains(words)).map(|run| run.bottom);
    let refusal_bottom = top(&refused);
    let hint_bottom = top(&hint);
    driver.quit();
    assert!(
        refusal_bottom.is_some_and(|r| hint_bottom.is_some_and(|h| r < h)),
        "the refusal at {refusal_bottom:?}, the hint at {hint_bottom:?}"
    );
}

/// A tool rounding edges, by its code, and the head of its bar.
struct Rounding {
    tool: Code,
    head: qymcad_phrase::Key,
}

/// THE EDGES OF A FACE PICKED FOR A ROUNDING ARE READ AS RECORDED, as the released readout said "All edges of this
/// face - the set follows the part" (`edges_readout`, `expand-described`) where a count is a snapshot of today: the
/// fillet and the chamfer taken, the top of the block clicked - the bar says the set in words. Reported behaviour: the
/// bar said "Edges: 1".
#[test]
fn the_edges_of_a_face_picked_for_a_rounding_are_read_as_recorded() {
    let what = qymcad_phrase::Arg::Phrase(Box::new(qymcad_phrase::Phrase::new(key!("expand-face-edges"))));
    let mut faults = Vec::new();
    let roundings = [
        Rounding { tool: code!("fillet"), head: key!("cmd-fillet") },
        Rounding { tool: code!("chamfer"), head: key!("cmd-chamfer") },
    ];
    for Rounding { tool, head } in roundings {
        let mut driver = start(&format!("edges-of-face-{tool}"));
        Fixture::Block.build(&mut driver).expect("the block");
        let taken = driver.tool("part", tool.clone()).expect("the tool");
        driver.take(&taken).expect("taken");
        driver.click_aim(&Aim::Face(TOP)).expect("the top clicked");
        driver.settle().expect("settled");
        let words =
            driver.harness().say(&qymcad_phrase::Phrase::new(key!("expand-described")).with("what", what.clone()));
        let bar = crate::ToolBar { head: driver.say(head) };
        if !bar.shows(&driver, &words) {
            faults.push(format!("{tool}: the bar does not say {words:?}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Whether a right click on `at` brings up the title of the expansion of what lies there.
fn offers_expansion(driver: &mut qymcad_harness::Driver, at: Point3) -> bool {
    let place = driver.aim(&Aim::Face(at)).expect("on screen");
    driver.click_with(place, qymcad_harness::Button::Secondary).expect("the right button");
    let title = driver.say(key!("expand-title"));
    let offered = !driver.widgets(&title).is_empty();
    driver.escape().expect("the menu closed");
    offered
}

/// THE EXPANSION OF A PICK IS OFFERED ONLY INSIDE A COMMAND OF A PART: the right button on the top of the block offers
/// no expansion with nothing in hand, offers it with the fillet in hand, and offers none on the block of a part in an
/// assembly worked in at its root.
#[test]
fn the_expansion_of_a_pick_is_offered_only_inside_a_command_of_a_part() {
    let mut faults = Vec::new();
    let mut driver = start("expand-offered");
    Fixture::Block.build(&mut driver).expect("the block");
    if offers_expansion(&mut driver, TOP) {
        faults.push("with nothing in hand the right button offers the expansion".to_owned());
    }
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    if !offers_expansion(&mut driver, TOP) {
        faults.push("with the fillet in hand the right button offers no expansion".to_owned());
    }
    driver.quit();
    let mut driver = start("expand-in-assembly");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block in an assembly");
    // the fillet taken where the root lets it be, so the menu is judged by the assembly and not by an empty hand
    if let Ok(fillet) = driver.tool("part", code!("fillet")) {
        let _taken = driver.take(&fillet);
    }
    if offers_expansion(&mut driver, crate::assembly::FIRST_TOP) {
        faults.push("in an assembly the right button offers the expansion".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE EDGE A FILLET HOLDS IS LIT IN THE VIEW: the block, the fillet taken, the top front edge clicked - the window
/// lays over the view lines lit as the selection is, where before the click it laid none, as the released command lit
/// what it had taken. Reported behaviour: an edge taken by the fillet stood unlit, nothing in the view telling it was
/// held.
#[test]
fn the_edge_a_fillet_holds_is_lit_in_the_view() {
    let mut driver = start("fillet-edge-lit");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    let lit = |driver: &mut qymcad_harness::Driver| {
        crate::held_overlays(driver)
            .iter()
            .filter(|item| {
                matches!(item, qymcad_raster::Overlay::Lines { role: qymcad_raster::OverlayRole::Selected, .. })
            })
            .count()
    };
    let before = lit(&mut driver);
    driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the top front edge");
    driver.settle().expect("settled");
    let after = lit(&mut driver);
    driver.quit();
    assert!(before == 0 && after > 0, "lines lit as selected: {before} before the click, {after} after");
}
