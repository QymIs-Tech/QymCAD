//! The settings contract: every field has one row and every row a field; a reset of a section is its factory record;
//! every field's change answers with its effects; the files survive a restart, a broken file is put aside, a number out
//! of range takes its factory value, and a profile carries the person's settings and never the machine's.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use qymcad_home::UnixSecs;
use qymcad_home::{Home, ResourceId};
use qymcad_phrase::{LanguageChoice, LanguageCode, MessageKey};
use qymcad_settings::hotkeys::{ActionId, Binding, HotkeySettings};
use qymcad_settings::{
    AdapterChoice, AdapterPick, Backend, ChangeRefused, Effect, FieldId, GeneralSettings, IconChoice, LastAsked,
    RowKind, Saved, SectionId, SettingValue, Settings, SettingsChange, SettingsStore, Switched, WorkbenchCode,
    WorkbenchField, WorkbenchRow, WorkbenchValue, own_rows, workbench_row,
};
use qymcad_settings::{BarSet, PanelKey};
use qymcad_settings::{Element, PageId, RowPlace, pages};

#[path = "settings/build_run.rs"]
mod build_run;
#[path = "settings/every_row_kept.rs"]
mod every_row_kept;
#[path = "settings/graphics_choice.rs"]
mod graphics_choice;
#[path = "common/key_of.rs"]
mod key_of;
#[path = "settings/pages.rs"]
mod pages;
#[path = "settings/scale_judge.rs"]
mod scale_judge;
#[path = "common/scratch.rs"]
mod scratch;

use key_of::key_of;
use scratch::scratch;

/// Every own field, by a match with no wildcard: a field added to [`FieldId`] does not compile here until it is
/// listed, and then the row check below asks for its row.
fn own_fields() -> Vec<FieldId> {
    let all = vec![
        FieldId::Language,
        FieldId::HelpLanguage,
        FieldId::HelpOpens,
        FieldId::StartWith,
        FieldId::StartScreen,
        FieldId::ImportAsk,
        FieldId::Autosave,
        FieldId::KernelThreads,
        FieldId::MeshDensity,
        FieldId::UndoCap,
        FieldId::RecentLimit,
        FieldId::LengthDecimals,
        FieldId::AngleDecimals,
        FieldId::Scheme,
        FieldId::UiScale,
        FieldId::Icons,
        FieldId::Projection,
        FieldId::Shading,
        FieldId::ModelEdges,
        FieldId::Viewcube,
        FieldId::GizmoSize,
        FieldId::Mouse,
        FieldId::ZoomAt,
        FieldId::ZoomEditing,
        FieldId::OrbitAbout,
        FieldId::Pick,
        FieldId::Ghost,
        FieldId::FieldOfView,
        FieldId::SnapInference,
        FieldId::GridStep,
        FieldId::TurnStep,
        FieldId::Engine,
        FieldId::Antialiasing,
        FieldId::Adapter,
        FieldId::UpdateEvery,
        FieldId::Places,
        FieldId::BarSize,
        FieldId::BarLines,
        FieldId::BarAlign,
        FieldId::ToolBar,
        FieldId::BarOpacity,
        FieldId::PanelOpacity,
        FieldId::BarCaptions,
        FieldId::BarSets,
        FieldId::Hotkeys,
        FieldId::AddOns,
        FieldId::Profile,
    ];
    for field in &all {
        own(field);
    }
    all
}

