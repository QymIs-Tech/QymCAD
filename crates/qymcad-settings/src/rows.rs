//! The table of rows: one row per setting, read by the settings window (which draws rows, never a field by hand), by
//! its search, by the reset of a section and by the store that judges every value.
//!
//! Reported behaviour: the reset of the general section listed the row of the kernel's cores and did not reset them,
//! and a guard compared the window's source text with a hand list of row keys. Here the row, the reset (the section's
//! `Default`) and the judge of a value are one table and one type per section.

use qymcad_home::ResourceKind;
use qymcad_phrase::{Key, key};
use qymcad_value::{NumberKind, Quantity, Range, ValueSpec, ZeroRule};

use crate::choice::{ChoiceItem, items_of};
use crate::field::{FieldId, SectionId};
use crate::general::{HelpOpens, MeshDensity};
use crate::layout::{BarAlign, BarLines, ToolBarPlace, WorkbenchCode};
use crate::look::{Engine, FaceShading, MouseNav, OrbitAbout, PickPrecision, Projection, Samples, UpdateEvery};
use crate::look::{GizmoSize, ViewcubeSize, ZoomAt, ZoomWhileEditing};
use crate::page::{PageId, RowPlace};
use crate::value::{ChangeRefused, SettingValue, workbench_stored};

/// The numbers a number row takes, and the step its control moves by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowRange {
    /// The quantity, the range, whole or not: judged by [`ValueSpec::judge`], the one judge of a number.
    pub spec: ValueSpec,
    /// The step of the control.
    pub step: f64,
    /// A value shown by a word instead of a number ("off", "all but one").
    pub special: Option<Special>,
    /// The catalogue key of the unit written after the number when its quantity has none of its own: the seconds of
    /// the autosave, a span no value of a document holds. `None` writes the quantity's own unit.
    pub unit: Option<Key>,
}

/// A value of a number row shown by a word.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Special {
    /// The value.
    pub at: f64,
    /// The catalogue key of its word.
    pub label: Key,
}

/// THE ELEMENT A ROW IS DRAWN BY when its kind alone does not say it. The owner of the row asks for it; the window
/// draws what is asked and never picks an element by the name of a setting. The released window drew the ghosts and
/// the field of view by a slider, the scale of the interface by two step buttons before its number, the size of the
/// labels of dimensions by a step button each side of its number, the precision of picking and the size of the cube
/// with their variants under the name, the orbit centre by a dropping list, the five variants of the check for updates
/// side by side on the line of its name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Element {
    /// The kind's own element: a number dragged, the variants of a choice side by side (a dropping list past four), a
    /// tick box, a language or a resource with its name on a line over it, a panel under its name.
    #[default]
    OfKind,
    /// A choice: the name on a line of its own, the variants side by side under it.
    Stacked,
    /// A choice: a dropping list whatever the number of its variants.
    Dropping,
    /// A number: a slider and the number.
    Slider,
    /// A number: two step buttons before it, so they stay put as it grows, and a button back to the factory value.
    StepsBefore,
    /// A number: a step button each side of it, each saying what it does when pointed at.
    StepsAround(StepWords),
    /// A panel whose whole row the host draws: what draws and the adapter for the next start, which say more than a
    /// name and a line.
    Own,
    /// A panel that is a page of its own (the editor of the colour schemes, the manager of the icon themes): drawn
    /// as its kind draws it, and its page has "Expand", which gives it the whole window.
    Page,
}

/// The words of the two step buttons of [`Element::StepsAround`], said when pointed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepWords {
    /// The catalogue key of the button that lowers the number.
    pub less: Key,
    /// The catalogue key of the button that raises it.
    pub more: Key,
}

/// How a row is drawn and what value it takes.
#[derive(Clone, Debug, PartialEq)]
pub enum RowKind {
    /// A number within a range.
    Number(RowRange),
    /// One of named variants.
    Choice(Vec<ChoiceItem>),
    /// A tick box.
    Switch,
    /// A language of the catalogue, or "follow".
    Language,
    /// A resource of a kind, chosen by id.
    Resource(ResourceKind),
    /// A panel of its own (icon themes, keys, panel places, bar buttons, the adapter, the profile), drawn by the window
    /// from the value of the field and changed through the same door as every row.
    Panel,
}

