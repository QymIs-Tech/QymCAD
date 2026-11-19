//! THE SETTINGS OF THE RELEASED PROGRAM, read once: the first start with no `settings.ron` reads the released
//! program's `app.ron` beside it and carries every setting it can into the settings and the machine state, so an
//! update loses nothing the person set.
//!
//! `app.ron` is the store of the toolkit the released program ran on: a map of names to RON texts, the settings under
//! `settings`. Its record is read through mirrors of the released types written here, every field defaulted, so a file
//! of any released version reads; a field that does not read keeps the factory value. The file itself is left as it
//! is: the released program may still run beside this one.
//!
//! Every field of the released record has its place here: the places of the panels are written as the shell's record
//! of a place (`qymcad_shell::SavedLayout::from_settings` reads it), the keys changed keep their spelling `area.code` ([`released_action`]),
//! the offset of a contour is the Sketch's `offset_distance`, and the three switches of the assembly are the
//! Assembly's record. Only the general keys are not carried: the released program never let them be rebound.

use std::collections::BTreeMap;
use std::path::PathBuf;

use qymcad_home::{ResourceId, UnixSecs};
use qymcad_phrase::{LanguageChoice, LanguageCode};
use serde::Deserialize;

use crate::Settings;
use crate::general::{AutosaveEvery, HelpLanguageChoice, HelpOpens, ImportAsk, KernelThreads, RecentLimit};
use crate::general::{StartScreen, StartWith, UndoCap};
use crate::hotkeys::{ActionId, AreaId, Binding, HotkeySettings};
use crate::layout::{BarAlign, BarLines, BarOpacity, BarSet, BarSize, Captions, PanelKey, WorkbenchCode};
use crate::look::{DevWatch, Engine, FaceShading, FieldOfView, GhostAlpha, MouseNav, OrbitAbout, PickPrecision};
use crate::look::{Projection, Samples, UiScale, UpdateEvery, ViewcubeSize, ZoomAt, ZoomWhileEditing};
use crate::machine::{LastAsked, MachineState};
use crate::snap::{GridStep, SnapInference, TurnStep};

/// The name the released program's settings stand under in its `app.ron`.
const SETTINGS_KEY: &str = "settings";
/// The code of the Sketch's record of settings.
const SKETCH: &str = "sketch";
/// The code of the Part's record of settings.
const PART: &str = "part";
/// The code of the Assembly's record of settings.
const ASSEMBLY: &str = "assembly";

/// An action the released program spelled otherwise: its spelling there and the action that does its job here.
struct Renamed {
    released: &'static str,
    now: &'static str,
}

/// The actions whose spelling changed, so a key a person gave them follows them: the plane picked for a new sketch is
/// the Part's command `sketch`, the rounding of a corner of a sketch the Sketch's `corner`.
const RENAMED: [Renamed; 2] = [
    Renamed { released: "part.sketch-pick", now: "part.sketch" },
    Renamed { released: "sketch.corner-fillet", now: "sketch.corner" },
];

/// THE ACTION OF A KEY THE RELEASED PROGRAM STORED by its spelling `area.code`: the same spelling, or the action the
/// renamed one became; none for a spelling that is no action, and for a general key, which it never let be rebound.
#[must_use]
pub fn released_action(spelling: &str) -> Option<ActionId> {
    let now = RENAMED.iter().find(|renamed| renamed.released == spelling).map_or(spelling, |renamed| renamed.now);
    ActionId::parse(now).filter(|action| action.area != AreaId::general())
}

/// What the released program's file gave: the settings and the machine state it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Carried {
    /// The settings.
    pub settings: Settings,
    /// The machine state.
    pub machine: MachineState,
}

/// The settings and the machine state of the released program's `app.ron` text, or none when the text holds no
/// settings that read.
#[must_use]
pub fn carried_from_released(text: &str) -> Option<Carried> {
    let store: BTreeMap<String, String> = ron::from_str(text).ok()?;
    let record: Released = ron::from_str(store.get(SETTINGS_KEY)?).ok()?;
    Some(record.carried())
}