/// The guard of the list of the own fields: a field added to the settings fails to compile here until it is listed.
fn own(field: &FieldId) {
    match field {
        FieldId::Language
        | FieldId::HelpLanguage
        | FieldId::HelpOpens
        | FieldId::StartWith
        | FieldId::StartScreen
        | FieldId::ImportAsk
        | FieldId::Autosave
        | FieldId::KernelThreads
        | FieldId::MeshDensity
        | FieldId::UndoCap
        | FieldId::RecentLimit
        | FieldId::LengthDecimals
        | FieldId::AngleDecimals
        | FieldId::Scheme
        | FieldId::UiScale
        | FieldId::Icons
        | FieldId::Projection
        | FieldId::Shading
        | FieldId::ModelEdges
        | FieldId::Viewcube
        | FieldId::GizmoSize
        | FieldId::Mouse
        | FieldId::ZoomAt
        | FieldId::ZoomEditing
        | FieldId::OrbitAbout
        | FieldId::Pick
        | FieldId::Ghost
        | FieldId::FieldOfView
        | FieldId::SnapInference
        | FieldId::GridStep
        | FieldId::TurnStep
        | FieldId::Engine
        | FieldId::Antialiasing
        | FieldId::Adapter
        | FieldId::UpdateEvery
        | FieldId::Places
        | FieldId::BarSize
        | FieldId::BarLines
        | FieldId::BarAlign
        | FieldId::ToolBar
        | FieldId::BarOpacity
        | FieldId::PanelOpacity
        | FieldId::BarCaptions
        | FieldId::BarSets
        | FieldId::Hotkeys
        | FieldId::AddOns
        | FieldId::Profile => {}
        FieldId::AddOnPlaces(_) | FieldId::Workbench { .. } => panic!("not an own field"),
    }
}

#[test]
fn every_field_has_exactly_one_row_and_every_row_a_field() {
    let rows = own_rows();
    let fields: BTreeSet<FieldId> = own_fields().into_iter().collect();
    let declared: Vec<FieldId> = rows.iter().map(|row| row.field.clone()).collect();
    let unique: BTreeSet<FieldId> = declared.iter().cloned().collect();
    assert_eq!(declared.len(), unique.len(), "a field has two rows");
    assert_eq!(unique, fields);
    for row in &rows {
        assert!(SectionId::OWN.contains(&row.section), "{:?}", row.field);
        if let RowKind::Choice(items) = &row.kind {
            assert!(items.len() >= 2, "{:?}", row.field);
        }
    }
    for section in SectionId::OWN {
        assert!(rows.iter().any(|row| row.section == section), "{section:?} has no row");
    }
}

/// A change of one field, and the effects it must answer with.
struct Change {
    field: FieldId,
    value: SettingValue,
    effects: Vec<Effect>,
}

/// One panel moved.
fn places() -> BTreeMap<PanelKey, ron::Value> {
    let mut places = BTreeMap::new();
    places.insert(PanelKey("tree".into()), ron::Value::Unit);
    places
}

/// One add-on switched on, another off.
fn add_ons() -> qymcad_settings::AddOnStates {
    qymcad_settings::AddOnStates::default()
        .with(WorkbenchCode::new("machining").expect("a code"), Switched::On)
        .with(WorkbenchCode::new("nesting").expect("a code"), Switched::Off)
}

/// The part bar reordered.
fn bar_sets() -> BTreeMap<WorkbenchCode, BarSet> {
    let mut sets = BTreeMap::new();
    sets.insert(WorkbenchCode::new("part").unwrap(), BarSet { order: vec!["extrude".into()], in_more: vec![] });
    sets
}

