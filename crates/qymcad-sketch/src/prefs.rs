//! The Sketch workbench's own record of the settings: what the settings keep for it under its code, with the factory
//! values a fresh install starts from. The one job owned here: the names of the fields and their factory values are
//! written once, so the rows of the settings window, the path-bar switches and the tools read one record.
//!
//! The settings store keeps a switch as a boolean, a number as a number and a choice as its code; the record is read
//! from them field by field ([`SketchPrefs::of`]), a choice by the one table of its codes ([`dim_text_code`]).

use qymcad_phrase::{Key, key};
use qymcad_pick::TextTurn;
use qymcad_settings::{
    ChangeRefused, ChoiceItem, Element, FieldId, PageId, RowKind, RowPlace, RowRange, SettingRow, SettingValue,
    StepWords, Switched, WorkbenchCode, WorkbenchField, WorkbenchRow, own_row, workbench_row,
};
use qymcad_tool::{Code, SettingRef, ToolSettings, WorkbenchId};
use qymcad_value::{NumberKind, Quantity, Range, ValueSpec, ZeroRule};

/// The factory size of the labels of dimensions, px: 13, the size the labels were drawn at.
const DIM_FONT_FACTORY: f64 = 13.0;
/// The smallest size of the labels of dimensions, px.
const DIM_FONT_LEAST: f64 = 8.0;
/// The largest size of the labels of dimensions, px.
const DIM_FONT_MOST: f64 = 32.0;
/// The factory distance of an offset of a contour, mm: 3, as the released program came.
const OFFSET_FACTORY: f64 = 3.0;
/// The shortest distance of an offset of a contour, mm: the released field's least.
const OFFSET_LEAST: f64 = 0.1;
/// The longest distance of an offset of a contour, mm: the released field's most.
const OFFSET_MOST: f64 = 500.0;
/// The step of the distance of an offset, mm: the released field's drag step.
const OFFSET_STEP: f64 = 0.2;

/// The record of the Sketch workbench in the settings. What the cursor snaps to and the step of the grid are no fields
/// of it: they are the settings' snap section (`qymcad_settings::SnappingSettings`), which the handles of every
/// workbench step by too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SketchPrefs {
    /// Whether ties (level, upright, square, point on an edge) are laid while drawing; only independent ones are
    /// laid, never over-defining. Factory on.
    pub auto_constraints: Switched,
    /// Whether the number of every point is shown beside it: off, a person drawing sees the shapes alone.
    pub point_numbers: Switched,
    /// Whether every point of a curve (its ends, centre, middle) is shown. Off by factory: a point of a curve shows
    /// only while the curve is under the pointer or selected, a point standing alone always, a point in a conflict
    /// always, and the points under the pointer while a tool is in hand as the targets of the snap.
    pub geometry_points: Switched,
    /// Whether the badges of the constraints are shown on the sheet; off, a badge shows only at the geometry under the
    /// pointer or selected. Factory on.
    pub show_constraints: Switched,
    /// Whether the dimensions are shown on the sheet; off, a dimension shows only at the geometry under the pointer
    /// or selected, selected itself, or in a conflict - as the badges of the constraints hide. Factory on.
    pub show_dimensions: Switched,
    /// Whether the label of a named dimension leads with its name (`w = 110`). Factory off.
    pub dim_name: Switched,
    /// Whether the label of a dimension set by a formula shows the formula (`2*w+10 = 110`). Factory off.
    pub dim_formula: Switched,
    /// The size of the labels of dimensions, px: taken from 8 to 32.
    pub dim_font: f64,
    /// How the text of a linear dimension is turned.
    pub dim_text: TextTurn,
    /// The distance an offset of a contour starts with, mm: taken from 0.1 to 500.
    pub offset_distance: f64,
    /// Whether a constraint tool stays in hand after it laid its constraint, for the next pair; off, it is put down
    /// and the select tool is in hand again. Factory off.
    pub keep_constraint_tool: Switched,
}

