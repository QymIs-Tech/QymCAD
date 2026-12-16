//! The tree of the document driven by hand, in real frames: a row renamed in place by F2 and by its menu, over every
//! kind of row and every way a rename is started or ended; rows of an assembly carried and dropped in every zone of a
//! target, one step of the history each and undone by one Ctrl+Z; a carry given up by Esc; the search over the rows;
//! the root called by the word of the catalogue, never renamed.

use qymcad_doc::{AnyId, ComponentKind, ComponentRec, FeatureCode, Id, SketchRec};
use qymcad_harness::{Button, DragPath, Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use crate::params::TEXT_INPUT;
use crate::{row_rect, start, tree_shows, undo_steps};

/// The shown name of `id` in the language of the program, as its row in the tree writes it.
fn name_of(driver: &Driver, id: AnyId) -> String {
    driver.row_words(id).expect("the program runs")
}

/// A click on the row of `id`.
fn click_row(driver: &mut Driver, id: AnyId) {
    let at = row_rect(driver, id).center();
    driver.click(at).expect("the click lands");
}

/// The text of the field of a rename, when one is open: the field of text told by the words of Rename.
fn rename_field(driver: &Driver) -> Option<String> {
    let rename = driver.say(key!("act-rename"));
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == TEXT_INPUT && node.label.as_deref() == Some(rename.as_str()))
        .map(|node| node.value.clone().unwrap_or_default())
        .next()
}

/// The kinds of row a rename is checked on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowKind {
    /// A part of the assembly, its tree seen from the assembly.
    Part,
    /// The node of a sketch, its tree seen from inside the part.
    Sketch,
    /// The node of an extrusion, its tree seen from inside the part.
    Feature,
}

impl RowKind {
    /// The kind whose row a rename elsewhere is started on: a row of the same tree.
    fn other(self) -> RowKind {
        match self {
            RowKind::Part => RowKind::Part,
            RowKind::Sketch => RowKind::Feature,
            RowKind::Feature => RowKind::Sketch,
        }
    }
}

/// The tree a row of `kind` stands in, shown: the assembly's for a part, the first part's for its nodes.
fn stand_for(driver: &mut Driver, kind: RowKind) {
    let inside = driver.harness().read(|read| read.context().active()).expect("the program runs");
    match (kind, inside) {
        (RowKind::Part, Some(_)) => driver.finish_open().expect("the part is left"),
        (RowKind::Sketch | RowKind::Feature, None) => {
            let part = parts(driver)[0];
            driver.open_row(AnyId::Component(part)).expect("the part is stepped into");
        }
        (RowKind::Part, None) | (RowKind::Sketch | RowKind::Feature, Some(_)) => {}
    }
}

/// How a rename is started or ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// F2, a name typed, Enter: one step, the new name.
    F2ThenEnter,
    /// F2, a name typed, Esc: nothing written.
    F2ThenEsc,
    /// F2 pressed again over a field being typed in: what is typed stays.
    F2Again,
    /// F2 on one row given up, then F2 on another: the field opens on the other's name.
    F2Elsewhere,
    /// F2 with nothing selected: no field.
    NothingSelected,
    /// The row's menu, Rename: the field opens on the row's name.
    Menu,
}

/// The record of a row of `kind` in the document of the fixture; for a part, the first part or the second.
fn row_of(driver: &Driver, kind: RowKind, second: Second) -> AnyId {
    if kind == RowKind::Part {
        let all = parts(driver);
        let at = usize::from(second == Second::Yes);
        return AnyId::Component(all[at]);
    }
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let code = if kind == RowKind::Sketch { FeatureCode::Sketch } else { FeatureCode::Prism };
            doc.timeline().in_order().find(|node| node.kind.code() == code).map(|node| AnyId::Node(node.id))
        })
        .flatten()
        .unwrap_or_else(|| panic!("the fixture holds a row of kind {kind:?}"))
}

/// Whether the second record of a kind is wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Second {
    No,
    Yes,
}

