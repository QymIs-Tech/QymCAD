//! The harness checked: its pure rules over their whole range (the words of a label, the tiers, a blank picture, the
//! home of a check), and the program driven through it - every fixture the contracts name built as a person builds it,
//! the chain of real use, and generated chains of edits. The contracts of every tool run in a binary of their own
//! (`tests/contracts`).

mod asm_bars;
mod asm_copies;
mod asm_edit;
mod asm_gizmo;
mod asm_hand;
mod asm_hold;
mod asm_missed;
mod asm_new;
mod asm_picks;
mod asm_relation_order;
mod asm_rules;
mod asm_slide;
mod asm_states;
mod assembly;
mod bar_lit;
mod chains;
mod clipboard;
mod delete;
mod faults;
mod field_zero;
mod files;
mod fixtures;
mod generator;
mod hand;
mod help_language;
mod helpers;
mod icon_found;
mod library_window;
mod lit_rounding;
mod machining;
mod machining_active;
mod machining_arrows;
mod machining_bar;
mod machining_by_tools;
mod machining_clamps;
mod machining_compare;
mod machining_contour;
mod machining_cutters;
mod machining_drill;
mod machining_engrave;
mod machining_entry;
mod machining_face;
mod machining_flats;
mod machining_gearbox;
mod machining_heavy_mesh;
mod machining_heights;
mod machining_import;
mod machining_into_part;
mod machining_kits;
mod machining_laid;
mod machining_lay;
mod machining_library;
mod machining_library_desk;
mod machining_lying_part;
mod machining_machine;
mod machining_manual;
mod machining_margins;
mod machining_menu;
mod machining_mesh_cuts;
mod machining_op_setup;
mod machining_op_zero;
mod machining_outline;
mod machining_pattern;
mod machining_pick;
mod machining_pocket;
mod machining_program;
mod machining_programs;
mod machining_rates;
mod machining_rest;
mod machining_rows;
mod machining_setup;
mod machining_setup_sheet;
mod machining_sheet;
mod machining_shelf;
mod machining_simulate;
mod machining_sketch;
mod machining_slot;
mod machining_stock;
mod machining_surface;
mod machining_tabs;
mod machining_templates;
mod machining_tools;
mod machining_tree;
mod machining_walls;
mod machining_windows;
mod menu_items;
mod menus;
mod mesh_files;
mod numbers;
mod outside_sketch;
mod params;
mod part_bar;
mod part_bosses;
mod part_chord;
mod part_datums;
mod part_dress;
mod part_extent;
mod part_flip;
mod part_free_form;
mod part_fresh;
mod part_heavy_window;
mod part_import;
mod part_kept;
mod part_mesh_moved;
mod part_mesh_side;
mod part_mesh_split;
mod part_move;
mod part_patterns;
mod part_placed;
mod part_point_arrow;
mod part_profile;
mod part_radius_arrow;
mod part_reach;
mod part_recognise_once;
mod part_refused;
mod part_reopen;
mod part_rule;
mod part_seam;
mod part_seat;
mod part_sets;
mod part_thread;
mod part_three_sides;
mod part_tools;
mod part_view;
mod part_words;
mod pick_in_space;
mod pictures;
mod pieces;
#[expect(dead_code, reason = "the block is shared whole with the probes of the recognition and of the rebuild")]
#[path = "../../../qymcad-meshfit/tests/meshfit/pocketed.rs"]
mod pocketed;
#[expect(dead_code, reason = "the samples are shared whole with the probes of the session, compat and ops")]
#[path = "../../../qymcad-session/tests/common/samples.rs"]
mod private_samples;
mod props;
mod rules;
mod seat_lost;
mod settings_pages;
mod settings_rows;
mod settings_search;
mod sheet_box;
mod sketch;
mod sketch_anywhere;
mod sketch_runs;
mod sketch_spots;
mod smooth_arcs;
mod speed;
mod start_with;
mod switch_hints;
mod system_theme;
mod text_cut;
mod tree;
mod tree_context;
mod tree_delete;
mod tree_released;
mod ui_parity;
mod updates;
mod user_case;
mod view_cube;
mod waits;
mod window_released;
mod windows;

use std::path::Path;

use qymcad_harness::{CheckHome, Driver, Machine};
use qymcad_home::{Folder, Home, ResourceKind};