impl Default for SketchPrefs {
    fn default() -> SketchPrefs {
        SketchPrefs {
            auto_constraints: Switched::On,
            point_numbers: Switched::Off,
            geometry_points: Switched::Off,
            show_constraints: Switched::On,
            show_dimensions: Switched::On,
            dim_name: Switched::Off,
            dim_formula: Switched::Off,
            dim_font: DIM_FONT_FACTORY,
            dim_text: TextTurn::AlongLine,
            offset_distance: OFFSET_FACTORY,
            keep_constraint_tool: Switched::Off,
        }
    }
}

impl SketchPrefs {
    /// THE RECORD AS THE SETTINGS HOLD IT NOW for the workbench `bench`: each field as its row stands, its factory
    /// value where no row holds one of its kind. What the drawing of the sketch reads its labels and points by.
    #[must_use]
    pub fn of(settings: &ToolSettings, bench: &WorkbenchId) -> SketchPrefs {
        let factory = SketchPrefs::default();
        let at = |field: PrefField| Code::new(field.name()).ok().map(|name| SettingRef { bench: bench.clone(), name });
        let switch = |field, made| at(field).and_then(|at| settings.setting_switch(&at)).unwrap_or(made);
        let number = |field, made| at(field).and_then(|at| settings.setting_number(&at)).unwrap_or(made);
        let turn = at(PrefField::DimText)
            .and_then(|at| settings.setting_choice(&at).and_then(dim_text_of))
            .unwrap_or(factory.dim_text);
        SketchPrefs {
            auto_constraints: switch(PrefField::AutoConstraints, factory.auto_constraints),
            point_numbers: switch(PrefField::PointNumbers, factory.point_numbers),
            geometry_points: switch(PrefField::GeometryPoints, factory.geometry_points),
            show_constraints: switch(PrefField::ShowConstraints, factory.show_constraints),
            show_dimensions: switch(PrefField::ShowDimensions, factory.show_dimensions),
            dim_name: switch(PrefField::DimName, factory.dim_name),
            dim_formula: switch(PrefField::DimFormula, factory.dim_formula),
            dim_font: number(PrefField::DimFont, factory.dim_font),
            dim_text: turn,
            offset_distance: number(PrefField::OffsetDistance, factory.offset_distance),
            keep_constraint_tool: switch(PrefField::KeepConstraintTool, factory.keep_constraint_tool),
        }
    }
}

/// A field of [`SketchPrefs`], by the name the settings keep it under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PrefField {
    /// [`SketchPrefs::auto_constraints`].
    AutoConstraints,
    /// [`SketchPrefs::point_numbers`].
    PointNumbers,
    /// [`SketchPrefs::geometry_points`].
    GeometryPoints,
    /// [`SketchPrefs::show_constraints`].
    ShowConstraints,
    /// [`SketchPrefs::show_dimensions`].
    ShowDimensions,
    /// [`SketchPrefs::dim_name`].
    DimName,
    /// [`SketchPrefs::dim_formula`].
    DimFormula,
    /// [`SketchPrefs::dim_font`].
    DimFont,
    /// [`SketchPrefs::dim_text`].
    DimText,
    /// [`SketchPrefs::offset_distance`].
    OffsetDistance,
    /// [`SketchPrefs::keep_constraint_tool`].
    KeepConstraintTool,
}

impl PrefField {
    /// Every field, in the order of the settings window.
    pub const ALL: [PrefField; 11] = [
        PrefField::AutoConstraints,
        PrefField::PointNumbers,
        PrefField::GeometryPoints,
        PrefField::ShowConstraints,
        PrefField::ShowDimensions,
        PrefField::DimName,
        PrefField::DimFormula,
        PrefField::DimFont,
        PrefField::DimText,
        PrefField::OffsetDistance,
        PrefField::KeepConstraintTool,
    ];