/// The released `Projection`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldProjection {
    #[default]
    Ortho,
    Perspective,
}

/// The released `Shading`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldShading {
    #[default]
    Smooth,
    Flat,
}

/// The released `MouseNav`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldMouse {
    #[default]
    QymCad,
    Cad,
    Blender,
    Gesture,
    MayaGesture,
    OpenCascade,
    OpenInventor,
    OpenScad,
    Revit,
    TinkerCad,
    Touchpad,
    Den,
}

/// The released `ZoomAt`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldZoomAt {
    #[default]
    Cursor,
    ViewCentre,
}

/// The released `ZoomWhileEditing`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldZoomEditing {
    #[default]
    PartCentre,
    AsUsual,
}

/// The released `OrbitAbout`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldOrbit {
    #[default]
    ViewCentre,
    Pointer,
}

/// The released `UpdateCheck`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldUpdate {
    AtStart,
    #[default]
    Daily,
    Weekly,
    Monthly,
    Never,
}

/// The released `DimTextTurn`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldDimText {
    Horizontal,
    #[default]
    AlongLine,
}

/// The released lines of a bar.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldLines {
    One,
    #[default]
    Two,
}

/// The released place of the buttons along a bar.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldAlign {
    #[default]
    Start,
    Centre,
    End,
}

/// The released names of the groups on a bar.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldCaptions {
    #[default]
    Hidden,
    Shown,
}

/// A switch of the released record, written there as `true` or `false`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(transparent)]
struct Flag(bool);

/// The released look of the bars.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
struct OldBar {
    size: f32,
    lines: OldLines,
    align: OldAlign,
    opacity: u8,
    captions: OldCaptions,
}

impl Default for OldBar {
    fn default() -> OldBar {
        OldBar {
            size: 34.0,
            lines: OldLines::default(),
            align: OldAlign::default(),
            opacity: 100,
            captions: OldCaptions::default(),
        }
    }
}

/// The released buttons of a bar.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct OldBarSet {
    order: Vec<String>,
    in_more: Vec<String>,
}

/// The released snapping.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
struct OldSnap {
    on: Flag,
    grid: f64,
    rot_deg: f64,
}

impl Default for OldSnap {
    fn default() -> OldSnap {
        OldSnap { on: Flag(true), grid: 1.0, rot_deg: 15.0 }
    }
}

/// The released tool defaults.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
struct OldDefaults {
    extrude_h: f64,
    offset_2d: f64,
}

impl Default for OldDefaults {
    fn default() -> OldDefaults {
        OldDefaults { extrude_h: 10.0, offset_2d: 3.0 }
    }
}

/// The released edge of the window a panel stands at.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldEdge {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

/// The released "is a panel shown".
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldSeen {
    #[default]
    Shown,
    Hidden,
}

/// The released "does a panel at the top or the bottom stand over the view".
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum OldOver {
    #[default]
    Beside,
    Over,
}

/// The released place of one panel the person moved, hid or resized.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
struct OldPlace {
    edge: OldEdge,
    strip: u32,
    order: u32,
    across: Option<f32>,
    along: Option<f32>,
    seen: OldSeen,
    over: OldOver,
}

/// The released places of the panels, or none when the record is of a shape this reader does not know: the released
/// reader took such a record as the standard layout rather than refuse the whole file, and so does this one.
fn places_or_standard<'de, D: serde::Deserializer<'de>>(read: D) -> Result<BTreeMap<String, OldPlace>, D::Error> {
    /// Either places as the released program wrote them, or anything at all - taken whole, so the record after it is
    /// read as usual.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Kept {
        Now(BTreeMap<String, OldPlace>),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Kept::deserialize(read)? {
        Kept::Now(places) => places,
        Kept::Other(_) => BTreeMap::new(),
    })
}