/// THE PROGRAM STARTED ON A FRESH HOME WHOSE SETTINGS `change` CHANGED, as a person changes them and starts again.
pub(crate) fn start_with_settings(name: &str, change: impl FnOnce(&mut qymcad_settings::Settings)) -> Driver {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), name).expect("a home of the check");
    let written = home.change_settings(|opened| {
        let mut settings = opened.clone();
        change(&mut settings);
        qymcad_settings::SettingsChange {
            field: qymcad_settings::FieldId::Profile,
            value: qymcad_settings::SettingValue::Profile(Box::new(settings)),
        }
    });
    assert_eq!(written.ok(), Some(qymcad_harness::SettingsWritten::Changed), "the settings are written");
    match Driver::start(Machine::of(home)) {
        Ok(driver) => driver,
        Err(error) => panic!("the program starts: {error}"),
    }
}

/// A command of the registry by the code of its workbench and its own.
pub(crate) struct Named {
    /// The code of the workbench.
    pub(crate) bench: &'static str,
    /// The code of the command.
    pub(crate) code: &'static str,
}

/// The circular pattern of components: the command that takes the tool of patterns of components set circular.
pub(crate) const CIRCULAR_PATTERN: Named = Named { bench: "assembly", code: "pattern-circular" };

/// The command `named`, as the registry lists it: what a person presses to take a tool with the preset that command
/// sets (the circular pattern of components of the one tool of patterns).
pub(crate) fn command_seen(driver: &Driver, named: &Named) -> qymcad::harness::CommandSeen {
    driver
        .harness()
        .commands()
        .into_iter()
        .find(|row| row.bench.as_str() == named.bench && row.command.command.as_str() == named.code)
        .unwrap_or_else(|| panic!("the registry holds the command {}:{}", named.bench, named.code))
}

/// The id of the command `named` ([`command_seen`]).
pub(crate) fn command_coded(driver: &Driver, named: &Named) -> qymcad_tool::CommandId {
    command_seen(driver, named).command
}

/// THE HANDLES OF THE TOOL IN HAND as the window lays them for the camera of the view shown: what it draws and what a
/// press hits. `None` with no tool in hand.
pub(crate) fn laid_handles(driver: &mut Driver) -> Option<qymcad_viewport::ToolHandles> {
    let camera = driver.view().ok()?.camera;
    driver.harness().tool_handles(&camera)
}

/// THE OVERLAYS OF THE TOOL IN HAND as the window lays them for the view shown: the picks it holds lit, its inputs,
/// its ghost, its preview and its handles. Empty with no tool in hand.
pub(crate) fn held_overlays(driver: &mut Driver) -> Vec<qymcad_raster::Overlay> {
    let Ok(seen) = driver.view() else { return Vec::new() };
    let Some(handles) = driver.harness().tool_handles(&seen.camera).map(std::sync::Arc::new) else { return Vec::new() };
    driver
        .harness()
        .held(|tool| {
            let lit = qymcad_viewport::HeldLit::of(tool).overlays(&seen.scene, qymcad_math::tol::SAG_MAX);
            let outline = qymcad_viewport::body_previewed(tool).map(|body| qymcad_viewport::preview_outline(body));
            let lit = qymcad_viewport::ToolLit { outline: outline.unwrap_or_default(), held: lit };
            let laid = qymcad_viewport::tool_overlays(tool, &handles, lit).items;
            let unrolled = |mark: &qymcad_raster::Overlay| {
                if let qymcad_raster::Overlay::Kept(list) = mark {
                    list.marks().items.clone()
                } else {
                    vec![mark.clone()]
                }
            };
            laid.iter().flat_map(unrolled).collect()
        })
        .unwrap_or_default()
}

/// The number the per-item field `field` holds for the value `item` of the tool in hand, as it is stored (a share in
/// 0..1, whatever unit its text is shown in).
pub(crate) fn item_number(driver: &Driver, field: &qymcad_tool::FieldKey, item: u32) -> Option<f64> {
    driver.harness().held(|tool| tool.state.item_entry(field, item).and_then(entry_number)).flatten()
}

/// The number the field `field` of the tool in hand holds, typed or offered.
pub(crate) fn number_in_hand(driver: &Driver, field: qymcad_tool::Code) -> Option<f64> {
    let field = qymcad_tool::FieldKey::of(field);
    driver.harness().held(|tool| tool.state.entry(&field).and_then(entry_number)).flatten()
}