fn changes() -> Vec<Change> {
    let number = SettingValue::Number;
    let choice = |code: &str| SettingValue::Choice(code.to_owned());
    let tag = LanguageCode::parse("ru").unwrap();
    let action = ActionId::parse("part.extrude").unwrap();
    let mut keys = HotkeySettings::default();
    let rows = vec![qymcad_settings::hotkeys::HotkeyRow {
        action: action.clone(),
        factory: Binding::parse("E").unwrap(),
        what: MessageKey::Builtin(qymcad_phrase::key!("hotkey-part-e")),
        rebind: qymcad_settings::hotkeys::Rebind::Free,
    }];
    let request = qymcad_settings::hotkeys::BindRequest { action, binding: Binding::parse("J").unwrap() };
    let _ = keys.bind(&rows, qymcad_home::Platform::Linux, request);
    vec![
        Change {
            field: FieldId::Language,
            value: SettingValue::Language(LanguageChoice::Chosen(tag.clone())),
            effects: vec![Effect::Language],
        },
        Change {
            field: FieldId::HelpLanguage,
            value: SettingValue::HelpLanguage(qymcad_settings::HelpLanguageChoice::Chosen(tag)),
            effects: vec![Effect::HelpLanguage],
        },
        Change { field: FieldId::HelpOpens, value: choice("on-site"), effects: vec![] },
        Change { field: FieldId::StartWith, value: SettingValue::Switch(Switched::Off), effects: vec![] },
        Change { field: FieldId::StartScreen, value: SettingValue::Switch(Switched::Off), effects: vec![] },
        Change { field: FieldId::ImportAsk, value: SettingValue::Switch(Switched::On), effects: vec![] },
        Change { field: FieldId::Autosave, value: number(0.0), effects: vec![Effect::Autosave] },
        Change { field: FieldId::KernelThreads, value: number(4.0), effects: vec![Effect::KernelThreads] },
        Change { field: FieldId::MeshDensity, value: choice("fine"), effects: vec![Effect::MeshDensity] },
        Change { field: FieldId::UndoCap, value: number(200.0), effects: vec![Effect::UndoCap] },
        Change { field: FieldId::RecentLimit, value: number(3.0), effects: vec![Effect::Recent] },
        Change { field: FieldId::LengthDecimals, value: number(3.0), effects: vec![Effect::Numbers] },
        Change { field: FieldId::AngleDecimals, value: number(1.0), effects: vec![Effect::Numbers] },
        Change {
            field: FieldId::Scheme,
            value: SettingValue::Resource(ResourceId::new("light").unwrap()),
            effects: vec![Effect::Theme],
        },
        Change { field: FieldId::UiScale, value: number(1.5), effects: vec![Effect::UiScale] },
        Change {
            field: FieldId::Icons,
            value: SettingValue::Icons(IconChoice {
                active: vec![ResourceId::new("flat").unwrap()],
                ..IconChoice::default()
            }),
            effects: vec![Effect::IconThemes],
        },
        Change { field: FieldId::Projection, value: choice("perspective"), effects: vec![Effect::RenderCache] },
        Change { field: FieldId::Shading, value: choice("flat"), effects: vec![Effect::RenderCache] },
        Change {
            field: FieldId::ModelEdges,
            value: SettingValue::Switch(Switched::Off),
            effects: vec![Effect::RenderCache],
        },
        Change { field: FieldId::Viewcube, value: choice("large"), effects: vec![] },
        Change { field: FieldId::GizmoSize, value: choice("large"), effects: vec![] },
        Change { field: FieldId::Mouse, value: choice("blender"), effects: vec![] },
        Change { field: FieldId::ZoomAt, value: choice("view-centre"), effects: vec![] },
        Change { field: FieldId::ZoomEditing, value: choice("as-usual"), effects: vec![] },
        Change { field: FieldId::OrbitAbout, value: choice("pointer"), effects: vec![] },
        Change { field: FieldId::Pick, value: choice("coarse"), effects: vec![] },
        Change { field: FieldId::Ghost, value: number(200.0), effects: vec![Effect::RenderCache] },
        Change { field: FieldId::FieldOfView, value: number(60.0), effects: vec![Effect::RenderCache] },
        Change { field: FieldId::SnapInference, value: SettingValue::Switch(Switched::Off), effects: vec![] },
        Change { field: FieldId::GridStep, value: number(2.5), effects: vec![] },
        Change { field: FieldId::TurnStep, value: number(5.0), effects: vec![] },
        Change { field: FieldId::Engine, value: choice("processor"), effects: vec![Effect::Restart] },
        Change { field: FieldId::Antialiasing, value: choice("eight"), effects: vec![Effect::Restart] },
        Change {
            field: FieldId::Adapter,
            value: SettingValue::Adapter(AdapterChoice::Named(AdapterPick {
                name: "Card".into(),
                backend: Backend::Vulkan,
            })),
            effects: vec![Effect::Restart],
        },
        Change { field: FieldId::UpdateEvery, value: choice("never"), effects: vec![] },
        Change { field: FieldId::Places, value: SettingValue::Places(places()), effects: vec![Effect::Layout] },
        Change { field: FieldId::BarSize, value: number(40.0), effects: vec![Effect::Layout] },
        Change { field: FieldId::BarLines, value: choice("one"), effects: vec![Effect::Layout] },
        Change { field: FieldId::BarAlign, value: choice("end"), effects: vec![Effect::Layout] },
        Change { field: FieldId::ToolBar, value: choice("in-box"), effects: vec![Effect::Layout] },
        Change { field: FieldId::BarOpacity, value: number(50.0), effects: vec![Effect::Layout] },
        Change { field: FieldId::PanelOpacity, value: number(70.0), effects: vec![Effect::Layout] },
        Change {
            field: FieldId::BarCaptions,
            value: SettingValue::Switch(Switched::On),
            effects: vec![Effect::Layout],
        },
        Change { field: FieldId::BarSets, value: SettingValue::BarSets(bar_sets()), effects: vec![Effect::Layout] },
        Change { field: FieldId::AddOns, value: SettingValue::AddOns(add_ons()), effects: vec![Effect::AddOns] },
        Change { field: FieldId::Hotkeys, value: SettingValue::Hotkeys(keys), effects: vec![Effect::Hotkeys] },
    ]
}