/// The released settings record, every field the program can carry, each defaulted as the released program defaulted
/// it.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
struct Released {
    #[serde(deserialize_with = "places_or_standard")]
    layout: BTreeMap<String, OldPlace>,
    bar: OldBar,
    bar_sets: BTreeMap<String, OldBarSet>,
    language: String,
    scheme: String,
    viewcube_size: u8,
    autosave_secs: u64,
    undo_cap: usize,
    ghost_alpha: u8,
    kernel_threads: i32,
    persp_fov_deg: f64,
    msaa: u32,
    hotkeys: BTreeMap<String, String>,
    help_lang: String,
    help_external: Flag,
    gpu_viewport: Flag,
    projection: OldProjection,
    shading: OldShading,
    show_contours: Flag,
    show_joints: Flag,
    show_interference: Flag,
    snap: OldSnap,
    auto_constrain: Flag,
    show_point_numbers: Flag,
    dim_show_name: Flag,
    dim_show_formula: Flag,
    dim_font: f32,
    dim_text: OldDimText,
    defaults: OldDefaults,
    recent: Vec<String>,
    recent_limit: usize,
    ui_scale: f32,
    pick_precision: u8,
    open_last: Flag,
    show_start_screen: Flag,
    mouse_nav: OldMouse,
    zoom_at: OldZoomAt,
    zoom_editing: OldZoomEditing,
    orbit_about: OldOrbit,
    update_check: OldUpdate,
    update_last_checked: u64,
    import_ask_always: Flag,
    active_icon_packs: Vec<String>,
    icon_dev_watch: Flag,
    inactive_icon_packs: Vec<String>,
    import_units: BTreeMap<String, String>,
    watched_icon_packs: Vec<String>,
}

impl Default for Released {
    /// The released program's factory record (`records/commands.rs` and the `default_*` functions of its settings).
    fn default() -> Released {
        Released {
            layout: BTreeMap::new(),
            bar: OldBar::default(),
            bar_sets: BTreeMap::new(),
            language: String::new(),
            scheme: "dark".to_owned(),
            viewcube_size: 1,
            autosave_secs: 180,
            undo_cap: 40,
            ghost_alpha: 115,
            kernel_threads: 0,
            persp_fov_deg: 35.5,
            msaa: 4,
            hotkeys: BTreeMap::new(),
            help_lang: String::new(),
            help_external: Flag(false),
            gpu_viewport: Flag(true),
            projection: OldProjection::default(),
            shading: OldShading::default(),
            show_contours: Flag(true),
            show_joints: Flag(true),
            show_interference: Flag(false),
            snap: OldSnap::default(),
            auto_constrain: Flag(true),
            show_point_numbers: Flag(false),
            dim_show_name: Flag(false),
            dim_show_formula: Flag(false),
            dim_font: 13.0,
            dim_text: OldDimText::default(),
            defaults: OldDefaults::default(),
            recent: Vec::new(),
            recent_limit: 10,
            ui_scale: 1.0,
            pick_precision: 1,
            open_last: Flag(true),
            show_start_screen: Flag(true),
            mouse_nav: OldMouse::default(),
            zoom_at: OldZoomAt::default(),
            zoom_editing: OldZoomEditing::default(),
            orbit_about: OldOrbit::default(),
            update_check: OldUpdate::default(),
            update_last_checked: 0,
            import_ask_always: Flag(false),
            active_icon_packs: Vec::new(),
            icon_dev_watch: Flag(false),
            inactive_icon_packs: Vec::new(),
            import_units: BTreeMap::new(),
            watched_icon_packs: Vec::new(),
        }
    }
}

/// The ids of icon themes among `ids` that are ids.
fn theme_ids(ids: &[String]) -> Vec<ResourceId> {
    ids.iter().filter_map(|id| ResourceId::new(id)).collect()
}

/// A language the released record names: none written follows the system.
fn language_of(code: &str) -> Option<LanguageCode> {
    if code.trim().is_empty() { None } else { LanguageCode::parse(code.trim()) }
}

/// A switch of a workbench's record.
fn switch(flag: Flag) -> ron::Value {
    ron::Value::Bool(flag.0)
}