/// The number a field holds as a literal, as it is stored; `None` for a formula, words or a field that waits.
pub(crate) fn entry_number(entry: &qymcad_tool::FieldEntry) -> Option<f64> {
    match &entry.input {
        qymcad_tool::FieldInput::Parsed(qymcad_doc::ValueInput::Literal(number)) => Some(*number),
        qymcad_tool::FieldInput::Parsed(qymcad_doc::ValueInput::Formula(_))
        | qymcad_tool::FieldInput::Empty
        | qymcad_tool::FieldInput::Unreadable(_)
        | qymcad_tool::FieldInput::Words => None,
    }
}

/// Where the handle `handle` of the tool in hand stands on the screen, as `handles` lays it: an arrow from its foot to
/// its tip, a ring by its rim.
pub(crate) fn handle_on_screen<'a>(
    handles: &'a qymcad_viewport::ToolHandles,
    handle: &str,
) -> Option<&'a qymcad_pick::HitShape> {
    element_on_screen(handles, handle).map(|element| &element.shape)
}

/// The element of the layout the handle `handle` is laid as.
pub(crate) fn element_on_screen<'a>(
    handles: &'a qymcad_viewport::ToolHandles,
    handle: &str,
) -> Option<&'a qymcad_pick::LayoutElement> {
    use qymcad_pick::HitLayout as _;
    handles.elements().iter().find(|element| handles.handle(element.id).is_some_and(|key| key.as_str() == handle))
}

/// A drag of a sixth of the round of the ring `ring` of the tool in hand (8 of its 48 chords), from the vertex of its
/// rim farthest from every other handle, where the press is likeliest to take that ring, counter-clockwise as seen on
/// the screen about the middle of its rim. `None` with no such ring laid.
pub(crate) fn round_drag(driver: &mut Driver, ring: &str) -> Option<qymcad_harness::DragPath> {
    use qymcad_pick::{HitLayout as _, HitShape};
    let handles = laid_handles(driver)?;
    let own = handle_on_screen(&handles, ring)?;
    let HitShape::Polyline(rim) = own else { return None };
    let others: Vec<&HitShape> =
        handles.elements().iter().map(|element| &element.shape).filter(|shape| *shape != own).collect();
    // the rim closes on its first vertex: the vertices laid are all but the last
    let laid = &rim[..rim.len() - 1];
    let around = laid.len();
    let clear = |at: usize| others.iter().map(|shape| shape.distance(laid[at])).fold(f64::INFINITY, f64::min);
    let start = (0..around).max_by(|a, b| clear(*a).total_cmp(&clear(*b)))?;
    let sum = laid.iter().fold(egui::Vec2::ZERO, |sum, at| sum + qymcad_ui::pos_of(*at).to_vec2());
    let middle = (sum / qymcad_math::single(f64::from(qymcad_value::count32(around)))).to_pos2();
    let from = qymcad_ui::pos_of(laid[start]);
    let ahead = qymcad_ui::pos_of(laid[(start + 8) % around]);
    let behind = qymcad_ui::pos_of(laid[(start + around - 8) % around]);
    // on the screen y runs down: a negative cross product of the ways from the middle is a counter-clockwise turn
    let a = from - middle;
    let b = ahead - middle;
    let to = if a.x * b.y - a.y * b.x < 0.0 { ahead } else { behind };
    Some(qymcad_harness::DragPath { from, to, button: qymcad_harness::Button::Primary, steps: Some(8) })
}

/// Where the part of the arrow `handle` of the tool in hand that is hit stands on the screen, as `handles` lays it:
/// from 16 points past its foot to its tip ([`foot_on_screen`] for the foot itself).
pub(crate) fn arrow_on_screen(
    handles: &qymcad_viewport::ToolHandles,
    handle: &str,
) -> Option<qymcad_pick::ScreenSegment> {
    match handle_on_screen(handles, handle)? {
        qymcad_pick::HitShape::Segment(segment) => Some(*segment),
        qymcad_pick::HitShape::Dot(_)
        | qymcad_pick::HitShape::Polyline(_)
        | qymcad_pick::HitShape::Box(_)
        | qymcad_pick::HitShape::Label(_) => None,
    }
}

/// Where the arrow of the handle `handle` is drawn from on the screen: its foot, the point of the model it stands at
/// (the part of it that is hit starts further along).
pub(crate) fn foot_on_screen(handles: &qymcad_viewport::ToolHandles, handle: &str) -> Option<qymcad_view::ScreenPoint> {
    handles.foot(element_on_screen(handles, handle)?.id)
}

