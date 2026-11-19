//! The released program's settings carried over once: `released-app.ron` is the file the released program writes for
//! a person who changed many settings (made by the stand `bench-old` `settings_file` from the released record and
//! the toolkit's way of storing it). The first start with no settings file of its own carries every setting this
//! program has a place for, writes its own files and says so; the next start reads its own files and says nothing.

use std::fs;
use std::path::{Path, PathBuf};

use qymcad_home::{Home, ResourceId, UnixSecs};
use qymcad_phrase::{LanguageChoice, LanguageCode, Phrase, key};
use qymcad_settings::hotkeys::{ActionId, Binding};
use qymcad_settings::{
    AutosaveEvery, BarSet, DevWatch, Engine, FaceShading, FieldId, HelpLanguageChoice, HelpOpens, ImportAsk,
    KernelThreads, LastAsked, MouseNav, OrbitAbout, PanelKey, PickPrecision, Projection, Samples, SettingValue,
    SettingsStore, SnapInference, StartScreen, StartWith, Switched, UpdateEvery, ViewcubeSize, WorkbenchCode, ZoomAt,
    ZoomWhileEditing,
};

const RELEASED: &str = include_str!("released-app.ron");

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("qymcad-settings-released").join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A setting carried, as read back, and as the released file holds it.
struct Carried {
    what: &'static str,
    same: bool,
}

fn id(text: &str) -> ResourceId {
    ResourceId::new(text).unwrap()
}

/// A field of a workbench's record: the code of the workbench and the name of the field.
struct Field {
    bench: &'static str,
    name: &'static str,
}

/// A field of a workbench's record as the store reads it.
fn bench(store: &SettingsStore, field: &Field) -> SettingValue {
    let id = FieldId::Workbench { bench: WorkbenchCode::new(field.bench).unwrap(), name: field.name.to_owned() };
    store.value(&id)
}

/// The binding the person gave `action`, as the record holds it (a factory binding is no entry).
fn key_of(set: &qymcad_settings::Settings, action: &str) -> Option<Binding> {
    let action = ActionId::parse(action)?;
    set.hotkeys.changed().contains(&action).then(|| set.hotkeys.binding(&[], &action))
}

/// The general settings, the look and the view, as carried.
fn look_carried(set: &qymcad_settings::Settings) -> Vec<Carried> {
    vec![
        Carried {
            what: "language",
            same: set.general.language == LanguageChoice::Chosen(LanguageCode::parse("ru").unwrap()),
        },
        Carried {
            what: "help language",
            same: set.general.help_language == HelpLanguageChoice::Chosen(LanguageCode::parse("en").unwrap()),
        },
        Carried { what: "help opens", same: set.general.help_opens == HelpOpens::OnSite },
        Carried { what: "start with", same: set.general.start_with == StartWith::EmptyDocument },
        Carried { what: "start screen", same: set.general.start_screen == StartScreen::Hidden },
        Carried { what: "import ask", same: set.general.import_ask == ImportAsk::Always },
        Carried { what: "autosave", same: set.general.autosave == AutosaveEvery::Never },
        Carried { what: "cores", same: set.general.kernel_threads == KernelThreads::Exactly(3) },
        Carried { what: "undo", same: set.general.undo_cap.0 == 77 },
        Carried { what: "recent limit", same: set.general.recent_limit.0 == 12 },
        Carried { what: "scheme", same: set.appearance.scheme == id("dracula") },
        Carried { what: "scale", same: (set.appearance.ui_scale.0 - 1.25).abs() < 1e-9 },
        Carried { what: "icons on", same: set.appearance.icons.active == vec![id("flat")] },
        Carried { what: "icons off", same: set.appearance.icons.inactive == vec![id("mine")] },
        Carried { what: "icons watched", same: set.appearance.icons.watched == vec![id("mine")] },
        Carried { what: "watch", same: set.appearance.icons.watch == DevWatch::On },
        Carried { what: "projection", same: set.viewport.projection == Projection::Perspective },
        Carried { what: "shading", same: set.viewport.shading == FaceShading::Flat },
        Carried { what: "cube", same: set.viewport.viewcube == ViewcubeSize::Large },
        Carried { what: "mouse", same: set.viewport.mouse == MouseNav::Blender },
        Carried { what: "zoom at", same: set.viewport.zoom_at == ZoomAt::ViewCentre },
        Carried { what: "zoom editing", same: set.viewport.zoom_editing == ZoomWhileEditing::AsUsual },
        Carried { what: "orbit", same: set.viewport.orbit_about == OrbitAbout::Pointer },
        Carried { what: "pick", same: set.viewport.pick == PickPrecision::Coarse },
        Carried { what: "ghost", same: set.viewport.ghost.0 == 200 },
        Carried { what: "field of view", same: (set.viewport.field_of_view.0 - 50.0).abs() < 1e-9 },
        Carried { what: "snap", same: set.snap.inference == SnapInference::Off },
        Carried { what: "grid", same: (set.snap.grid.0 - 2.5).abs() < 1e-9 },
        Carried { what: "turn", same: (set.snap.turn.0 - 30.0).abs() < 1e-9 },
        Carried { what: "engine", same: set.graphics.engine == Engine::Processor },
        Carried { what: "antialiasing", same: set.graphics.antialiasing == Samples::Eight },
        Carried { what: "updates", same: set.update.every == UpdateEvery::Weekly },
    ]
}