impl Released {
    /// The record carried into this program's settings and machine state.
    fn carried(self) -> Carried {
        let mut settings = Settings::default();
        self.general(&mut settings);
        self.appearance(&mut settings);
        self.viewport(&mut settings);
        self.bars(&mut settings);
        self.panels(&mut settings);
        self.keys(&mut settings);
        self.workbenches(&mut settings);
        let machine = self.machine(&settings);
        Carried { settings, machine }
    }

    /// The general settings.
    fn general(&self, settings: &mut Settings) {
        let general = &mut settings.general;
        general.language = language_of(&self.language).map_or(LanguageChoice::FollowSystem, LanguageChoice::Chosen);
        general.help_language =
            language_of(&self.help_lang).map_or(HelpLanguageChoice::AsInterface, HelpLanguageChoice::Chosen);
        general.help_opens = if self.help_external.0 { HelpOpens::OnSite } else { HelpOpens::InWindow };
        general.start_with = if self.open_last.0 { StartWith::LastProject } else { StartWith::EmptyDocument };
        general.start_screen = if self.show_start_screen.0 { StartScreen::Shown } else { StartScreen::Hidden };
        general.import_ask = if self.import_ask_always.0 { ImportAsk::Always } else { ImportAsk::WhenUnclear };
        general.autosave = match u32::try_from(self.autosave_secs) {
            Ok(0) => AutosaveEvery::Never,
            Ok(seconds) => AutosaveEvery::Seconds(seconds),
            Err(_) => AutosaveEvery::Seconds(u32::MAX),
        };
        general.kernel_threads = match u32::try_from(self.kernel_threads) {
            Ok(0) | Err(_) => KernelThreads::AllButOne,
            Ok(cores) => KernelThreads::Exactly(cores),
        };
        general.undo_cap = UndoCap(qymcad_value::count32(self.undo_cap));
        general.recent_limit = RecentLimit(qymcad_value::count32(self.recent_limit));
    }

    /// The look: the scheme, the scale, the icon themes.
    fn appearance(&self, settings: &mut Settings) {
        let appearance = &mut settings.appearance;
        if let Some(scheme) = ResourceId::new(&self.scheme) {
            appearance.scheme = scheme;
        }
        appearance.ui_scale = UiScale(f64::from(self.ui_scale));
        appearance.icons.active = theme_ids(&self.active_icon_packs);
        appearance.icons.inactive = theme_ids(&self.inactive_icon_packs);
        appearance.icons.watched = theme_ids(&self.watched_icon_packs);
        appearance.icons.watch = if self.icon_dev_watch.0 { DevWatch::On } else { DevWatch::Off };
    }

    /// The view, the mouse, the snapping, the graphics, the updates.
    fn viewport(&self, settings: &mut Settings) {
        let viewport = &mut settings.viewport;
        viewport.projection = match self.projection {
            OldProjection::Ortho => Projection::Ortho,
            OldProjection::Perspective => Projection::Perspective,
        };
        viewport.shading = match self.shading {
            OldShading::Smooth => FaceShading::Smooth,
            OldShading::Flat => FaceShading::Flat,
        };
        viewport.viewcube = match self.viewcube_size {
            0 => ViewcubeSize::Small,
            2 => ViewcubeSize::Large,
            _ => ViewcubeSize::Medium,
        };
        viewport.mouse = mouse_of(self.mouse_nav);
        viewport.zoom_at = match self.zoom_at {
            OldZoomAt::Cursor => ZoomAt::Cursor,
            OldZoomAt::ViewCentre => ZoomAt::ViewCentre,
        };
        viewport.zoom_editing = match self.zoom_editing {
            OldZoomEditing::PartCentre => ZoomWhileEditing::PartCentre,
            OldZoomEditing::AsUsual => ZoomWhileEditing::AsUsual,
        };
        viewport.orbit_about = match self.orbit_about {
            OldOrbit::ViewCentre => OrbitAbout::ViewCentre,
            OldOrbit::Pointer => OrbitAbout::Pointer,
        };
        viewport.pick = match self.pick_precision {
            0 => PickPrecision::Fine,
            2 => PickPrecision::Coarse,
            _ => PickPrecision::Normal,
        };
        viewport.ghost = GhostAlpha(u32::from(self.ghost_alpha));
        viewport.field_of_view = FieldOfView(self.persp_fov_deg);
        settings.snap.inference = if self.snap.on.0 { SnapInference::On } else { SnapInference::Off };
        settings.snap.grid = GridStep(self.snap.grid);
        settings.snap.turn = TurnStep(self.snap.rot_deg);
        settings.graphics.engine = if self.gpu_viewport.0 { Engine::Gpu } else { Engine::Processor };
        settings.graphics.antialiasing = match self.msaa {
            0 | 1 => Samples::Off,
            2 => Samples::Two,
            8 => Samples::Eight,
            _ => Samples::Four,
        };
        settings.update.every = match self.update_check {
            OldUpdate::AtStart => UpdateEvery::AtStart,
            OldUpdate::Daily => UpdateEvery::Daily,
            OldUpdate::Weekly => UpdateEvery::Weekly,
            OldUpdate::Monthly => UpdateEvery::Monthly,
            OldUpdate::Never => UpdateEvery::Never,
        };
    }