    /// The name the settings keep the field under: the name of the field of the record.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            PrefField::AutoConstraints => "auto-constraints",
            PrefField::PointNumbers => "point-numbers",
            PrefField::GeometryPoints => "geometry-points",
            PrefField::ShowConstraints => "show-constraints",
            PrefField::ShowDimensions => "show-dimensions",
            PrefField::DimName => "dim-name",
            PrefField::DimFormula => "dim-formula",
            PrefField::DimFont => "dim-font",
            PrefField::DimText => "dim-text",
            PrefField::OffsetDistance => "offset-distance",
            PrefField::KeepConstraintTool => "keep-constraint-tool",
        }
    }

    /// The setting the field is in the record of the workbench `bench`: what a switch of the path bar held by the
    /// field names.
    #[must_use]
    pub fn setting(self, bench: &WorkbenchCode) -> FieldId {
        FieldId::Workbench { bench: bench.clone(), name: self.name().to_owned() }
    }
}

/// The rows of the Sketch's page of the settings window: the snapping of the program's own record and the ties laid
/// while drawing in the group "Snap" of this page, the numbers of the points, the points of the curves and the badges
/// of the constraints in "Display", the labels of the dimensions in "Dimensions". Each field of [`SketchPrefs`] has
/// its row here with its factory value; the snap, the ties and the badges are the same values the switches of the path
/// bar and of the panel set.
///
/// # Errors
///
/// A factory value its own row refuses: a fault of this table, said at the start.
pub fn settings_rows(bench: &WorkbenchCode) -> Result<Vec<SettingRow>, ChangeRefused> {
    let page = || PageId::Workbench(bench.clone());
    let mut rows = Vec::new();
    for field in [FieldId::SnapInference, FieldId::GridStep, FieldId::TurnStep] {
        if let Some(own) = own_row(&field) {
            rows.push(SettingRow { place: RowPlace::in_group(page(), key!("settings-group-snap")), ..own });
        }
    }
    let factory = SketchPrefs::default();
    let mut declared = switch_rows(&factory);
    declared.extend([
        PrefRow {
            field: PrefField::DimFont,
            group: key!("settings-group-dims"),
            label: key!("settings-dim-font"),
            hint: None,
            kind: RowKind::Number(dim_font_range().ok_or(ChangeRefused::WrongKind)?),
            element: Element::StepsAround(StepWords {
                less: key!("settings-dim-font-smaller"),
                more: key!("settings-dim-font-larger"),
            }),
            factory: SettingValue::Number(factory.dim_font),
        },
        PrefRow {
            field: PrefField::DimText,
            group: key!("settings-group-dims"),
            label: key!("settings-dim-text"),
            hint: None,
            kind: RowKind::Choice(vec![
                ChoiceItem {
                    code: dim_text_code(TextTurn::AlongLine),
                    label: key!("settings-dim-text-along"),
                    hint: None,
                },
                ChoiceItem { code: dim_text_code(TextTurn::Level), label: key!("settings-dim-text-level"), hint: None },
            ]),
            element: Element::OfKind,
            factory: SettingValue::Choice(dim_text_code(factory.dim_text).to_owned()),
        },
        PrefRow {
            field: PrefField::OffsetDistance,
            group: key!("settings-group-values"),
            label: key!("settings-default-offset"),
            hint: None,
            kind: RowKind::Number(offset_range().ok_or(ChangeRefused::WrongKind)?),
            element: Element::OfKind,
            factory: SettingValue::Number(factory.offset_distance),
        },
    ]);
    for row in declared {
        rows.push(workbench_row(WorkbenchRow {
            field: WorkbenchField { bench: bench.clone(), name: row.field.name().to_owned() },
            place: RowPlace::in_group(page(), row.group),
            label: row.label,
            hint: row.hint,
            kind: row.kind,
            element: row.element,
            factory: row.factory,
        })?);
    }
    Ok(rows)
}