#[test]
fn every_kind_of_row_is_renamed_in_place_by_f2_and_by_its_menu() {
    let mut driver = start("tree-rename");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly are built");
    let kinds = [RowKind::Part, RowKind::Sketch, RowKind::Feature];
    let ways = [Way::F2ThenEnter, Way::F2ThenEsc, Way::F2Again, Way::F2Elsewhere, Way::NothingSelected, Way::Menu];
    let mut faults: Vec<String> = Vec::new();
    for (number, kind) in kinds.into_iter().enumerate() {
        for way in ways {
            stand_for(&mut driver, kind);
            let row = row_of(&driver, kind, Second::No);
            let other = row_of(&driver, kind.other(), if kind == RowKind::Part { Second::Yes } else { Second::No });
            let before = name_of(&driver, row);
            let steps_before = undo_steps(&driver);
            let typed = format!("Renamed {number} {way:?}");
            match way {
                Way::F2ThenEnter => {
                    click_row(&mut driver, row);
                    driver.key(egui::Key::F2).expect("F2");
                    if rename_field(&driver).as_deref() != Some(before.as_str()) {
                        faults.push(format!("{kind:?} {way:?}: the field did not open on {before:?}"));
                    }
                    driver.replace_text(&typed).expect("typed");
                    driver.enter().expect("Enter");
                    if name_of(&driver, row) != typed || undo_steps(&driver) != steps_before + 1 {
                        faults.push(format!(
                            "{kind:?} {way:?}: the name is {:?} after {} steps, not {typed:?} after one",
                            name_of(&driver, row),
                            undo_steps(&driver) - steps_before
                        ));
                    }
                    if undo_steps(&driver) > steps_before {
                        driver.undo().expect("Ctrl+Z");
                    }
                    if name_of(&driver, row) != before {
                        faults.push(format!("{kind:?} {way:?}: one Ctrl+Z did not bring {before:?} back"));
                    }
                }
                Way::F2ThenEsc => {
                    click_row(&mut driver, row);
                    driver.key(egui::Key::F2).expect("F2");
                    driver.replace_text(&typed).expect("typed");
                    driver.escape().expect("Esc");
                    if name_of(&driver, row) != before
                        || undo_steps(&driver) != steps_before
                        || rename_field(&driver).is_some()
                    {
                        faults.push(format!("{kind:?} {way:?}: Esc wrote the name or left the field open"));
                    }
                }
                Way::F2Again => {
                    click_row(&mut driver, row);
                    driver.key(egui::Key::F2).expect("F2");
                    driver.replace_text(&typed).expect("typed");
                    driver.key(egui::Key::F2).expect("F2 again");
                    if rename_field(&driver).as_deref() != Some(typed.as_str()) {
                        faults.push(format!("{kind:?} {way:?}: F2 again lost what was typed"));
                    }
                    driver.escape().expect("Esc");
                }
                Way::F2Elsewhere => {
                    click_row(&mut driver, other);
                    driver.key(egui::Key::F2).expect("F2");
                    driver.replace_text(&typed).expect("typed");
                    driver.escape().expect("Esc");
                    click_row(&mut driver, row);
                    driver.key(egui::Key::F2).expect("F2");
                    if rename_field(&driver).as_deref() != Some(before.as_str()) {
                        faults.push(format!("{kind:?} {way:?}: the field did not start afresh on {before:?}"));
                    }
                    driver.escape().expect("Esc");
                }
                Way::NothingSelected => {
                    driver.escape().expect("Esc lets the selection go");
                    driver.key(egui::Key::F2).expect("F2");
                    if rename_field(&driver).is_some() {
                        faults.push(format!("{kind:?} {way:?}: F2 with nothing selected opened a field"));
                    }
                }
                Way::Menu => {
                    let at = row_rect(&driver, row).center();
                    driver.click_with(at, Button::Secondary).expect("the menu of the row");
                    let rename = driver.say(key!("act-rename"));
                    driver.press_words(&rename).expect("the menu holds Rename");
                    if rename_field(&driver).as_deref() != Some(before.as_str()) {
                        faults.push(format!("{kind:?} {way:?}: the menu did not open the field on {before:?}"));
                    }
                    driver.escape().expect("Esc");
                }
            }
            if undo_steps(&driver) != steps_before {
                faults.push(format!(
                    "{kind:?} {way:?}: the history holds {} steps more",
                    undo_steps(&driver) - steps_before
                ));
            }
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "renames in the tree: {faults:#?}");
}

/// The parts of the root, in the order the tree shows them.
fn parts(driver: &Driver) -> Vec<Id<ComponentRec>> {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.components().children(doc.root()).map(|child| child.id).collect()
        })
        .expect("the program runs")
}