    /// The look of the bars and the buttons of each workbench's bar.
    fn bars(&self, settings: &mut Settings) {
        let bar = &mut settings.layout.bar;
        bar.size = BarSize(f64::from(self.bar.size));
        bar.lines = match self.bar.lines {
            OldLines::One => BarLines::One,
            OldLines::Two => BarLines::Two,
        };
        bar.align = match self.bar.align {
            OldAlign::Start => BarAlign::Start,
            OldAlign::Centre => BarAlign::Centre,
            OldAlign::End => BarAlign::End,
        };
        bar.opacity = BarOpacity(u32::from(self.bar.opacity));
        bar.captions = match self.bar.captions {
            OldCaptions::Hidden => Captions::Hidden,
            OldCaptions::Shown => Captions::Shown,
        };
        for (code, set) in &self.bar_sets {
            if let Some(code) = WorkbenchCode::new(code) {
                let set = BarSet { order: set.order.clone(), in_more: set.in_more.clone() };
                let _kept = settings.layout.bar_sets.insert(code, set);
            }
        }
    }

    /// The places of the panels the person moved, hid or resized, each as the shell's record of a place.
    fn panels(&self, settings: &mut Settings) {
        for (key, place) in &self.layout {
            let _kept = settings.layout.places.insert(PanelKey(key.clone()), place_record(*place));
        }
    }

    /// The keys the person changed, each whose action and binding read; the general keys were never rebindable.
    fn keys(&self, settings: &mut Settings) {
        let changed = self
            .hotkeys
            .iter()
            .filter_map(|(action, binding)| Some((released_action(action)?, Binding::parse(binding)?)))
            .collect();
        settings.hotkeys = HotkeySettings::of_changed(changed);
    }

    /// The records of the Sketch, the Part and the Assembly.
    fn workbenches(&self, settings: &mut Settings) {
        let dim_text = match self.dim_text {
            OldDimText::AlongLine => "along-line",
            OldDimText::Horizontal => "level",
        };
        let sketch = vec![
            Field { name: "auto-constraints", value: switch(self.auto_constrain) },
            Field { name: "point-numbers", value: switch(self.show_point_numbers) },
            Field { name: "dim-name", value: switch(self.dim_show_name) },
            Field { name: "dim-formula", value: switch(self.dim_show_formula) },
            Field { name: "dim-font", value: ron::Value::Number(ron::Number::from(f64::from(self.dim_font))) },
            Field { name: "dim-text", value: ron::Value::String(dim_text.to_owned()) },
            Field { name: "offset-distance", value: ron::Value::Number(ron::Number::from(self.defaults.offset_2d)) },
        ];
        record(settings, SKETCH, sketch);
        let length = ron::Value::Number(ron::Number::from(self.defaults.extrude_h));
        record(settings, PART, vec![Field { name: "extrude-length", value: length }]);
        let assembly = vec![
            Field { name: "show-contours", value: switch(self.show_contours) },
            Field { name: "show-joints", value: switch(self.show_joints) },
            Field { name: "show-interference", value: switch(self.show_interference) },
        ];
        record(settings, ASSEMBLY, assembly);
    }