/// Where the tip of the handle `handle` stands on the screen: the point an arrow only clicked answers at, the end of
/// the part of an arrow that drags.
pub(crate) fn tip_on_screen(handles: &qymcad_viewport::ToolHandles, handle: &str) -> Option<qymcad_view::ScreenPoint> {
    match handle_on_screen(handles, handle)? {
        qymcad_pick::HitShape::Dot(tip) => Some(*tip),
        qymcad_pick::HitShape::Segment(segment) => Some(segment.to),
        qymcad_pick::HitShape::Polyline(_) | qymcad_pick::HitShape::Box(_) | qymcad_pick::HitShape::Label(_) => None,
    }
}

/// An arrow of the tool in hand and the caption of the field its box leads with.
pub(crate) struct ArrowBox<'a> {
    /// The handle of the arrow.
    pub(crate) handle: &'a str,
    /// The caption of the field.
    pub(crate) caption: &'a str,
}

/// THE BOX OF THE TOOL IN HAND STANDS BY THE TIP OF ITS ARROW, clear of the arrow: the box of the field after the
/// caption stands within `BY_TIP` points of the tip and off the line from the foot to it. A fault in words otherwise.
pub(crate) fn box_by_arrow(driver: &mut Driver, at: &ArrowBox<'_>) -> Result<(), String> {
    let ArrowBox { handle, caption } = *at;
    let handles = laid_handles(driver).ok_or("no tool in hand")?;
    let arrow = arrow_on_screen(&handles, handle).ok_or_else(|| format!("no arrow {handle} on screen"))?;
    let foot = qymcad_ui::pos_of(arrow.from);
    let tip = qymcad_ui::pos_of(arrow.to);
    // the field of this caption nearest the tip: a box writing the caption twice (an origin and a direction) holds the
    // one by the arrow and another a few rows down
    let field = driver
        .fields_at_geometry(caption)
        .into_iter()
        .filter_map(|node| node.bounds)
        .min_by(|a, b| a.distance_to_pos(tip).total_cmp(&b.distance_to_pos(tip)));
    let field = field.ok_or_else(|| format!("no field after {caption:?} at the geometry"))?;
    // the box runs from its first field down to its button, which stands under the fields at the geometry
    let apply = driver.say(qymcad_phrase::key!("cmd-apply-enter"));
    let button = driver
        .widgets(&apply)
        .into_iter()
        .filter_map(|node| node.bounds)
        .filter(|rect| rect.top() > field.bottom())
        .min_by(|a, b| a.distance_to_pos(field.center()).total_cmp(&b.distance_to_pos(field.center())));
    let from_tip = button.map_or(field, |button| field.union(button)).distance_to_pos(tip);
    let over = (0_u8..=10).any(|step| field.contains(foot.lerp(tip, f32::from(step) / 10.0)));
    if from_tip > BY_TIP || over {
        return Err(format!(
            "the box of the field {field:?} stands {from_tip} points from the tip {tip:?} of the arrow from {foot:?}"
        ));
    }
    Ok(())
}

/// The farthest a box by an arrow stands from the arrow's tip, points: the rings and the arrow it stands clear of reach
/// some 60 about it.
const BY_TIP: f32 = 80.0;

/// A press on the arrow `arrow` two thirds of the way to its tip, carried `points` further along it.
pub(crate) fn along_arrow(arrow: qymcad_pick::ScreenSegment, points: f32) -> qymcad_harness::DragPath {
    let foot = qymcad_ui::pos_of(arrow.from);
    let tip = qymcad_ui::pos_of(arrow.to);
    let from = foot.lerp(tip, 0.66);
    let to = from + (tip - foot).normalized() * points;
    qymcad_harness::DragPath { from, to, button: qymcad_harness::Button::Primary, steps: Some(8) }
}

/// The widest a row of the tree stands from the left of the window, points: the bar of the tools and the tree.
pub(crate) const TREE_RIGHT: f32 = 400.0;

/// WHETHER THE TREE SHOWS `words`: a widget of those words, no field, left of the tree's edge - not where some other
/// panel names the same record (the grounding list of the Assembly names every part).
pub(crate) fn tree_shows(driver: &Driver, words: &str) -> bool {
    driver
        .widgets(words)
        .iter()
        .filter(|node| node.role != qymcad_harness::TEXT_INPUT)
        .any(|node| node.bounds.is_some_and(|rect| rect.left() < TREE_RIGHT))
}

pub(crate) use qymcad_harness::CHECK_BOX;

/// THE ROW OF THE TREE of the record `id` ([`Driver::tree_row_of`]); the check stops when the tree does not show it.
/// The share of the pixels two pictures of one view or window may differ in and be one picture: the released
/// comparison's.
pub(crate) const SAME_SHARE: f64 = 0.002;