/// The bars, the keys, the workbenches' records and the machine state, as carried.
fn work_carried(store: &SettingsStore) -> Vec<Carried> {
    let set = store.settings();
    let machine = store.machine();
    vec![
        Carried { what: "bar size", same: (set.layout.bar.size.0 - 40.0).abs() < 1e-9 },
        Carried { what: "bar opacity", same: set.layout.bar.opacity.0 == 60 },
        Carried {
            what: "bar buttons",
            same: set.layout.bar_sets.get(&WorkbenchCode::new("sketch").unwrap())
                == Some(&BarSet { order: vec!["line".into(), "circle".into()], in_more: vec!["text".into()] }),
        },
        Carried {
            what: "ties while drawing",
            same: bench(store, &Field { bench: "sketch", name: "auto-constraints" })
                == SettingValue::Switch(Switched::Off),
        },
        Carried {
            what: "point numbers",
            same: bench(store, &Field { bench: "sketch", name: "point-numbers" }) == SettingValue::Switch(Switched::On),
        },
        Carried {
            what: "dim name",
            same: bench(store, &Field { bench: "sketch", name: "dim-name" }) == SettingValue::Switch(Switched::On),
        },
        Carried {
            what: "dim formula",
            same: bench(store, &Field { bench: "sketch", name: "dim-formula" }) == SettingValue::Switch(Switched::On),
        },
        Carried {
            what: "dim font",
            same: bench(store, &Field { bench: "sketch", name: "dim-font" }) == SettingValue::Number(20.0),
        },
        Carried {
            what: "dim text",
            same: bench(store, &Field { bench: "sketch", name: "dim-text" })
                == SettingValue::Choice("level".to_owned()),
        },
        Carried {
            what: "extrusion",
            same: bench(store, &Field { bench: "part", name: "extrude-length" }) == SettingValue::Number(25.0),
        },
        Carried {
            what: "offset of a contour",
            same: bench(store, &Field { bench: "sketch", name: "offset-distance" }) == SettingValue::Number(8.25),
        },
        Carried {
            what: "sketch contours in an assembly",
            same: bench(store, &Field { bench: "assembly", name: "show-contours" })
                == SettingValue::Switch(Switched::Off),
        },
        Carried {
            what: "joint glyphs",
            same: bench(store, &Field { bench: "assembly", name: "show-joints" })
                == SettingValue::Switch(Switched::Off),
        },
        Carried {
            what: "interference check",
            same: bench(store, &Field { bench: "assembly", name: "show-interference" })
                == SettingValue::Switch(Switched::On),
        },
        Carried {
            what: "places of the panels",
            same: set.layout.places.keys().cloned().collect::<Vec<_>>()
                == vec![PanelKey("props".into()), PanelKey("tree".into())],
        },
        Carried { what: "key of a part's command", same: key_of(set, "part.extrude") == Binding::parse("W") },
        Carried {
            what: "key of a sketch's command",
            same: key_of(set, "sketch.circle") == Binding::parse("Ctrl+Shift+Z"),
        },
        Carried { what: "key of a renamed command", same: key_of(set, "part.sketch") == Binding::parse("Shift+K") },
        Carried { what: "key taken off a command", same: key_of(set, "sketch.line") == Some(Binding::Unbound) },
        Carried {
            what: "recent files",
            same: machine.recent.files() == [PathBuf::from("/work/a.qcad"), PathBuf::from("/work/b.qcad")],
        },
        Carried { what: "update asked", same: machine.update_last_asked == LastAsked::At(UnixSecs(1_790_000_000)) },
        Carried { what: "import units", same: machine.import_units.get("stl").map(String::as_str) == Some("inch") },
    ]
}