/// The switch rows of the Sketch's page, each at its factory value: the ties laid while drawing in "Snap", the
/// numbers of the points, the points of the curves and the badges of the constraints in "Display", the name and the
/// formula of a dimension's label in "Dimensions", whether a constraint tool stays in hand in "Tools".
fn switch_rows(factory: &SketchPrefs) -> Vec<PrefRow> {
    let switch = SettingValue::Switch;
    vec![
        PrefRow {
            field: PrefField::AutoConstraints,
            group: key!("settings-group-snap"),
            label: key!("settings-auto-constrain"),
            hint: Some(key!("settings-auto-constrain-hint")),
            kind: RowKind::Switch,
            element: Element::OfKind,
            factory: switch(factory.auto_constraints),
        },
        PrefRow {
            field: PrefField::PointNumbers,
            group: key!("settings-group-display"),
            label: key!("settings-point-numbers"),
            hint: Some(key!("settings-point-numbers-hint")),
            kind: RowKind::Switch,
            element: Element::OfKind,
            factory: switch(factory.point_numbers),
        },
        PrefRow {
            field: PrefField::GeometryPoints,
            group: key!("settings-group-display"),
            label: key!("settings-geometry-points"),
            hint: Some(key!("settings-geometry-points-hint")),
            kind: RowKind::Switch,
            element: Element::OfKind,
            factory: switch(factory.geometry_points),
        },
        PrefRow {
            field: PrefField::ShowConstraints,
            group: key!("settings-group-display"),
            label: key!("sk-show-constraints"),
            hint: Some(key!("sk-show-constraints-hint")),
            kind: RowKind::Switch,
            element: Element::OfKind,
            factory: switch(factory.show_constraints),
        },
        PrefRow {
            field: PrefField::ShowDimensions,
            group: key!("settings-group-display"),
            label: key!("sk-show-dimensions"),
            hint: Some(key!("sk-show-dimensions-hint")),
            kind: RowKind::Switch,
            element: Element::OfKind,
            factory: switch(factory.show_dimensions),
        },
        PrefRow {
            field: PrefField::DimName,
            group: key!("settings-group-dims"),
            label: key!("settings-dim-name"),
            hint: Some(key!("settings-dim-name-hint")),
            kind: RowKind::Switch,
            element: Element::OfKind,
            factory: switch(factory.dim_name),
        },
        PrefRow {
            field: PrefField::DimFormula,
            group: key!("settings-group-dims"),
            label: key!("settings-dim-formula"),
            hint: Some(key!("settings-dim-formula-hint")),
            kind: RowKind::Switch,
            element: Element::OfKind,
            factory: switch(factory.dim_formula),
        },
        PrefRow {
            field: PrefField::KeepConstraintTool,
            group: key!("settings-group-tools"),
            label: key!("settings-keep-constraint-tool"),
            hint: Some(key!("settings-keep-constraint-tool-hint")),
            kind: RowKind::Switch,
            element: Element::OfKind,
            factory: switch(factory.keep_constraint_tool),
        },
    ]
}

/// A row of a field of [`SketchPrefs`] as the table declares it.
struct PrefRow {
    field: PrefField,
    group: Key,
    label: Key,
    hint: Option<Key>,
    kind: RowKind,
    element: Element,
    factory: SettingValue,
}

/// The sizes the labels of dimensions take, px: whole, 8 to 32, a step of one.
fn dim_font_range() -> Option<RowRange> {
    let range = Range::new(DIM_FONT_LEAST..=DIM_FONT_MOST)?;
    let spec = ValueSpec { quantity: Quantity::Count, range, number: NumberKind::Whole, zero: ZeroRule::Takes };
    Some(RowRange { spec, step: 1.0, special: None, unit: None })
}

/// The distances an offset of a contour starts with, mm: 0.1 to 500, as the released field took them.
fn offset_range() -> Option<RowRange> {
    let range = Range::new(OFFSET_LEAST..=OFFSET_MOST)?;
    let spec = ValueSpec { quantity: Quantity::Length, range, number: NumberKind::Real, zero: ZeroRule::Refused };
    Some(RowRange { spec, step: OFFSET_STEP, special: None, unit: None })
}

/// The code the settings keep a turn of the text of a dimension under: the name it is (de)serialised by.
fn dim_text_code(turn: TextTurn) -> &'static str {
    match turn {
        TextTurn::AlongLine => "along-line",
        TextTurn::Level => "level",
    }
}

/// The turn of the text a choice of the settings holds by its code ([`dim_text_code`]).
fn dim_text_of(code: &str) -> Option<TextTurn> {
    [TextTurn::AlongLine, TextTurn::Level].into_iter().find(|turn| dim_text_code(*turn) == code)
}