/// One row of the settings window.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingRow {
    /// The setting.
    pub field: FieldId,
    /// The record that keeps it: what a change of it writes and what a reset of the record puts back.
    pub section: SectionId,
    /// Where it stands in the window.
    pub place: RowPlace,
    /// The catalogue key of its name: what the search looks through.
    pub label: Key,
    /// The catalogue key of a line saying what it does, when it has one.
    pub hint: Option<Key>,
    /// How it is drawn and judged.
    pub kind: RowKind,
    /// The element it is drawn by.
    pub element: Element,
    /// The value a workbench's field reads while its record does not hold it (a fresh install, a section reset, a
    /// number dropped out of range): a tool default the window shows and the tools read before the person sets it.
    /// `None` for a row of the program's own, whose factory value is its section's `Default`.
    pub factory: Option<SettingValue>,
}

/// A number row as declared.
#[derive(Clone, Copy)]
struct NumberDecl {
    quantity: Quantity,
    number: NumberKind,
    min: f64,
    max: f64,
    step: f64,
    special: Option<Special>,
    unit: Option<Key>,
}

/// How a declared row is drawn.
#[derive(Clone, Copy)]
enum Shape {
    Number(NumberDecl),
    Choice(fn() -> Vec<ChoiceItem>),
    Switch,
    Language,
    Resource(ResourceKind),
    Panel,
}

/// A row as declared.
struct Decl {
    field: FieldId,
    section: SectionId,
    place: RowPlace,
    label: Key,
    hint: Option<Key>,
    shape: Shape,
    element: Element,
}

/// A whole number with a step of one; each row sets its own ends.
const COUNT: NumberDecl = NumberDecl {
    quantity: Quantity::Count,
    number: NumberKind::Whole,
    min: 0.0,
    max: 0.0,
    step: 1.0,
    special: None,
    unit: None,
};

