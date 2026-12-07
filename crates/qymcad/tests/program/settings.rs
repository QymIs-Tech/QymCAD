//! The settings the program starts with, read as the window shows them: every row of the map of the settings on the
//! page and in the group the map puts it, with its factory value.

use qymcad::harness::Harness;
use qymcad_phrase::{Key, key};
use qymcad_settings::{PageId, SettingValue, Switched, WorkbenchCode};

use crate::hand::{SCREEN, empty_home, frame, start_on};

/// Where the map puts a row, found by its name, and the value a fresh home shows.
struct Placed {
    label: Key,
    page: PageId,
    group: Option<Key>,
    factory: Option<SettingValue>,
}

fn bench(code: &str) -> PageId {
    PageId::Workbench(WorkbenchCode::new(code).expect("a code"))
}

/// A switch shown ticked.
const ON: Option<SettingValue> = Some(SettingValue::Switch(Switched::On));
/// A switch shown not ticked.
const OFF: Option<SettingValue> = Some(SettingValue::Switch(Switched::Off));

/// The rows of the map whose page differs from the released window's, or which are new.
fn the_map() -> Vec<Placed> {
    let snap = Some(key!("settings-group-snap"));
    let display = Some(key!("settings-group-display"));
    let dims = Some(key!("settings-group-dims"));
    vec![
        Placed { label: key!("settings-open-last"), page: PageId::FilesAndWork, group: None, factory: ON },
        Placed { label: key!("settings-autosave"), page: PageId::FilesAndWork, group: None, factory: None },
        Placed { label: key!("settings-undo-cap"), page: PageId::FilesAndWork, group: None, factory: None },
        Placed { label: key!("settings-kernel-threads"), page: PageId::System, group: None, factory: None },
        Placed { label: key!("settings-engine"), page: PageId::System, group: None, factory: None },
        Placed { label: key!("settings-msaa"), page: PageId::System, group: None, factory: None },
        Placed { label: key!("settings-mouse-nav"), page: PageId::MouseAndPick, group: None, factory: None },
        Placed { label: key!("settings-pick-precision"), page: PageId::MouseAndPick, group: None, factory: None },
        Placed { label: key!("settings-again"), page: PageId::Keyboard, group: None, factory: None },
        Placed { label: key!("hotkeys-title"), page: PageId::Keyboard, group: None, factory: None },
        Placed { label: key!("settings-ghost-alpha"), page: PageId::View, group: None, factory: None },
        Placed { label: key!("settings-model-edges"), page: PageId::View, group: None, factory: ON },
        Placed { label: key!("settings-snap-on"), page: bench("sketch"), group: snap, factory: ON },
        Placed { label: key!("settings-grid-step"), page: bench("sketch"), group: snap, factory: None },
        Placed { label: key!("settings-point-numbers"), page: bench("sketch"), group: display, factory: OFF },
        Placed { label: key!("settings-geometry-points"), page: bench("sketch"), group: display, factory: OFF },
        Placed {
            label: key!("settings-keep-constraint-tool"),
            page: bench("sketch"),
            group: Some(key!("settings-group-tools")),
            factory: OFF,
        },
        Placed {
            label: key!("settings-dim-font"),
            page: bench("sketch"),
            group: dims,
            factory: Some(SettingValue::Number(13.0)),
        },
        Placed {
            label: key!("settings-dim-text"),
            page: bench("sketch"),
            group: dims,
            factory: Some(SettingValue::Choice("along-line".to_owned())),
        },
        Placed {
            label: key!("settings-default-extrude"),
            page: bench("part"),
            group: Some(key!("settings-group-values")),
            factory: Some(SettingValue::Number(10.0)),
        },
        Placed {
            label: key!("settings-hide-sketch-after-first"),
            page: bench("part"),
            group: Some(key!("settings-group-sketch-after")),
            factory: ON,
        },
        Placed {
            label: key!("settings-faces-see-through"),
            page: bench("part"),
            // the faces are seen through while a key is held, the selection of the released program widened
            group: Some(key!("settings-group-face-pick")),
            factory: Some(SettingValue::Choice("while-key".to_owned())),
        },
        Placed {
            label: key!("settings-bar-size"),
            page: PageId::Panels,
            group: Some(key!("settings-group-toolbar")),
            factory: None,
        },
    ]
}