#[test]
fn every_change_of_a_field_answers_with_its_effects_and_survives_a_restart() {
    let root = scratch("effects");
    let changes = changes();
    let covered: BTreeSet<FieldId> = changes.iter().map(|change| change.field.clone()).collect();
    let mut fields: BTreeSet<FieldId> = own_fields().into_iter().collect();
    fields.remove(&FieldId::Profile);
    assert_eq!(covered, fields, "every field but the profile is changed once");

    let mut store = SettingsStore::open(Home::under(root.clone())).store;
    for change in changes {
        let applied = store
            .apply(SettingsChange { field: change.field.clone(), value: change.value.clone() })
            .unwrap_or_else(|refused| panic!("{:?} refused: {refused:?}", change.field));
        assert_eq!(applied.effects, change.effects, "{:?}", change.field);
        assert_eq!(applied.saved, Saved::Written, "{:?}", change.field);
        assert_eq!(store.value(&change.field), change.value, "{:?} reads back otherwise", change.field);
        let again = store.apply(SettingsChange { field: change.field.clone(), value: change.value }).unwrap();
        assert!(again.effects.is_empty() && again.saved == Saved::Unchanged, "{:?} changed twice", change.field);
    }
    let reopened = SettingsStore::open(Home::under(root));
    assert!(reopened.notes.is_empty(), "{:?}", reopened.notes);
    assert_eq!(reopened.store.settings(), store.settings());
    assert_eq!(reopened.store.machine(), store.machine());
}