/// The picture of the view as it stands, the program come to rest.
pub(crate) fn view_picture(driver: &mut Driver) -> qymcad_raster::Picture {
    driver.settle().expect("the program comes to rest");
    driver.picture(qymcad_harness::CHECK_PICTURE).expect("a picture of the view")
}

/// The block on its setup with a contour applied round the top of its copy.
pub(crate) fn contour_on_the_block(name: &str) -> Driver {
    let mut driver = start(name);
    qymcad_harness::Fixture::ContourOnSetup.build(&mut driver).expect("the block on its setup with a contour");
    driver
}

/// `command` run on the top of the block ([`qymcad_tool::kit::BLOCK`]) and applied.
pub(crate) fn applied_on_top(driver: &mut Driver, command: qymcad_tool::Code) {
    let aim = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top());
    let run = qymcad_harness::RunOn { aim: &aim, command, ends: qymcad_harness::RunEnds::Applied };
    qymcad_harness::run_on(driver, run).expect("the command applied on the top of the block");
}

/// The tool in hand applied by Enter and what it made let go, the program come to rest.
pub(crate) fn entered(driver: &mut Driver) {
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    driver.settle().expect("the program comes to rest");
}

/// "Write the program" of the menu of the row showing `words` pressed, the program come to rest.
pub(crate) fn write_pressed(driver: &mut Driver, words: &str) {
    of_the_row(driver, words, qymcad_phrase::key!("cam-menu-write"));
}

/// The row showing `words` deleted by its menu, the program come to rest.
pub(crate) fn row_deleted(driver: &mut Driver, words: &str) {
    of_the_row(driver, words, qymcad_phrase::key!("props-delete"));
}

/// The entry `entry` of the menu of the row showing `words` pressed, the program come to rest.
pub(crate) fn of_the_row(driver: &mut Driver, words: &str, entry: qymcad_phrase::Key) {
    driver.row_menu(qymcad_harness::RowEntry { words, entry }).expect("the entry of the menu of the row");
}

/// "Write the program" of the menu of the row of the setup standing `place`-th in the plan from 1 pressed: the window
/// "Programs" opens on it, or why not is said.
pub(crate) fn write_the_setup(driver: &mut Driver, place: u32) {
    let words = qymcad_harness::plan_row_words(driver, qymcad_phrase::key!("cam-plan-setup-row"), place);
    write_pressed(driver, &words);
}

/// A file of a resource of the person's: its kind, its name in the folder of that kind and its text.
pub(crate) struct ResourceFile<'a> {
    /// The kind: its folder.
    pub(crate) kind: ResourceKind,
    /// The name of the file.
    pub(crate) name: &'a str,
    /// Its text.
    pub(crate) text: &'a str,
}

/// The files of `kind` in the person's folder of `driver`, by name; none while nothing made the folder.
pub(crate) fn resource_files(driver: &Driver, kind: ResourceKind) -> Vec<String> {
    let folder = Home::under(driver.home().path().to_path_buf()).folder(Folder::Resource(kind));
    qymcad_harness::files_in(&folder)
}

/// The bytes of the file `name` of `kind` in the person's folder; `None` where it is not there.
pub(crate) fn resource_bytes(driver: &Driver, kind: ResourceKind, name: &str) -> Option<Vec<u8>> {
    let folder = Home::under(driver.home().path().to_path_buf()).folder(Folder::Resource(kind));
    std::fs::read(folder.join(name)).ok()
}

/// The comments of a RON text, in order: what a file of the person's keeps whatever the program writes into it.
pub(crate) fn comments(text: &str) -> Vec<&str> {
    qymcad_home::ron_comments(text).into_iter().map(|here| &text[here]).collect()
}

/// How long a check waits for a watcher of the folders of resources, which looks once a second, to see what the check
/// put on the disk: a loaded machine has been measured to starve a thread of its own for seconds.
const WATCHER_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// WHETHER `seen` CAME TO HOLD of the program while a watcher of the folders of resources noticed what a check put on
/// the disk: frames run until it holds, at most [`WATCHER_WAIT`] of the wall clock.
pub(crate) fn seen_after_a_look(driver: &mut Driver, mut seen: impl FnMut(&mut Driver) -> bool) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < WATCHER_WAIT {
        if seen(driver) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        driver.settle().expect("the program comes to rest");
    }
    seen(driver)
}