/// EVERY ROW OF THE MAP STANDS WHERE THE MAP PUTS IT, ONCE, WITH ITS FACTORY VALUE: on a fresh home, each row the map
/// moves or adds is found by its name exactly once, on its page and in its group, showing its factory value.
#[test]
fn every_row_of_the_map_stands_on_its_page_with_its_factory_value() {
    let home = empty_home();
    let harness = Harness::start(start_on(&home)).expect("the program starts");
    let rows = harness.setting_rows();
    let mut wrong = Vec::new();
    for placed in the_map() {
        let found: Vec<_> = rows.iter().filter(|shown| shown.row.label == placed.label).collect();
        let [shown] = found.as_slice() else {
            wrong.push(format!("{:?}: {} rows", placed.label, found.len()));
            continue;
        };
        if shown.row.place.page != placed.page || shown.row.place.group != placed.group {
            wrong.push(format!("{:?} stands at {:?}", placed.label, shown.row.place));
        }
        if placed.factory.as_ref().is_some_and(|factory| *factory != shown.value) {
            wrong.push(format!("{:?} shows {:?}", placed.label, shown.value));
        }
    }
    harness.quit();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The file the released program writes for a person who changed every setting it has (the stand `bench-old`
/// `settings_file`).
const RELEASED: &str = include_str!("../../../qymcad-settings/tests/released-app.ron");

/// Every key of the released program a person could rebind: its table of keys but the general rows, which it never let
/// be rebound, and the key of "Pick contours" of the part: contours are picked in the view, and the part has no such
/// button or key.
const RELEASED_ACTIONS: [&str; 34] = [
    "assembly.datum-plane",
    "assembly.insert",
    "assembly.new-part",
    "assembly.new-subassembly",
    "assembly.rigid-joint",
    "part.box",
    "part.chamfer",
    "part.cut",
    "part.cylinder",
    "part.datum-plane",
    "part.extrude",
    "part.fillet",
    "part.hole",
    "part.measure",
    "part.mirror",
    "part.revolve",
    "part.shell",
    "part.sketch-pick",
    "sketch.arc",
    "sketch.circle",
    "sketch.construction",
    "sketch.corner-fillet",
    "sketch.dim",
    "sketch.ellipse",
    "sketch.line",
    "sketch.mirror",
    "sketch.point",
    "sketch.polygon",
    "sketch.rect",
    "sketch.select",
    "sketch.slot",
    "sketch.spline",
    "sketch.text",
    "sketch.trim",
];

/// A row of the settings shown with a carried value, found by its name.
struct CarriedRow {
    label: Key,
    page: PageId,
    value: SettingValue,
}

/// THE RELEASED SETTINGS ARE WHAT THE WINDOW SHOWS AFTER THE UPDATE: the released `app.ron` beside a fresh home, the
/// program starts with the panels where the person put them (the tree at the right, the properties hidden), the keys
/// they changed answering in the table of keys (an action spelled otherwise there follows its new spelling), the offset of a contour and the switches of the assembly on their
/// pages with their values, and every key the released program let be rebound is a row of this program's keys.
#[test]
fn the_released_settings_are_what_the_window_shows_after_the_update() {
    let home = empty_home();
    std::fs::write(home.path().join("app.ron"), RELEASED).expect("the released file is written");
    let mut harness = Harness::start(start_on(&home)).expect("the program starts");
    frame(&mut harness, Vec::new());
    let mut wrong = Vec::new();
    match harness.panel_laid("tree") {
        Some(rect) if rect.min.x > SCREEN.width / 2.0 => {}
        laid => wrong.push(format!("the tree stands at {laid:?}, not at the right")),
    }
    if let Some(rect) = harness.panel_laid("props") {
        wrong.push(format!("the hidden properties are drawn at {rect:?}"));
    }
    let reference = harness.key_reference();
    let key_of =
        |action: &str| reference.iter().find(|row| row.action.to_string() == action).map(|row| row.key.clone());
    for action in RELEASED_ACTIONS {
        let now = qymcad_settings::released_action(action).map(|now| now.to_string()).unwrap_or_default();
        if key_of(&now).is_none() {
            wrong.push(format!("the released key `{action}` is no row of the keys"));
        }
    }
    if key_of("part.sketch").as_deref() != Some("Shift+K") {
        wrong.push(format!("the key of a renamed action reads {:?}", key_of("part.sketch")));
    }
    if key_of("part.extrude").as_deref() != Some("W") {
        wrong.push(format!("the extrusion's key reads {:?}", key_of("part.extrude")));
    }
    if key_of("sketch.line").as_deref() != Some("") {
        wrong.push(format!("the line's key reads {:?}", key_of("sketch.line")));
    }
    let carried = [
        CarriedRow { label: key!("settings-default-offset"), page: bench("sketch"), value: SettingValue::Number(8.25) },
        CarriedRow {
            label: key!("settings-show-contours"),
            page: bench("assembly"),
            value: SettingValue::Switch(Switched::Off),
        },
        CarriedRow {
            label: key!("settings-show-joints"),
            page: bench("assembly"),
            value: SettingValue::Switch(Switched::Off),
        },
        CarriedRow {
            label: key!("settings-show-interference"),
            page: bench("assembly"),
            value: SettingValue::Switch(Switched::On),
        },
    ];
    let rows = harness.setting_rows();
    for row in carried {
        let found: Vec<_> = rows.iter().filter(|shown| shown.row.label == row.label).collect();
        match found.as_slice() {
            [shown] if shown.row.place.page == row.page && shown.value == row.value => {}
            found => wrong.push(format!(
                "{:?}: {:?}",
                row.label,
                found.iter().map(|shown| (&shown.row.place, &shown.value)).collect::<Vec<_>>()
            )),
        }
    }
    harness.quit();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