    /// What the machine remembers: the recent files, the last asking for an update, the units of the imports.
    fn machine(self, settings: &Settings) -> MachineState {
        let mut machine = MachineState::default();
        let limit = usize::try_from(general_limit(settings)).unwrap_or(usize::MAX);
        for file in self.recent.iter().rev() {
            machine.recent.opened(&PathBuf::from(file), limit);
        }
        if self.update_last_checked > 0 {
            machine.update_last_asked = LastAsked::At(UnixSecs(self.update_last_checked));
        }
        machine.import_units = self.import_units;
        machine
    }
}

/// The number of recent files the carried settings keep.
fn general_limit(settings: &Settings) -> u32 {
    settings.general.recent_limit.0
}

/// The released layout of the mouse as this program names it.
fn mouse_of(old: OldMouse) -> MouseNav {
    match old {
        OldMouse::QymCad => MouseNav::Qymcad,
        OldMouse::Cad => MouseNav::Cad,
        OldMouse::Blender => MouseNav::Blender,
        OldMouse::Gesture => MouseNav::Gesture,
        OldMouse::MayaGesture => MouseNav::Maya,
        OldMouse::OpenCascade => MouseNav::Opencascade,
        OldMouse::OpenInventor => MouseNav::Openinventor,
        OldMouse::OpenScad => MouseNav::Openscad,
        OldMouse::Revit => MouseNav::Revit,
        OldMouse::TinkerCad => MouseNav::Tinkercad,
        OldMouse::Touchpad => MouseNav::Touchpad,
        OldMouse::Den => MouseNav::Den,
    }
}

/// A field of a workbench's record: its name in the record and its value.
struct Field {
    name: &'static str,
    value: ron::Value,
}

/// A workbench's record of `code` holding `fields`, by their names.
fn record(settings: &mut Settings, code: &str, fields: Vec<Field>) {
    let Some(code) = WorkbenchCode::new(code) else { return };
    let mut map = ron::Map::new();
    for field in fields {
        let _kept = map.insert(ron::Value::String(field.name.to_owned()), field.value);
    }
    let _kept = settings.workbenches.insert(code, ron::Value::Map(map));
}

/// The shell's record of a place (`qymcad_shell::SavedLayout::from_settings`): the same fields as the released place,
/// the words in lower case, a size in whole points.
fn place_record(place: OldPlace) -> ron::Value {
    let word = |text: &str| ron::Value::String(text.to_owned());
    let whole = |number: u32| ron::Value::Number(ron::Number::U32(number));
    let size = |size: Option<f32>| {
        let points =
            size.and_then(|points| qymcad_value::grid_cell(f64::from(points) + 0.5, qymcad_value::CellSide::UNIT));
        let points = points.and_then(|points| u16::try_from(points).ok());
        ron::Value::Option(points.map(|points| Box::new(ron::Value::Number(ron::Number::U16(points)))))
    };
    let edge = match place.edge {
        OldEdge::Left => "left",
        OldEdge::Right => "right",
        OldEdge::Top => "top",
        OldEdge::Bottom => "bottom",
    };
    let seen = match place.seen {
        OldSeen::Shown => "shown",
        OldSeen::Hidden => "hidden",
    };
    let over = match place.over {
        OldOver::Beside => "beside",
        OldOver::Over => "over",
    };
    let mut map = ron::Map::new();
    let fields = [
        Field { name: "edge", value: word(edge) },
        Field { name: "strip", value: whole(place.strip) },
        Field { name: "order", value: whole(place.order) },
        Field { name: "across", value: size(place.across) },
        Field { name: "along", value: size(place.along) },
        Field { name: "seen", value: word(seen) },
        Field { name: "over", value: word(over) },
    ];
    for field in fields {
        let _kept = map.insert(ron::Value::String(field.name.to_owned()), field.value);
    }
    ron::Value::Map(map)
}