/// Where the components stand: each with its parent and its place among its siblings.
fn arrangement(driver: &Driver) -> Vec<String> {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let mut out = Vec::new();
            for component in doc.components().store().iter() {
                let place =
                    component.parent.map(|parent| doc.components().children(parent).position(|c| c.id == component.id));
                out.push(format!("{:?} in {:?} at {:?}", component.id, component.parent, place));
            }
            out.sort();
            out
        })
        .expect("the program runs")
}

/// The members of the subassembly among the parts of the root, when one stands there.
fn gathered(driver: &Driver) -> Option<Vec<Id<ComponentRec>>> {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let group = doc.components().children(doc.root()).find(|child| child.kind == ComponentKind::Assembly)?;
            Some(doc.components().children(group.id).map(|child| child.id).collect())
        })
        .flatten()
}

/// A row carried onto another, at a share of the target's height.
pub(crate) struct Carried {
    pub(crate) from: AnyId,
    pub(crate) to: AnyId,
    pub(crate) share: f32,
}

/// A drop of one row on another at a share of the target's height.
pub(crate) fn carry(driver: &mut Driver, drop: &Carried) -> DragPath {
    let source = row_rect(driver, drop.from).center();
    let target = row_rect(driver, drop.to);
    let at = egui::pos2(target.center().x, target.top() + target.height() * drop.share);
    DragPath { from: source, to: at, button: Button::Primary, steps: None }
}

/// A drop zone checked: where on the target, and what the parts of the root are after it.
struct ZoneCase {
    pub(crate) share: f32,
    name: &'static str,
}

#[test]
fn every_drop_zone_on_a_row_is_one_step_and_one_undo_brings_it_back() {
    let mut driver = start("tree-drop");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("three blocks in an assembly are built");
    let [first, _second, third] = <[Id<ComponentRec>; 3]>::try_from(parts(&driver)).expect("three parts");
    let (first, third) = (AnyId::Component(first), AnyId::Component(third));
    let mut faults: Vec<String> = Vec::new();
    let cases = [
        ZoneCase { share: 0.05, name: "before" },
        ZoneCase { share: 0.5, name: "onto" },
        ZoneCase { share: 0.95, name: "after" },
    ];
    for case in &cases {
        let before = arrangement(&driver);
        let order = parts(&driver);
        let steps_before = undo_steps(&driver);
        let path = carry(&mut driver, &Carried { from: third, to: first, share: case.share });
        driver.drag(&path).expect("the drag lands");
        let after = parts(&driver);
        let holds = match case.name {
            "before" => after.first().map(|id| AnyId::Component(*id)) == Some(third) && after.len() == 3,
            "after" => after.get(1).map(|id| AnyId::Component(*id)) == Some(third) && after.len() == 3,
            _ => after.len() == 2 && gathered(&driver).is_some_and(|inside| inside.len() == 2),
        };
        if !holds {
            faults.push(format!("{}: the parts of the root went from {order:?} to {after:?}", case.name));
        }
        if undo_steps(&driver) != steps_before + 1 {
            faults.push(format!("{}: {} steps, not one", case.name, undo_steps(&driver) - steps_before));
        }
        driver.undo().expect("Ctrl+Z");
        if arrangement(&driver) != before {
            faults.push(format!("{}: one Ctrl+Z did not bring the tree back", case.name));
        }
    }
    // Onto an assembly: the parts gathered into a subassembly first, then the third carried into it.
    let second = AnyId::Component(parts(&driver)[1]);
    let gather = carry(&mut driver, &Carried { from: second, to: first, share: 0.5 });
    driver.drag(&gather).expect("the gathering lands");
    let group = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.components().children(doc.root()).find(|child| child.kind == ComponentKind::Assembly).map(|c| c.id)
        })
        .flatten();
    // Onto itself: nothing. The third part still stands at the root: the tree of an assembly lists its own
    // components, as the released tree did, so a part carried into the subassembly has no row here after.
    let steps_before = undo_steps(&driver);
    let path = carry(&mut driver, &Carried { from: third, to: third, share: 0.5 });
    driver.drag(&path).expect("the drag lands");
    if undo_steps(&driver) != steps_before {
        faults.push("a row dropped on itself left a step".to_owned());
    }
    match group {
        Some(group) => {
            let steps_before = undo_steps(&driver);
            let path = carry(&mut driver, &Carried { from: third, to: AnyId::Component(group), share: 0.5 });
            driver.drag(&path).expect("the drop lands");
            let inside = driver
                .harness()
                .read(|read| read.doc().components().children(group).count())
                .expect("the program runs");
            if inside != 3 || undo_steps(&driver) != steps_before + 1 {
                faults.push(format!(
                    "onto an assembly: {inside} inside after {} steps",
                    undo_steps(&driver) - steps_before
                ));
            }
        }
        None => faults.push("a part dropped onto a part made no subassembly".to_owned()),
    }
    driver.quit();
    assert!(faults.is_empty(), "drops in the tree: {faults:#?}");
}