/// THE FILE `file` PUT IN THE FOLDER OF THE RESOURCES OF ITS KIND of `home`, before the program starts on it: the
/// person's own controller, library, ...
pub(crate) fn put_resource(home: &CheckHome, file: &ResourceFile<'_>) {
    let folder = Home::under(home.path().to_path_buf()).folder(Folder::Resource(file.kind));
    std::fs::create_dir_all(&folder).expect("the folder of the resources");
    std::fs::write(folder.join(file.name), file.text).expect("the resource put in");
}

/// THE SHARE OF THE PIXELS the picture got differs from the one wanted in; all of them where their sizes differ: the
/// one comparison of two pictures the checks make.
pub(crate) fn pictures_apart(pair: qymcad_harness::Against<&qymcad_raster::Picture>) -> f64 {
    let qymcad_harness::Against { want, got } = pair;
    if want.size() != got.size() {
        return 1.0;
    }
    let differ = want.pixels().iter().zip(got.pixels()).filter(|(a, b)| a != b).count();
    let total = want.pixels().len().max(1);
    f64::from(u32::try_from(differ).unwrap_or(u32::MAX)) / f64::from(u32::try_from(total).unwrap_or(u32::MAX))
}

pub(crate) fn row_rect(driver: &Driver, id: qymcad_doc::AnyId) -> egui::Rect {
    driver.tree_row_of(id).unwrap_or_else(|error| panic!("the row of {id:?} is in the tree: {error:?}"))
}

/// Where the bar of tools holds the commands named: on the bar in the order a person reads it, and those standing
/// neither there nor in its "More" list.
pub(crate) struct BarHolds {
    /// The names standing on the bar, in its order.
    pub(crate) laid: Vec<String>,
    /// The names neither the bar nor its "More" list shows.
    pub(crate) missing: Vec<String>,
}

/// WHERE THE BAR OF TOOLS HOLDS `names`: the buttons of the bar in the order a person reads it
/// ([`Driver::command_buttons`]), and each name not on it looked for in the "More" list, the list closed by its button
/// again as the door closes it (Esc with nothing in hand would let the selection go).
pub(crate) fn bar_holds(driver: &mut Driver, names: &[String]) -> BarHolds {
    let laid: Vec<String> =
        driver.command_buttons().into_iter().map(|button| button.words).filter(|words| names.contains(words)).collect();
    let mut missing = Vec::new();
    for name in names.iter().filter(|name| !laid.contains(name)) {
        match driver.more_lists(name).expect("the More list looked into") {
            qymcad_harness::MoreList::Lists(row) => driver.click(row.button).expect("the More list closed"),
            qymcad_harness::MoreList::NoList | qymcad_harness::MoreList::Lacks => missing.push(name.clone()),
        }
    }
    BarHolds { laid, missing }
}

/// Whether a frame of a refused field stands around `field`: a rectangle stroked over its outline, as a refused box is
/// marked.
pub(crate) fn framed(driver: &Driver, field: egui::Rect) -> bool {
    fn found(shape: &egui::Shape, field: egui::Rect) -> bool {
        if let egui::Shape::Vec(shapes) = shape {
            return shapes.iter().any(|inner| found(inner, field));
        }
        // the field's node is as wide as its text; the frame goes round the whole box laid for it
        let egui::Shape::Rect(rect) = shape else { return false };
        // the frame of a refusal is 1.5 points wide, over the 1 point outline a field has of its own
        rect.stroke.width >= 1.5
            && rect.rect.expand(2.0).contains_rect(field)
            && (rect.rect.left() - field.left()).abs() < 8.0
            && rect.rect.height() < field.height() + 10.0
    }
    driver.harness().seen().shapes.iter().any(|clipped| found(&clipped.shape, field))
}