/// A RESET OF A PAGE PUTS BACK ITS ROWS AND NO OTHER: every own field changed and the part's length set, then page
/// after page reset in the order of the list. After each, every row of the pages reset so far reads its factory value
/// and every row of the pages still to come keeps the value it was changed to. The update check takes the time of the
/// last check with it; the buttons of the bars are put back per workbench by their own button, so they stay.
#[test]
fn a_reset_of_a_page_puts_back_its_rows_and_touches_no_other() {
    let root = scratch("reset");
    let mut store = SettingsStore::open(Home::under(root.clone())).store;
    let factory = SettingsStore::open(Home::under(scratch("reset-factory"))).store;
    store.register(vec![workbench_row(extrude_row(SettingValue::Number(10.0))).unwrap()]);
    let length = FieldId::Workbench { bench: WorkbenchCode::new("part").unwrap(), name: "extrude-height".into() };
    store.apply(SettingsChange { field: length.clone(), value: SettingValue::Number(25.0) }).unwrap();
    for change in changes() {
        store.apply(SettingsChange { field: change.field, value: change.value }).unwrap();
    }
    store.remember(|machine| machine.update_last_asked = LastAsked::At(UnixSecs(10)));
    let changed: BTreeMap<FieldId, SettingValue> =
        store.rows().iter().map(|row| (row.field.clone(), store.value(&row.field))).collect();
    let kept = |field: &FieldId| matches!(field, FieldId::Profile | FieldId::BarSets);
    let factory_of = |field: &FieldId| {
        if *field == length { SettingValue::Number(10.0) } else { factory.value(field) }
    };
    let pages = pages(store.rows());
    assert!(pages.contains(&PageId::Workbench(WorkbenchCode::new("part").unwrap())), "{pages:?}");
    let mut failures = Vec::new();
    for (at, page) in pages.iter().enumerate() {
        let applied = store.reset_page(page);
        for row in store.rows().iter().filter(|row| !kept(&row.field)) {
            let done = pages[..=at].contains(&row.place.page);
            let want = if done { factory_of(&row.field) } else { changed[&row.field].clone() };
            if store.value(&row.field) != want {
                failures.push(format!("after {page:?}: {:?} reads {:?}", row.field, store.value(&row.field)));
            }
        }
        if *page == PageId::General && !applied.effects.contains(&Effect::Language) {
            failures.push(format!("the reset of {page:?} did not say the language changed"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(store.machine().update_last_asked, LastAsked::Never, "the last check stayed behind the reset");
    assert_eq!(store.machine().adapter, AdapterChoice::Automatic);
    assert_eq!(store.value(&FieldId::BarSets), changed[&FieldId::BarSets], "the reset of a page took the buttons");
}

#[test]
fn a_refused_value_changes_nothing_and_says_why() {
    let root = scratch("refused");
    let mut store = SettingsStore::open(Home::under(root.clone())).store;
    let table = [
        SettingsChange { field: FieldId::UndoCap, value: SettingValue::Number(0.0) },
        SettingsChange { field: FieldId::UndoCap, value: SettingValue::Number(2.5) },
        SettingsChange { field: FieldId::UiScale, value: SettingValue::Number(f64::NAN) },
        SettingsChange { field: FieldId::Projection, value: SettingValue::Choice("fisheye".into()) },
        SettingsChange { field: FieldId::Projection, value: SettingValue::Number(1.0) },
        SettingsChange { field: FieldId::GridStep, value: SettingValue::Number(0.0) },
        SettingsChange { field: FieldId::TurnStep, value: SettingValue::Number(180.0) },
        SettingsChange { field: FieldId::SnapInference, value: SettingValue::Number(1.0) },
    ];
    for change in table {
        let refused = store.apply(change).expect_err("taken");
        assert!(matches!(
            refused,
            ChangeRefused::Limit { .. } | ChangeRefused::UnknownChoice { .. } | ChangeRefused::WrongKind
        ));
    }
    let unknown = WorkbenchField { bench: WorkbenchCode::new("part").unwrap(), name: "extrude-depth".into() };
    let field = FieldId::Workbench { bench: unknown.bench, name: unknown.name };
    assert_eq!(store.apply(SettingsChange { field, value: SettingValue::Number(1.0) }), Err(ChangeRefused::NoSuchRow));
    assert_eq!(store.settings(), &Settings::default());
    assert!(!store.file().exists(), "a refused change wrote the file");
}

#[test]
fn a_broken_file_is_put_aside_and_a_number_out_of_range_takes_its_factory_value() {
    let root = scratch("broken");
    let home = Home::under(root.clone());
    fs::write(home.settings_file(), "(general: (undo_cap: 9000, autosave: 60), viewport: (projection: perspective))")
        .unwrap();
    let opened = SettingsStore::open(home.clone());
    assert_eq!(opened.store.settings().general.undo_cap, GeneralSettings::default().undo_cap);
    assert_eq!(u32::from(opened.store.settings().general.autosave), 60, "a field in range is kept");
    assert_eq!(opened.store.settings().viewport.projection, qymcad_settings::Projection::Perspective);
    let keys: Vec<&str> = opened.notes.iter().map(|note| key_of(note).as_str()).collect();
    assert_eq!(keys, vec!["settings-value-reset"]);

    fs::write(home.settings_file(), "(general: (undo_cap: ").unwrap();
    let opened = SettingsStore::open(home.clone());
    assert_eq!(opened.store.settings(), &Settings::default());
    assert_eq!(key_of(&opened.notes[0]).as_str(), "settings-file-put-aside");
    assert!(home.settings_file().with_extension("ron.broken").exists(), "the broken file is gone");
}

#[test]
fn a_profile_carries_the_persons_settings_and_never_the_machines() {
    let root = scratch("profile");
    let mut store = SettingsStore::open(Home::under(root.join("one"))).store;
    let ru = LanguageChoice::Chosen(LanguageCode::parse("ru").unwrap());
    store.apply(SettingsChange { field: FieldId::Language, value: SettingValue::Language(ru.clone()) }).unwrap();
    store.apply(SettingsChange { field: FieldId::UndoCap, value: SettingValue::Number(120.0) }).unwrap();
    store
        .apply(SettingsChange {
            field: FieldId::Adapter,
            value: SettingValue::Adapter(AdapterChoice::Named(AdapterPick { name: "A".into(), backend: Backend::Gl })),
        })
        .unwrap();
    let profile = root.join("profile.ron");
    store.export_profile(&profile).unwrap();

    let mut other = SettingsStore::open(Home::under(root.join("two"))).store;
    let applied = other.import_profile(&profile).unwrap();
    assert_eq!(other.settings(), store.settings());
    assert_eq!(other.machine().adapter, AdapterChoice::Automatic, "the profile brought the machine's adapter");
    assert!(applied.effects.contains(&Effect::Language) && applied.effects.contains(&Effect::UndoCap));

    fs::write(&profile, "not a record").unwrap();
    let before = other.settings().clone();
    let refusal = other.import_profile(&profile).unwrap_err();
    assert_eq!(key_of(&refusal.phrase).as_str(), "settings-profile-broken");
    assert_eq!(other.settings(), &before, "a broken profile changed the settings");
}

/// The range of a length row a workbench declares: from 0.1 to 5000 mm by half millimetres, as a tool default of a
/// length is taken.
fn length_range() -> qymcad_settings::RowRange {
    let RowKind::Number(range) = own_rows().into_iter().find(|row| row.field == FieldId::GridStep).unwrap().kind else {
        panic!("the grid step is a number row")
    };
    let spec = qymcad_value::ValueSpec { range: qymcad_value::Range::new(0.1..=5000.0).unwrap(), ..range.spec };
    qymcad_settings::RowRange { spec, step: 0.5, special: None, unit: None }
}

/// The row of the extrusion's length a part workbench would declare, with `factory`.
fn extrude_row(factory: SettingValue) -> WorkbenchRow {
    WorkbenchRow {
        field: WorkbenchField { bench: WorkbenchCode::new("part").unwrap(), name: "extrude-height".into() },
        place: RowPlace::on(PageId::Workbench(WorkbenchCode::new("part").unwrap())),
        label: qymcad_phrase::key!("settings-default-extrude"),
        hint: None,
        kind: RowKind::Number(length_range()),
        element: Element::OfKind,
        factory,
    }
}

#[test]
fn a_workbench_field_is_judged_by_its_registered_row_and_read_back_by_the_workbench() {
    let root = scratch("workbench");
    let mut store = SettingsStore::open(Home::under(root)).store;
    let part = WorkbenchCode::new("part").unwrap();
    let row = workbench_row(extrude_row(SettingValue::Number(10.0))).unwrap();
    let notes = store.register(vec![row]);
    assert!(notes.is_empty(), "{notes:?}");
    let id = FieldId::Workbench { bench: part.clone(), name: "extrude-height".into() };
    let applied = store.apply(SettingsChange { field: id.clone(), value: SettingValue::Number(25.0) }).unwrap();
    assert_eq!(applied.effects, vec![Effect::Workbench(part.clone())]);
    assert_eq!(store.value(&id), SettingValue::Number(25.0));

    let read = store.workbench_values().into_iter().find(|held| held.field.name == "extrude-height");
    assert_eq!(read.map(|held| held.value), Some(SettingValue::Number(25.0)), "the workbench reads the value set");
    assert!(store.apply(SettingsChange { field: id, value: SettingValue::Number(0.0) }).is_err());
}

#[test]
fn a_tool_default_reads_its_factory_value_until_set_and_again_after_a_reset_and_out_of_range() {
    let root = scratch("tool-default");
    let home = Home::under(root);
    let part = WorkbenchCode::new("part").unwrap();
    let field = WorkbenchField { bench: part.clone(), name: "extrude-height".into() };
    let id = FieldId::Workbench { bench: part.clone(), name: field.name.clone() };
    let number = |n: f64| vec![WorkbenchValue { field: field.clone(), value: SettingValue::Number(n) }];
    let mut store = SettingsStore::open(home.clone()).store;
    assert!(store.workbench_values().is_empty(), "no row, no number");
    store.register(vec![workbench_row(extrude_row(SettingValue::Number(10.0))).unwrap()]);
    assert_eq!(store.value(&id), SettingValue::Number(10.0), "a fresh install reads the factory value");
    assert_eq!(store.workbench_values(), number(10.0));
    for typed in [0.1, 2.5, 10.0, 4999.5, 5000.0] {
        store.apply(SettingsChange { field: id.clone(), value: SettingValue::Number(typed) }).unwrap();
        assert_eq!(store.workbench_values(), number(typed), "set to {typed}");
    }
    store.reset_page(&PageId::Workbench(part.clone()));
    assert_eq!(store.workbench_values(), number(10.0), "a reset brings the factory value back");

    for stored in ["90000.0", "0.0", "-2.0", "true", "\"ten\"", "[1.0]"] {
        let text = format!("(workbenches: {{\"part\": {{\"extrude-height\": {stored}}}}})");
        fs::write(home.settings_file(), text).unwrap();
        let mut reopened = SettingsStore::open(home.clone()).store;
        let notes = reopened.register(vec![workbench_row(extrude_row(SettingValue::Number(10.0))).unwrap()]);
        assert_eq!(notes.len(), 1, "{stored}: the value the row refuses is said");
        assert_eq!(reopened.workbench_values(), number(10.0), "{stored}: a value the row refuses reads the factory");
        assert_eq!(reopened.value(&id), SettingValue::Number(10.0), "{stored}: the window shows the factory value");
    }
}

/// A SWITCH OF A WORKBENCH IS READ AS IT STANDS, beside its numbers: the workbench reads its factory value, the value
/// set and the factory value again after a reset, as it reads a number.
#[test]
fn a_workbench_switch_is_read_beside_its_numbers() {
    let mut store = SettingsStore::open(Home::under(scratch("workbench-switch"))).store;
    let part = WorkbenchCode::new("part").unwrap();
    let field = WorkbenchField { bench: part.clone(), name: "hide-sketch-after-first".into() };
    let switch = WorkbenchRow {
        field: field.clone(),
        kind: RowKind::Switch,
        element: Element::OfKind,
        factory: SettingValue::Switch(Switched::On),
        ..extrude_row(SettingValue::Number(10.0))
    };
    store.register(vec![
        workbench_row(extrude_row(SettingValue::Number(10.0))).unwrap(),
        workbench_row(switch).unwrap(),
    ]);
    let on = Some(SettingValue::Switch(Switched::On));
    assert_eq!(store_switch(&store, &field), on, "a fresh install reads the factory value");
    let id = FieldId::Workbench { bench: part.clone(), name: field.name.clone() };
    store.apply(SettingsChange { field: id, value: SettingValue::Switch(Switched::Off) }).unwrap();
    assert_eq!(store_switch(&store, &field), Some(SettingValue::Switch(Switched::Off)), "the value set is read");
    store.reset_page(&PageId::Workbench(part));
    assert_eq!(store_switch(&store, &field), on, "a reset reads the factory value");
}

/// The value the store holds for the workbench's field `field`, as the workbenches read it.
fn store_switch(store: &SettingsStore, field: &WorkbenchField) -> Option<SettingValue> {
    store.workbench_values().into_iter().find(|held| held.field == *field).map(|held| held.value)
}

/// A row kind, a factory value offered for it, and whether the row takes it.
struct FactoryRow {
    kind: RowKind,
    factory: SettingValue,
    taken: Taken,
}

/// Whether a row takes its factory value.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Taken {
    Yes,
    No,
}

#[test]
fn every_kind_of_workbench_row_takes_as_its_factory_exactly_the_values_a_change_of_its_field_takes() {
    let choice = RowKind::Choice(qymcad_settings::items_of::<qymcad_settings::Projection>());
    let number = RowKind::Number(length_range());
    let rows = vec![
        FactoryRow { kind: number.clone(), factory: SettingValue::Number(10.0), taken: Taken::Yes },
        FactoryRow { kind: number.clone(), factory: SettingValue::Number(0.1), taken: Taken::Yes },
        FactoryRow { kind: number.clone(), factory: SettingValue::Number(5000.0), taken: Taken::Yes },
        FactoryRow { kind: number.clone(), factory: SettingValue::Number(0.0), taken: Taken::No },
        FactoryRow { kind: number.clone(), factory: SettingValue::Number(-3.0), taken: Taken::No },
        FactoryRow { kind: number.clone(), factory: SettingValue::Number(f64::NAN), taken: Taken::No },
        FactoryRow { kind: number.clone(), factory: SettingValue::Number(1e9), taken: Taken::No },
        FactoryRow { kind: number, factory: SettingValue::Switch(Switched::On), taken: Taken::No },
        FactoryRow { kind: choice.clone(), factory: SettingValue::Choice("ortho".into()), taken: Taken::Yes },
        FactoryRow { kind: choice.clone(), factory: SettingValue::Choice("fisheye".into()), taken: Taken::No },
        FactoryRow { kind: choice, factory: SettingValue::Number(1.0), taken: Taken::No },
        FactoryRow { kind: RowKind::Switch, factory: SettingValue::Switch(Switched::Off), taken: Taken::Yes },
        FactoryRow { kind: RowKind::Switch, factory: SettingValue::Choice("on".into()), taken: Taken::No },
        FactoryRow {
            kind: RowKind::Language,
            factory: SettingValue::Language(LanguageChoice::FollowSystem),
            taken: Taken::No,
        },
        FactoryRow { kind: RowKind::Language, factory: SettingValue::Number(1.0), taken: Taken::No },
        FactoryRow {
            kind: RowKind::Resource(qymcad_home::ResourceKind::Scheme),
            factory: SettingValue::Resource(ResourceId::new("dark").unwrap()),
            taken: Taken::No,
        },
        FactoryRow {
            kind: RowKind::Resource(qymcad_home::ResourceKind::Scheme),
            factory: SettingValue::Switch(Switched::On),
            taken: Taken::No,
        },
        FactoryRow { kind: RowKind::Panel, factory: SettingValue::Workbench(ron::Value::Unit), taken: Taken::Yes },
        FactoryRow { kind: RowKind::Panel, factory: SettingValue::Number(1.0), taken: Taken::No },
    ];
    let mut store = SettingsStore::open(Home::under(scratch("factory-rows"))).store;
    let mut wrong = Vec::new();
    for row in &rows {
        let declared =
            WorkbenchRow { kind: row.kind.clone(), factory: row.factory.clone(), ..extrude_row(row.factory.clone()) };
        let made = workbench_row(declared);
        let taken = if made.is_ok() { Taken::Yes } else { Taken::No };
        if taken != row.taken {
            wrong.push(format!("{:?} declared with {:?}: {made:?}", row.kind, row.factory));
        }
        if let Ok(made) = &made
            && (made.factory.is_none() || made.section != SectionId::Workbench(WorkbenchCode::new("part").unwrap()))
        {
            wrong.push(format!("{:?}: made {made:?}", row.kind));
        }
        // The same value set by a change of a field of the same kind, declared with a factory value it takes.
        let Some(good) = rows.iter().find(|other| other.kind == row.kind && other.taken == Taken::Yes) else {
            continue;
        };
        let field = workbench_row(WorkbenchRow {
            kind: row.kind.clone(),
            factory: good.factory.clone(),
            ..extrude_row(good.factory.clone())
        })
        .unwrap();
        let id = field.field.clone();
        store.register(vec![field]);
        let applied = store.apply(SettingsChange { field: id, value: row.factory.clone() });
        let set = if applied.is_ok() { Taken::Yes } else { Taken::No };
        if set != row.taken {
            wrong.push(format!("{:?} set to {:?}: {applied:?}", row.kind, row.factory));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A ROW OF A WORKBENCH IS NAMED BY A CODE: a name a tool cannot refer to by its code (an underscore in it) is refused
/// when the row is made, as a fault of the workbench's table said at the start, not taken and then never read. Red
/// before: `dim_formula` was taken, the window showed and kept it, and the drawing of the sketch never read it.
#[test]
fn a_workbench_row_named_by_no_code_is_refused() {
    let named = |name: &str| WorkbenchRow {
        field: WorkbenchField { bench: WorkbenchCode::new("sketch").unwrap(), name: name.into() },
        ..extrude_row(SettingValue::Number(10.0))
    };
    for refused in ["dim_formula", "Dim", "-dim", ""] {
        assert!(
            matches!(workbench_row(named(refused)), Err(ChangeRefused::NotACode { .. })),
            "the row {refused:?} is taken: {:?}",
            workbench_row(named(refused)).map(|row| row.field)
        );
    }
    assert!(workbench_row(named("dim-formula")).is_ok(), "a code is taken");
}