#[test]
fn a_carry_given_up_by_esc_changes_nothing_and_says_so() {
    let mut driver = start("tree-drop-esc");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("three blocks in an assembly are built");
    let all = parts(&driver);
    let before = arrangement(&driver);
    let steps_before = undo_steps(&driver);
    let path =
        carry(&mut driver, &Carried { from: AnyId::Component(all[2]), to: AnyId::Component(all[0]), share: 0.05 });
    driver.drag_given_up(&path).expect("the drag is given up");
    let cancelled = driver.say(key!("row-carry-given-up"));
    let told = driver.harness().told().iter().any(|told| told.words == cancelled);
    let unchanged = arrangement(&driver) == before && undo_steps(&driver) == steps_before;
    driver.quit();
    assert!(unchanged, "Esc while carrying a row changed the tree");
    assert!(told, "a carry given up is said");
}

/// A query of the search and what it keeps.
struct SearchCase {
    typed: &'static str,
    keeps_parts: usize,
}

#[test]
fn the_search_keeps_the_rows_found_and_the_rows_above_them() {
    let mut driver = start("tree-search");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("three blocks in an assembly are built");
    let all = parts(&driver);
    let first = AnyId::Component(all[0]);
    let typed_name = "Gearbox cover";
    click_row(&mut driver, first);
    driver.key(egui::Key::F2).expect("F2");
    driver.replace_text(typed_name).expect("typed");
    driver.enter().expect("Enter");
    let cases = [
        SearchCase { typed: "   ", keeps_parts: 3 },
        SearchCase { typed: "gearbox", keeps_parts: 1 },
        SearchCase { typed: "GEARBOX", keeps_parts: 1 },
        SearchCase { typed: "zzqqxx", keeps_parts: 0 },
    ];
    let shown = |driver: &Driver, id: Id<ComponentRec>| {
        driver.row_words(AnyId::Component(id)).is_ok_and(|words| tree_shows(driver, &words))
    };
    let mut faults: Vec<String> = Vec::new();
    let search = driver.say(key!("tree-search"));
    for case in &cases {
        let field = driver.place_of(&search).expect("the search field is over the tree");
        driver.click(field).expect("the field takes the keyboard");
        driver.replace_text(case.typed).expect("typed");
        let kept = all.iter().filter(|id| shown(&driver, **id)).count();
        if kept != case.keeps_parts {
            faults.push(format!("{:?}: {kept} parts shown, not {}", case.typed, case.keeps_parts));
        }
        let root = driver.harness().read(|read| read.doc().root()).expect("the program runs");
        if case.keeps_parts > 0 && !shown(&driver, root) {
            faults.push(format!("{:?}: the root above the rows found is hidden", case.typed));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "the search of the tree: {faults:#?}");
}

/// THE SEARCH IS LET GO WHEN THE COMPONENT WORKED IN CHANGES, AND FINDS A ROW OF A PART BY ITS WORDS: three blocks in
/// an assembly, "zzqqxx" typed in the search hides every part; the first stepped into from the view (its row is
/// hidden), the rows of its timeline stand shown, and the words of its last row typed keep that row; back in the
/// assembly, every part stands shown again.
#[test]
fn the_search_is_let_go_when_the_component_worked_in_changes_and_finds_a_row_of_a_part() {
    let mut driver = start("tree-search-context");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("three blocks in an assembly are built");
    let all = parts(&driver);
    let search = driver.say(key!("tree-search"));
    let type_in_search = |driver: &mut Driver, text: &str| {
        let field = driver.place_of(&search).expect("the search field is over the tree");
        driver.click(field).expect("the field takes the keyboard");
        driver.replace_text(text).expect("typed");
    };
    let shown = |driver: &Driver, id: AnyId| driver.row_words(id).is_ok_and(|words| tree_shows(driver, &words));
    let mut faults: Vec<String> = Vec::new();
    type_in_search(&mut driver, "zzqqxx");
    if all.iter().any(|id| shown(&driver, AnyId::Component(*id))) {
        faults.push("GUARD: a part stands shown under a search that finds nothing".to_owned());
    }
    // its row hidden by the search, the first part is stepped into from the view: picked there, then entered from its
    // card
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the first part picked in the view");
    driver.press(key!("props-enter-component")).expect("the first part stepped into");
    let rows: Vec<AnyId> = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.timeline().in_order().filter(|node| node.part == all[0]).map(|node| AnyId::Node(node.id)).collect()
        })
        .expect("the program runs");
    let hidden: Vec<&AnyId> = rows.iter().filter(|row| !shown(&driver, **row)).collect();
    if rows.is_empty() {
        faults.push("GUARD: the part stepped into shows no row of its timeline".to_owned());
    } else if !hidden.is_empty() {
        faults.push(format!("stepped into the part, the search still hides {hidden:?} of {rows:?}"));
    }
    if let Some(last) = rows.last().copied() {
        let words = driver.row_words(last).expect("the words of the last row");
        type_in_search(&mut driver, &words.to_lowercase());
        if !shown(&driver, last) {
            faults.push(format!("the search for {words:?} in the part hides its row"));
        }
    }
    driver.finish_open().expect("back in the assembly");
    let still_hidden: Vec<_> = all.iter().filter(|id| !shown(&driver, AnyId::Component(**id))).collect();
    driver.quit();
    if !still_hidden.is_empty() {
        faults.push(format!("back in the assembly, the search still hides {still_hidden:?}"));
    }
    assert!(faults.is_empty(), "the search and the component worked in: {faults:#?}");
}