#[test]
fn every_setting_of_the_released_file_is_carried_once_into_the_own_files() {
    let root = scratch("carried");
    let home = Home::under(root.clone());
    fs::write(home.released_settings_file(), RELEASED).unwrap();
    let opened = SettingsStore::open(home.clone());
    let store = opened.store;
    let carried_said = Phrase::new(key!("settings-carried-from-released"));
    assert!(opened.notes.contains(&carried_said), "the carrying is said: {:?}", opened.notes);
    let mut table = look_carried(store.settings());
    table.extend(work_carried(&store));
    let lost: Vec<&str> = table.iter().filter(|row| !row.same).map(|row| row.what).collect();
    assert!(lost.is_empty(), "settings lost on the update: {lost:?}");
    assert!(home.settings_file().exists() && home.machine_file().exists(), "the own files are written");
    assert_eq!(fs::read_to_string(home.released_settings_file()).unwrap(), RELEASED, "the released file is left");
    let again = SettingsStore::open(home);
    assert!(!again.notes.contains(&carried_said), "carried once only: {:?}", again.notes);
    assert_eq!(again.store.settings(), store.settings(), "the own files read back as carried");
}

/// WHILE THIS PROGRAM'S FOLDER IS NOT THE RELEASED ONE, THE RELEASED FOLDER'S FILE IS CARRIED: no `app.ron` in the own
/// folder, the released folder's is read; one in the own folder is read first and the released folder's is left.
#[test]
fn the_released_folders_file_is_carried_when_the_own_folder_has_none() {
    let root = scratch("released-folder");
    let own = root.join("own");
    let released = root.join("released");
    fs::create_dir_all(&own).unwrap();
    fs::create_dir_all(&released).unwrap();
    let home = Home::under(own.clone()).with_released_folder(released.clone());
    fs::write(released.join("app.ron"), RELEASED).unwrap();
    let opened = SettingsStore::open(home.clone());
    assert!(
        opened.notes.contains(&Phrase::new(key!("settings-carried-from-released"))),
        "the released folder's file is carried: {:?}",
        opened.notes
    );
    assert_eq!(opened.store.settings().general.undo_cap.0, 77, "its settings are the carried ones");
    let both = scratch("both-folders");
    let own = both.join("own");
    let released = both.join("released");
    fs::create_dir_all(&own).unwrap();
    fs::create_dir_all(&released).unwrap();
    let home = Home::under(own.clone()).with_released_folder(released.clone());
    fs::write(released.join("app.ron"), RELEASED).unwrap();
    fs::write(home.released_settings_file(), RELEASED.replace("undo_cap:77", "undo_cap:55")).unwrap();
    let opened = SettingsStore::open(home);
    assert_eq!(opened.store.settings().general.undo_cap.0, 55, "the own folder's file is read first");
}