/// The program's own rows, in the order of the window.
const OWN_ROWS: [Decl; 47] = [
    Decl {
        field: FieldId::Language,
        section: SectionId::General,
        place: RowPlace::on(PageId::General),
        label: key!("settings-language"),
        hint: None,
        shape: Shape::Language,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::HelpLanguage,
        section: SectionId::General,
        place: RowPlace::on(PageId::General),
        label: key!("settings-help-lang"),
        hint: None,
        shape: Shape::Language,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::HelpOpens,
        section: SectionId::General,
        place: RowPlace::on(PageId::General),
        label: key!("settings-help-open"),
        hint: Some(key!("settings-help-open-hint")),
        shape: Shape::Choice(items_of::<HelpOpens>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::UiScale,
        section: SectionId::Appearance,
        place: RowPlace::on(PageId::Appearance),
        label: key!("settings-ui-scale"),
        hint: None,
        shape: Shape::Number(NumberDecl {
            quantity: Quantity::Scale,
            number: NumberKind::Real,
            min: 0.5,
            max: 3.0,
            step: 0.05,
            special: None,
            unit: None,
        }),
        element: Element::StepsBefore,
    },
    Decl {
        field: FieldId::Scheme,
        section: SectionId::Appearance,
        place: RowPlace::in_group(PageId::Appearance, key!("settings-group-theme")),
        label: key!("settings-scheme"),
        hint: None,
        shape: Shape::Resource(ResourceKind::Scheme),
        element: Element::Page,
    },
    Decl {
        field: FieldId::Icons,
        section: SectionId::Appearance,
        place: RowPlace::in_group(PageId::Appearance, key!("settings-group-icons")),
        label: key!("settings-icon-themes"),
        hint: None,
        shape: Shape::Panel,
        element: Element::Page,
    },
    Decl {
        field: FieldId::Projection,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::View),
        label: key!("settings-projection"),
        hint: None,
        shape: Shape::Choice(items_of::<Projection>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::FieldOfView,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::View),
        label: key!("settings-fov"),
        hint: Some(key!("settings-fov-needs-persp")),
        shape: Shape::Number(NumberDecl {
            quantity: Quantity::Angle,
            number: NumberKind::Real,
            min: 10.0,
            max: 90.0,
            step: 0.5,
            special: None,
            unit: None,
        }),
        element: Element::Slider,
    },
    Decl {
        field: FieldId::Shading,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::View),
        label: key!("settings-shading"),
        hint: None,
        shape: Shape::Choice(items_of::<FaceShading>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::ModelEdges,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::View),
        label: key!("settings-model-edges"),
        hint: Some(key!("settings-model-edges-hint")),
        shape: Shape::Switch,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::Viewcube,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::View),
        label: key!("settings-viewcube"),
        hint: None,
        shape: Shape::Choice(items_of::<ViewcubeSize>),
        element: Element::Stacked,
    },
    Decl {
        field: FieldId::GizmoSize,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::View),
        label: key!("settings-gizmo"),
        hint: Some(key!("settings-gizmo-hint")),
        shape: Shape::Choice(items_of::<GizmoSize>),
        element: Element::Stacked,
    },
    Decl {
        field: FieldId::Ghost,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::View),
        label: key!("settings-ghost-alpha"),
        hint: None,
        shape: Shape::Number(NumberDecl { min: 20.0, max: 255.0, ..COUNT }),
        element: Element::Slider,
    },
    Decl {
        field: FieldId::SnapInference,
        section: SectionId::Snap,
        place: RowPlace::in_group(PageId::View, key!("settings-group-snap")),
        label: key!("settings-snap-on"),
        hint: Some(key!("wb-snap-hint")),
        shape: Shape::Switch,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::GridStep,
        section: SectionId::Snap,
        place: RowPlace::in_group(PageId::View, key!("settings-group-snap")),
        label: key!("settings-grid-step"),
        hint: None,
        shape: Shape::Number(NumberDecl {
            quantity: Quantity::Length,
            number: NumberKind::Real,
            min: 0.1,
            max: 100.0,
            step: 0.5,
            special: None,
            unit: None,
        }),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::TurnStep,
        section: SectionId::Snap,
        place: RowPlace::in_group(PageId::View, key!("settings-group-snap")),
        label: key!("settings-rot-step"),
        hint: None,
        shape: Shape::Number(NumberDecl {
            quantity: Quantity::Angle,
            number: NumberKind::Real,
            min: 0.5,
            max: 90.0,
            step: 1.0,
            special: None,
            unit: None,
        }),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::Mouse,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::MouseAndPick),
        label: key!("settings-mouse-nav"),
        hint: None,
        shape: Shape::Choice(items_of::<MouseNav>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::ZoomAt,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::MouseAndPick),
        label: key!("settings-zoom-at"),
        hint: None,
        shape: Shape::Choice(items_of::<ZoomAt>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::ZoomEditing,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::MouseAndPick),
        label: key!("settings-zoom-editing"),
        hint: Some(key!("settings-zoom-editing-hint")),
        shape: Shape::Choice(items_of::<ZoomWhileEditing>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::OrbitAbout,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::MouseAndPick),
        label: key!("settings-orbit-about"),
        hint: None,
        shape: Shape::Choice(items_of::<OrbitAbout>),
        element: Element::Dropping,
    },
    Decl {
        field: FieldId::Pick,
        section: SectionId::Viewport,
        place: RowPlace::on(PageId::MouseAndPick),
        label: key!("settings-pick-precision"),
        hint: None,
        shape: Shape::Choice(items_of::<PickPrecision>),
        element: Element::Stacked,
    },
    Decl {
        field: FieldId::AddOns,
        section: SectionId::AddOns,
        place: RowPlace::on(PageId::AddOns),
        label: key!("settings-addons-switches"),
        hint: Some(key!("settings-addons-switches-hint")),
        shape: Shape::Panel,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::Hotkeys,
        section: SectionId::Hotkeys,
        place: RowPlace::in_group(PageId::MouseAndPick, key!("settings-group-keys")),
        label: key!("hotkeys-title"),
        hint: Some(key!("hotkeys-rebind-note")),
        shape: Shape::Panel,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::Places,
        section: SectionId::Layout,
        place: RowPlace::on(PageId::Panels),
        label: key!("settings-layout-place"),
        hint: Some(key!("settings-layout-drag-hint")),
        shape: Shape::Panel,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::ToolBar,
        section: SectionId::Layout,
        place: RowPlace::on(PageId::Panels),
        label: key!("settings-tool-bar"),
        hint: Some(key!("settings-tool-bar-hint")),
        shape: Shape::Choice(items_of::<ToolBarPlace>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::PanelOpacity,
        section: SectionId::Layout,
        place: RowPlace::on(PageId::Panels),
        label: key!("settings-panel-opacity"),
        hint: Some(key!("settings-panel-opacity-hint")),
        shape: Shape::Number(NumberDecl {
            step: 5.0,
            min: 30.0,
            max: 100.0,
            unit: Some(key!("unit-percent-suffix")),
            ..COUNT
        }),
        element: Element::Slider,
    },
    Decl {
        field: FieldId::BarSize,
        section: SectionId::Layout,
        place: RowPlace::in_group(PageId::Panels, key!("settings-group-toolbar")),
        label: key!("settings-bar-size"),
        hint: None,
        shape: Shape::Number(NumberDecl {
            quantity: Quantity::Plain,
            number: NumberKind::Real,
            min: 20.0,
            max: 48.0,
            step: 2.0,
            special: None,
            unit: Some(key!("unit-pt-suffix")),
        }),
        element: Element::Slider,
    },
    Decl {
        field: FieldId::BarLines,
        section: SectionId::Layout,
        place: RowPlace::in_group(PageId::Panels, key!("settings-group-toolbar")),
        label: key!("settings-bar-lines"),
        hint: None,
        shape: Shape::Choice(items_of::<BarLines>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::BarAlign,
        section: SectionId::Layout,
        place: RowPlace::in_group(PageId::Panels, key!("settings-group-toolbar")),
        label: key!("settings-bar-align"),
        hint: None,
        shape: Shape::Choice(items_of::<BarAlign>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::BarOpacity,
        section: SectionId::Layout,
        place: RowPlace::in_group(PageId::Panels, key!("settings-group-toolbar")),
        label: key!("settings-bar-opacity"),
        hint: None,
        shape: Shape::Number(NumberDecl {
            step: 5.0,
            min: 30.0,
            max: 100.0,
            unit: Some(key!("unit-percent-suffix")),
            ..COUNT
        }),
        element: Element::Slider,
    },
    Decl {
        field: FieldId::BarCaptions,
        section: SectionId::Layout,
        place: RowPlace::in_group(PageId::Panels, key!("settings-group-toolbar")),
        label: key!("settings-bar-group-names"),
        hint: None,
        shape: Shape::Switch,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::BarSets,
        section: SectionId::Layout,
        place: RowPlace::in_group(PageId::Panels, key!("settings-group-bar-buttons")),
        label: key!("settings-bar-buttons"),
        hint: Some(key!("settings-bar-drag-hint")),
        shape: Shape::Panel,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::StartWith,
        section: SectionId::General,
        place: RowPlace::on(PageId::FilesAndWork),
        label: key!("settings-open-last"),
        hint: Some(key!("settings-open-last-hint")),
        shape: Shape::Switch,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::StartScreen,
        section: SectionId::General,
        place: RowPlace::on(PageId::FilesAndWork),
        label: key!("settings-show-start"),
        hint: Some(key!("settings-show-start-hint")),
        shape: Shape::Switch,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::LengthDecimals,
        section: SectionId::General,
        place: RowPlace::on(PageId::General),
        label: key!("settings-length-decimals"),
        hint: Some(key!("settings-decimals-hint")),
        shape: Shape::Number(NumberDecl { min: 0.0, max: 6.0, ..COUNT }),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::AngleDecimals,
        section: SectionId::General,
        place: RowPlace::on(PageId::General),
        label: key!("settings-angle-decimals"),
        hint: Some(key!("settings-decimals-hint")),
        shape: Shape::Number(NumberDecl { min: 0.0, max: 6.0, ..COUNT }),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::RecentLimit,
        section: SectionId::General,
        place: RowPlace::on(PageId::FilesAndWork),
        label: key!("settings-recent-limit"),
        hint: None,
        shape: Shape::Number(NumberDecl { min: 1.0, max: 50.0, ..COUNT }),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::Autosave,
        section: SectionId::General,
        place: RowPlace::on(PageId::FilesAndWork),
        label: key!("settings-autosave"),
        hint: Some(key!("settings-autosave-hint")),
        shape: Shape::Number(NumberDecl {
            unit: Some(key!("unit-seconds")),
            step: 30.0,
            special: Some(Special { at: 0.0, label: key!("settings-autosave-off") }),
            min: 0.0,
            max: 3600.0,
            ..COUNT
        }),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::UndoCap,
        section: SectionId::General,
        place: RowPlace::on(PageId::FilesAndWork),
        label: key!("settings-undo-cap"),
        hint: Some(key!("settings-undo-cap-hint")),
        shape: Shape::Number(NumberDecl { min: 1.0, max: 500.0, ..COUNT }),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::ImportAsk,
        section: SectionId::General,
        place: RowPlace::on(PageId::FilesAndWork),
        label: key!("settings-import-ask"),
        hint: Some(key!("settings-import-ask-hint")),
        shape: Shape::Switch,
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::Engine,
        section: SectionId::Graphics,
        place: RowPlace::on(PageId::System),
        label: key!("settings-engine"),
        hint: Some(key!("settings-msaa-restart")),
        shape: Shape::Choice(items_of::<Engine>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::Adapter,
        section: SectionId::Graphics,
        place: RowPlace::on(PageId::System),
        label: key!("settings-graphics-adapter"),
        hint: Some(key!("settings-graphics-next-start")),
        shape: Shape::Panel,
        element: Element::Own,
    },
    Decl {
        field: FieldId::Antialiasing,
        section: SectionId::Graphics,
        place: RowPlace::on(PageId::System),
        label: key!("settings-msaa"),
        hint: Some(key!("settings-msaa-restart")),
        shape: Shape::Choice(items_of::<Samples>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::MeshDensity,
        section: SectionId::General,
        place: RowPlace::on(PageId::System),
        label: key!("settings-mesh-density"),
        hint: Some(key!("settings-mesh-density-hint")),
        shape: Shape::Choice(items_of::<MeshDensity>),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::KernelThreads,
        section: SectionId::General,
        place: RowPlace::on(PageId::System),
        label: key!("settings-kernel-threads"),
        hint: Some(key!("settings-kernel-threads-hint")),
        shape: Shape::Number(NumberDecl {
            special: Some(Special { at: 0.0, label: key!("settings-kernel-threads-auto") }),
            min: 0.0,
            max: 64.0,
            ..COUNT
        }),
        element: Element::OfKind,
    },
    Decl {
        field: FieldId::UpdateEvery,
        section: SectionId::Update,
        place: RowPlace::on(PageId::System),
        label: key!("settings-updates"),
        hint: Some(key!("settings-updates-hint")),
        shape: Shape::Choice(items_of::<UpdateEvery>),
        element: Element::Dropping,
    },
    Decl {
        field: FieldId::Profile,
        section: SectionId::General,
        place: RowPlace::on(PageId::System),
        label: key!("settings-profile"),
        hint: Some(key!("settings-profile-hint")),
        shape: Shape::Panel,
        element: Element::OfKind,
    },
];

/// The program's own row of `field`: a workbench that shows one of the program's own settings on its page registers
/// this row again with its place changed ([`crate::SettingsStore::register`] keeps one row per field).
#[must_use]
pub fn own_row(field: &FieldId) -> Option<SettingRow> {
    own_rows().into_iter().find(|row| row.field == *field)
}

/// The program's own rows, in the order of the window. A number row whose declared range is empty would be left out;
/// the check that every field has a row would see it.
#[must_use]
pub fn own_rows() -> Vec<SettingRow> {
    OWN_ROWS
        .iter()
        .filter_map(|decl| {
            let kind = match decl.shape {
                Shape::Number(number) => RowKind::Number(number.range()?),
                Shape::Choice(items) => RowKind::Choice(items()),
                Shape::Switch => RowKind::Switch,
                Shape::Language => RowKind::Language,
                Shape::Resource(kind) => RowKind::Resource(kind),
                Shape::Panel => RowKind::Panel,
            };
            Some(SettingRow {
                field: decl.field.clone(),
                section: decl.section.clone(),
                place: decl.place.clone(),
                label: decl.label,
                hint: decl.hint,
                kind,
                element: decl.element,
                factory: None,
            })
        })
        .collect()
}

impl NumberDecl {
    /// The range of the row.
    fn range(self) -> Option<RowRange> {
        let range = Range::new(self.min..=self.max)?;
        let spec = ValueSpec { quantity: self.quantity, range, number: self.number, zero: ZeroRule::Takes };
        Some(RowRange { spec, step: self.step, special: self.special, unit: self.unit })
    }
}

/// A row of a workbench's own field as the workbench declares it: a tool default (the length a fresh extrusion
/// starts with) or a choice of the workbench, with the value it holds until the person sets it.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkbenchRow {
    /// The field.
    pub field: WorkbenchField,
    /// Where it stands in the window: on its workbench's page, or on a page of the program's own the map of the
    /// settings names (the snapping of a sketch).
    pub place: RowPlace,
    /// The catalogue key of its name.
    pub label: Key,
    /// The catalogue key of a line saying what it does, when it has one.
    pub hint: Option<Key>,
    /// How it is drawn and judged.
    pub kind: RowKind,
    /// The element it is drawn by.
    pub element: Element,
    /// The value it holds until the person sets it: a number of the row's range, a code of its choice, a switch.
    pub factory: SettingValue,
}

/// THE ROW OF A WORKBENCH'S OWN FIELD: the factory value judged before the row exists by the one judge every change of
/// the field passes ([`ChangeRefused`] as [`crate::SettingsStore::apply`] answers it), so a tool default out of its own
/// range, or a default the field could never be set to, is never offered. A workbench builds its rows with it and
/// registers them with the store.
///
/// # Errors
///
/// A name that is not a code ([`ChangeRefused::NotACode`]): a tool refers to a setting by its code, and a row it cannot
/// refer to would be shown and kept and never read. The refusal of the factory value by the row: out of range, a code
/// no choice of the row has, a value of another kind; a row of a language or a resource, which a workbench's record
/// does not hold.
pub fn workbench_row(row: WorkbenchRow) -> Result<SettingRow, ChangeRefused> {
    if qymcad_value::Code::new(&row.field.name).is_err() {
        return Err(ChangeRefused::NotACode { name: row.field.name });
    }
    let made = SettingRow {
        section: SectionId::Workbench(row.field.bench.clone()),
        field: FieldId::Workbench { bench: row.field.bench, name: row.field.name },
        place: row.place,
        label: row.label,
        hint: row.hint,
        kind: row.kind,
        element: row.element,
        factory: None,
    };
    workbench_stored(&made, row.factory.clone())?;
    Ok(SettingRow { factory: Some(row.factory), ..made })
}

/// THE ROW OF THE PANELS OF AN ADD-ON, on its page: a tick for each of its panels, shown or hidden in the window, and
/// their places kept apart from the program's. Registered by the program while the add-on is on and has panels.
#[must_use]
pub fn add_on_places_row(add_on: WorkbenchCode) -> SettingRow {
    SettingRow {
        field: FieldId::AddOnPlaces(add_on.clone()),
        section: SectionId::Layout,
        place: RowPlace::on(PageId::AddOn(add_on)),
        label: key!("settings-addon-panels"),
        hint: Some(key!("settings-addon-panels-hint")),
        kind: RowKind::Panel,
        element: Element::OfKind,
        factory: None,
    }
}

/// A field of a workbench's record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkbenchField {
    /// The workbench.
    pub bench: WorkbenchCode,
    /// The field's name in its record: a code (`[a-z0-9][a-z0-9-]*`), the one a tool refers to it by.
    pub name: String,
}