#[test]
fn the_root_reads_the_word_of_the_catalogue_and_offers_no_rename() {
    let mut driver = start("tree-root-name");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly are built");
    let mut faults: Vec<String> = Vec::new();
    let word = driver.say(key!("name-assembly"));
    let root = driver.harness().read(|read| read.doc().root()).expect("the program runs");
    if name_of(&driver, AnyId::Component(root)) != word {
        faults.push(format!("the root is called {:?}, not {word:?}", name_of(&driver, AnyId::Component(root))));
    }
    if driver.widget(&word).is_none() {
        faults.push(format!("the bar of the path does not read {word:?}"));
    }
    // Every part selected and F2: the field opens on a part, never on the root.
    driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A");
    driver.key(egui::Key::F2).expect("F2");
    let root = driver.harness().read(|read| read.doc().root()).expect("the program runs");
    if rename_field(&driver).is_some_and(|text| text == name_of(&driver, AnyId::Component(root))) {
        faults.push("F2 opened a field on the root".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "the name of the root: {faults:#?}");
}

/// The top of the highest row of the tree showing `id`; infinite when none shows it.
fn row_top(driver: &Driver, id: AnyId) -> f32 {
    driver.tree_row_of(id).ok().filter(|rect| rect.left() < crate::TREE_RIGHT).map_or(f32::INFINITY, |rect| rect.top())
}

/// A PATTERN OF COMPONENTS HAS ONE ROW, ITS SOURCE AND ITS COPIES UNDER IT, AND A DOUBLE CLICK ON THE ROW REOPENS THE
/// PATTERN: the block picked, the pattern taken and applied as it stands (three along X), the rows of the tree read
/// top to bottom - the pattern, then the source it repeats.
#[test]
fn a_pattern_of_components_has_a_row_over_its_source_and_a_double_click_reopens_it() {
    let mut driver = start("tree-pattern-row");
    Fixture::BlockInAssemblyPicked.build(&mut driver).expect("the block picked");
    let pattern = driver.tool("assembly", qymcad_tool::code!("comp-pattern")).expect("the pattern of components");
    driver.take(&pattern).expect("the pattern taken with the block picked");
    driver.enter().expect("Enter");
    driver.put_down().expect("the pattern put down");
    driver.settle().expect("the program settles");
    let node = driver.last_node(Some(FeatureCode::CompPattern)).expect("the pattern made its node");
    let parts = crate::assembly::parts(&driver);
    let pattern_top = row_top(&driver, node);
    assert!(pattern_top.is_finite(), "the pattern has no row in the tree");
    let source_top = parts.first().map_or(f32::INFINITY, |source| row_top(&driver, AnyId::Component(*source)));
    assert!(pattern_top < source_top, "the source stands under the pattern's row: {source_top} for {pattern_top}");
    driver.open_row(node).expect("the row of the pattern double-clicked");
    driver.settle().expect("the program settles");
    assert_eq!(driver.tool_in_hand(), Some(pattern), "the double click on the pattern's row reopens it");
    driver.quit();
}

/// The sketches the 3D view shows now.
pub(crate) fn sketches_shown(driver: &mut Driver) -> Vec<Id<SketchRec>> {
    driver.view().expect("the view").scene.sketches().iter().map(|shown| shown.sketch).collect()
}

/// The tick box on the line of the row of `id` in the tree, left of its name ([`crate::tick_left_of`]).
fn row_tick(driver: &Driver, id: AnyId) -> Option<qymcad::harness::SeenNode> {
    crate::tick_left_of(driver, row_rect(driver, id))
}

/// The tick of the row of `id` pressed.
pub(crate) fn press_row_tick(driver: &mut Driver, id: AnyId) {
    let tick = row_tick(driver, id).and_then(|node| node.bounds).expect("the row has a tick");
    driver.click(tick.center()).expect("the tick pressed");
    driver.settle().expect("the program comes to rest");
}

/// The sketch of the part, the one the document holds.
fn the_sketch(driver: &Driver) -> Id<SketchRec> {
    let sketch = driver.harness().read(|read| read.doc().sketches().ids().next()).flatten();
    sketch.expect("the part holds a sketch")
}

/// THE TICK OF A SKETCH'S ROW HIDES AND SHOWS IT IN 3D, as the released row did (`tree-sketch-visible-hint`): a sketch
/// no operation is made of stands ticked and drawn; its tick pressed, it is neither, and no step is made; pressed
/// again, it is back. Red before: a sketch's row had no tick.
#[test]
fn the_tick_of_a_sketch_hides_and_shows_it_in_3d() {
    let mut driver = start("tree-sketch-tick");
    Fixture::RectangleSketch.build(&mut driver).expect("a rectangle sketch");
    let sketch = the_sketch(&driver);
    let row = AnyId::Sketch(sketch);
    let steps = undo_steps(&driver);
    let mut faults = Vec::new();
    let first = row_tick(&driver, row).and_then(|node| node.ticked);
    if first != Some(qymcad_settings::Switched::On) || !sketches_shown(&mut driver).contains(&sketch) {
        faults.push(format!("at first: tick {first:?}, shown {:?}", sketches_shown(&mut driver)));
    }
    if first.is_some() {
        // a sketch selected is shown whatever its tick says: the tick alone is read here, nothing selected
        driver.clear_selection().expect("nothing selected");
        press_row_tick(&mut driver, row);
        let ticked = row_tick(&driver, row).and_then(|node| node.ticked);
        if ticked != Some(qymcad_settings::Switched::Off) || sketches_shown(&mut driver).contains(&sketch) {
            faults.push(format!("hidden: tick {ticked:?}, shown {:?}", sketches_shown(&mut driver)));
        }
        press_row_tick(&mut driver, row);
        if !sketches_shown(&mut driver).contains(&sketch) {
            faults.push(format!("shown again: {:?}", sketches_shown(&mut driver)));
        }
    }
    if undo_steps(&driver) != steps {
        faults.push(format!("the ticks made steps: {} -> {}", steps, undo_steps(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE TICK OF A DATUM'S ROW HIDES AND SHOWS IT IN 3D, as a sketch's (`tree-datum-visible-hint`): a datum axis made
/// along an edge of the block stands ticked and drawn; its tick pressed, it is neither, and no step is made; pressed
/// again, it is back. Red before: a datum's row had no tick; the row is found by the numbered name the tree writes
/// ("Axis 1").
#[test]
fn the_tick_of_a_datum_hides_and_shows_it_in_3d() {
    let mut driver = start("tree-datum-tick");
    Fixture::Block.build(&mut driver).expect("the block");
    let datum = driver.tool("part", code!("datum-axis")).expect("the datum axis");
    driver.take(&datum).expect("the datum axis taken");
    driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the top front edge");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("the tool put down");
    driver.calm_frames();
    let axis = driver.harness().read(|read| read.doc().axes().iter().last().map(|axis| axis.id));
    let row = AnyId::Axis(axis.flatten().expect("a datum axis made"));
    let item = qymcad_doc::ItemRef::Record(row);
    let drawn = |driver: &mut Driver| driver.view().expect("the view").scene.datums().iter().any(|d| d.item == item);
    let steps = undo_steps(&driver);
    let mut faults = Vec::new();
    let first = row_tick(&driver, row).and_then(|node| node.ticked);
    if first != Some(qymcad_settings::Switched::On) || !drawn(&mut driver) {
        faults.push(format!("at first: tick {first:?}"));
    }
    if first.is_some() {
        // a datum selected is shown whatever its tick says: the tick alone is read here, nothing selected
        driver.clear_selection().expect("nothing selected");
        press_row_tick(&mut driver, row);
        let ticked = row_tick(&driver, row).and_then(|node| node.ticked);
        if ticked != Some(qymcad_settings::Switched::Off) || drawn(&mut driver) {
            faults.push(format!("hidden: tick {ticked:?}"));
        }
        press_row_tick(&mut driver, row);
        if !drawn(&mut driver) {
            faults.push("shown again: not drawn".to_owned());
        }
    }
    if undo_steps(&driver) != steps {
        faults.push(format!("the ticks made steps: {} -> {}", steps, undo_steps(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SKETCH IS HIDDEN ONCE AN OPERATION IS MADE OF IT, as the Part's setting holds by factory: the block's sketch,
/// extruded, is neither ticked nor drawn; the extrusion reopened, its sketch is drawn while the tool is in hand and
/// hidden again once it is put down; ticked by the person it stands, and the setting turned off shows every such
/// sketch. Red before: the sketch stood drawn after the extrusion.
#[test]
fn a_sketch_is_hidden_once_an_operation_is_made_of_it() {
    let mut driver = start("tree-sketch-used");
    Fixture::Block.build(&mut driver).expect("a block");
    let sketch = the_sketch(&driver);
    let row = AnyId::Sketch(sketch);
    let mut faults = Vec::new();
    let ticked = row_tick(&driver, row).and_then(|node| node.ticked);
    if ticked != Some(qymcad_settings::Switched::Off) || sketches_shown(&mut driver).contains(&sketch) {
        faults.push(format!("after the extrusion: tick {ticked:?}, shown {:?}", sketches_shown(&mut driver)));
    }
    let extrusion = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
    driver.open_row(extrusion).expect("the extrusion reopened");
    if !sketches_shown(&mut driver).contains(&sketch) {
        faults.push(format!("reopened: the sketch is not drawn: {:?}", sketches_shown(&mut driver)));
    }
    driver.escape().expect("Esc");
    driver.put_down().expect("put down");
    if sketches_shown(&mut driver).contains(&sketch) {
        faults.push("put down: the sketch stays drawn".to_owned());
    }
    press_row_tick(&mut driver, row);
    if !sketches_shown(&mut driver).contains(&sketch) {
        faults.push("ticked: the sketch is not drawn".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE SETTING TURNED OFF LEAVES A SKETCH AN OPERATION IS MADE OF DRAWN: "Hide the sketch after the first operation"
/// unticked on the Part's page, the block's sketch stands ticked and drawn.
#[test]
fn with_the_setting_off_a_sketch_an_operation_is_made_of_stays() {
    let mut driver = start("tree-sketch-setting-off");
    Fixture::Block.build(&mut driver).expect("a block");
    let sketch = the_sketch(&driver);
    let words = driver.say(key!("settings-hide-sketch-after-first"));
    driver.settings_page(key!("wb-part")).expect("the page of the part");
    crate::settings_pages::press_at(&mut driver, &words, crate::settings_pages::Side::Settings)
        .expect("the row of the setting pressed");
    driver.close_settings_if_open().expect("the settings closed");
    let ticked = row_tick(&driver, AnyId::Sketch(sketch)).and_then(|node| node.ticked);
    let shown = sketches_shown(&mut driver);
    driver.quit();
    assert!(
        ticked == Some(qymcad_settings::Switched::On) && shown.contains(&sketch),
        "the setting off: tick {ticked:?}, shown {shown:?}"
    );
}

/// The tick of a sketch's row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tick {
    /// On: the sketch shown.
    On,
    /// Pressed off: the sketch hidden.
    Off,
}

/// Whether a sketch's row is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    /// Its row clicked.
    Selected,
    /// Nothing selected.
    Not,
}

/// What the row of the table stands for.
#[derive(Clone, Copy, Debug)]
enum Record {
    /// The rectangle's sketch.
    Sketch,
    /// A datum axis along the top front edge of the block.
    Axis,
}

/// A row of the table: the record, its tick and whether its row is selected.
#[derive(Clone, Copy, Debug)]
struct SketchRow {
    record: Record,
    tick: Tick,
    row: Row,
}

/// A fresh window holding the record of a row.
struct Made {
    driver: Driver,
    id: AnyId,
}

/// The record of `record` made in a fresh window.
fn made(record: Record) -> Made {
    let mut driver = start("tree-selected-shown");
    match record {
        Record::Sketch => {
            Fixture::RectangleSketch.build(&mut driver).expect("a rectangle sketch");
            let sketch = the_sketch(&driver);
            Made { driver, id: AnyId::Sketch(sketch) }
        }
        Record::Axis => {
            Fixture::Block.build(&mut driver).expect("the block");
            let datum = driver.tool("part", code!("datum-axis")).expect("the datum axis");
            driver.take(&datum).expect("the datum axis taken");
            driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the top front edge");
            driver.settle().expect("settled");
            driver.enter().expect("Enter");
            driver.settle().expect("settled");
            driver.put_down().expect("the tool put down");
            let axis = driver.harness().read(|read| read.doc().axes().iter().last().map(|axis| axis.id));
            Made { driver, id: AnyId::Axis(axis.flatten().expect("a datum axis made")) }
        }
    }
}

/// Whether the view draws `id`, a sketch or a datum.
fn drawn_now(driver: &mut Driver, id: AnyId) -> bool {
    let view = driver.view().expect("the view");
    let item = qymcad_doc::ItemRef::Record(id);
    view.scene.sketches().iter().any(|shown| AnyId::Sketch(shown.sketch) == id)
        || view.scene.datums().iter().any(|datum| datum.item == item)
}

/// A SKETCH OR A DATUM SELECTED IN THE TREE IS SHOWN WHATEVER ITS TICK: the rectangle's sketch or a datum axis on the
/// block, its tick on or pressed off, its row clicked or nothing selected - it stands in the view while its tick is on
/// or its row selected; let go, one whose tick is off is hidden again. Reported behaviour: a hidden sketch clicked in
/// the panel was not shown selected in 3D.
#[test]
fn a_sketch_or_a_datum_selected_in_the_tree_is_shown_whatever_its_tick() {
    let mut faults = Vec::new();
    for record in [Record::Sketch, Record::Axis] {
        for (tick, row) in [Tick::On, Tick::Off].into_iter().flat_map(|t| [Row::Not, Row::Selected].map(|r| (t, r))) {
            let case = SketchRow { record, tick, row };
            let Made { mut driver, id } = made(record);
            if tick == Tick::Off {
                driver.clear_selection().expect("nothing selected");
                press_row_tick(&mut driver, id);
            }
            driver.clear_selection().expect("nothing selected");
            if row == Row::Selected {
                driver.click(row_rect(&driver, id).center()).expect("the row clicked");
                driver.settle().expect("settled");
            }
            let shown = drawn_now(&mut driver, id);
            driver.clear_selection().expect("let go");
            driver.settle().expect("settled");
            let after = drawn_now(&mut driver, id);
            driver.quit();
            let ticked = tick == Tick::On;
            if shown != (ticked || row == Row::Selected) || after != ticked {
                let SketchRow { record, tick, row } = case;
                faults.push(format!("{record:?}, tick {tick:?}, row {row:?}: shown {shown}, let go {after}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