/// HOW THE NAME `name` TYPED IN A NAME ROW STANDS REFUSED, read off the screen: the name row found by the name it
/// shows, the value standing in its row left of it, the words of the refusal - holding the name and more - on a line
/// under the row, within 80 points, starting where the value's box does (within 12, the glyph of their tone first).
/// `None` when it stands so - the name framed, the value not, the words under the row; else what is not so.
pub(crate) fn name_row_lacks(driver: &mut Driver, name: &str) -> Option<String> {
    let inputs = driver.harness().seen().nodes.clone();
    let row = inputs.iter().find(|node| node.value.as_deref() == Some(name)).and_then(|node| node.bounds);
    let row = row.expect("the name row shows the name typed");
    // the value stands in the same row, left of the name
    let value = inputs
        .iter()
        .filter(|node| node.role == qymcad_harness::TEXT_INPUT && node.value.as_deref() != Some(name))
        .filter_map(|node| node.bounds)
        .find(|rect| (rect.center().y - row.center().y).abs() < 4.0 && rect.right() < row.left())
        .expect("the value stands in the row of the name");
    let painted = sketch::painted_on_sheet(driver);
    // the words of the refusal hold the name; the name row paints the name alone
    let words = painted.into_iter().find(|run| {
        run.words.contains(name)
            && run.words.len() > name.len() + 3
            && run.bottom > row.bottom()
            && run.bottom < row.bottom() + 80.0
    });
    let under = words
        .as_ref()
        .is_some_and(|run| run.bottom - run.size > row.bottom() && (run.left - value.left()).abs() < 12.0);
    let name_framed = framed(driver, row);
    let value_framed = framed(driver, value);
    let stands = name_framed && !value_framed && under;
    (!stands).then(|| {
        let said = words.map(|run| run.words);
        format!("the name framed {name_framed}, the value framed {value_framed}, the words {said:?} under the row")
    })
}

/// The steps the history can undo.
pub(crate) fn undo_steps(driver: &Driver) -> usize {
    driver.undo_steps().expect("the program runs")
}

/// The command rows of the bar of the workbench `bench` (its code: "sketch", "part", "assembly"), in the order of
/// the registry.
pub(crate) fn bar_rows(driver: &Driver, bench: &str) -> Vec<qymcad::harness::CommandSeen> {
    let rows = driver.harness().commands().into_iter();
    rows.filter(|row| row.bench.as_str() == bench && row.shelf == qymcad_tool::Shelf::Bar).collect()
}

/// THE WORDS OF THE ITEM OF THE EDIT MENU that takes `way`, named by the step `at` that way (0 the next): "Undo:
/// Boss", as the released menu named the next step; the bare "Undo" when the history holds no such step.
pub(crate) fn step_item(driver: &Driver, way: qymcad::harness::HistoryMove, at: usize) -> String {
    let step = driver.harness().read(|view| {
        let history = view.names();
        let steps = match way {
            qymcad::harness::HistoryMove::Undo => &history.undo,
            qymcad::harness::HistoryMove::Redo => &history.redo,
        };
        steps.get(at).map(|step| step.phrase.clone())
    });
    let named = match way {
        qymcad::harness::HistoryMove::Undo => qymcad_phrase::key!("menu-undo-named"),
        qymcad::harness::HistoryMove::Redo => qymcad_phrase::key!("menu-redo-named"),
    };
    let bare = match way {
        qymcad::harness::HistoryMove::Undo => qymcad_phrase::key!("menu-undo"),
        qymcad::harness::HistoryMove::Redo => qymcad_phrase::key!("menu-redo"),
    };
    match step.flatten() {
        Some(step) => driver
            .harness()
            .say(&qymcad_phrase::Phrase::new(named).with("what", qymcad_phrase::Arg::Phrase(Box::new(step)))),
        None => driver.say(bare),
    }
}

/// The names the document gives its values, as written.
pub(crate) fn value_names(driver: &Driver) -> Vec<String> {
    let names =
        driver.harness().read(|read| read.doc().names().all().map(|named| named.name.as_str().to_owned()).collect());
    names.unwrap_or_default()
}

/// The words of the row of the body numbered `ordinal` by its automatic name.
pub(crate) fn body_words(driver: &Driver, ordinal: i64) -> String {
    driver.harness().say(
        &qymcad_phrase::Phrase::new(qymcad_phrase::key!("name-auto-body"))
            .with("ordinal", qymcad_phrase::Arg::Count(ordinal)),
    )
}

/// The largest body of the part as its display mesh measures it: its volume, mm^3, and its bounds.
pub(crate) fn body_measured(driver: &mut Driver) -> qymcad_tool::BodyOutcome {
    let like = qymcad_tool::Outcome::Body(qymcad_tool::BodyOutcome {
        volume: 0.0,
        faces: None,
        edges: None,
        bounds: qymcad_math::Box3::of_points([qymcad_math::Point3::ORIGIN]),
    });
    match qymcad_harness::measure_like(driver, &like) {
        Some(qymcad_tool::Outcome::Body(body)) => body,
        other => panic!("no body measured: {other:?}"),
    }
}

/// The volume of the largest body of the part, mm^3, from its display mesh.
pub(crate) fn volume(driver: &mut Driver) -> f64 {
    body_measured(driver).volume
}

/// The bodies of the part standing, those no node consumes.
pub(crate) fn bodies_standing(driver: &Driver) -> usize {
    driver
        .harness()
        .read(|read| read.derived().bodies().values().filter(|body| body.consumed_by.is_none()).count())
        .unwrap_or(0)
}

/// A circle of `radius` about `centre` drawn on the sketch open.
pub(crate) fn circle_drawn(driver: &mut Driver, centre: qymcad_math::Point2, radius: f64) {
    let circle = driver.tool("sketch", qymcad_tool::code!("circle")).expect("the circle");
    let rim = qymcad_math::Point2 { x: centre.x + radius, y: centre.y };
    let aims = vec![qymcad_tool::Aim::Sheet(centre), qymcad_tool::Aim::Sheet(rim)];
    driver.use_tool(&qymcad_harness::ToolUse::drawn(circle, aims)).expect("the circle drawn");
}

/// THE PROGRAM STARTED for the check `name` on a fresh home under the build's folder of checks.
pub(crate) fn start(name: &str) -> Driver {
    start_on(name, qymcad_harness::SCREEN)
}

/// The program started as [`start`] does, on a screen of the size `screen`.
pub(crate) fn start_on(name: &str, screen: qymcad::harness::ScreenSize) -> Driver {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), name).expect("a home of the check");
    match Driver::start(Machine { screen, ..Machine::of(home) }) {
        Ok(driver) => driver,
        Err(error) => panic!("the program starts: {error}"),
    }
}

/// The bar of the tool in hand, known by the words of its head.
pub(crate) struct ToolBar {
    /// The words of its head.
    pub(crate) head: String,
}

impl ToolBar {
    /// Whether `words` stand on the bar: the bar of the command shows its head and the words, read by where they stand
    /// ([`Driver::command_bar_shows`]) - the tree beside the view shows the names of the sketches too. A word drawn
    /// with the icon of its slot before it counts.
    pub(crate) fn shows(&self, driver: &Driver, words: &str) -> bool {
        driver.command_bar_shows(&self.head) && driver.command_bar_shows(words)
    }
}

/// The size of the picture and the camera that projects onto it: the window's camera laid on a picture of its view's
/// size, as the picture of the harness lays it.
pub(crate) struct Look {
    pub(crate) size: qymcad_raster::PixelSize,
    pub(crate) camera: qymcad_view::Camera,
}

/// THE COLOUR OF THE PICTURE OF THE VIEW where `at` stands, drawn at `look`; `None` off the picture.
pub(crate) fn colour_at(driver: &mut Driver, look: &Look, at: qymcad_math::Point3) -> Option<qymcad_raster::Rgba8> {
    let screen = look.camera.project(at).screen;
    if screen.x < 0.0 || screen.y < 0.0 {
        return None;
    }
    let column = whole(screen.x);
    let row = whole(screen.y);
    driver.picture(look.size).ok()?.at(qymcad_raster::PixelAt { column, row })
}

pub(crate) fn look(driver: &mut Driver) -> Look {
    let mut camera = driver.view().expect("the view").camera;
    let size =
        qymcad_raster::PixelSize { width: whole(camera.viewport.width()), height: whole(camera.viewport.height()) };
    camera.viewport = qymcad_view::ScreenRect::at(
        qymcad_view::ScreenPoint { x: 0.0, y: 0.0 },
        qymcad_view::ScreenVec { x: f64::from(size.width), y: f64::from(size.height) },
    );
    Look { size, camera }
}

/// The whole number of pixels nearest a length of the screen, at least 1 and at most 10 000.
pub(crate) fn whole(length: f64) -> u32 {
    (1..10_000_u32).find(|n| f64::from(*n) >= length.round()).unwrap_or(10_000)
}

/// The pixels of the window in a square of `half` points each way about `at`.
pub(crate) fn pixels_about(at: egui::Pos2, half: u32) -> Vec<qymcad_raster::PixelAt> {
    let (column, row) = (whole(f64::from(at.x)), whole(f64::from(at.y)));
    (row.saturating_sub(half)..=row + half)
        .flat_map(|r| {
            (column.saturating_sub(half)..=column + half).map(move |c| qymcad_raster::PixelAt { column: c, row: r })
        })
        .collect()
}

/// What the window holds selected: each item as the selection names it.
pub(crate) fn selected(driver: &Driver) -> Vec<qymcad_doc::ItemRef> {
    driver
        .harness()
        .read(|read| read.selection().items().iter().map(|picked| picked.item).collect())
        .unwrap_or_default()
}
