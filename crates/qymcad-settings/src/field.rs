//! The names of the settings: the record a row writes ([`SectionId`]) and the setting it is ([`FieldId`]), named by
//! what each is, never by its words.

use crate::layout::WorkbenchCode;

/// A record of the settings: what a row writes. The window lists pages ([`PageId`](crate::PageId)), where a person looks for a
/// setting, not records.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SectionId {
    /// Language, help, start, imports, autosave, cores, undo, recent files, the profile.
    General,
    /// Colour scheme, interface scale, icon themes.
    Appearance,
    /// Projection, shading, the cube, the mouse, picking, ghosts.
    Viewport,
    /// What the cursor and the handles snap to.
    Snap,
    /// The engine, antialiasing, the adapter.
    Graphics,
    /// The update check.
    Update,
    /// Where the panels stand and how the bars look.
    Layout,
    /// The keys.
    Hotkeys,
    /// The switches of the add-ons.
    AddOns,
    /// A workbench's own section.
    Workbench(WorkbenchCode),
}

impl SectionId {
    /// Every section of the program's own, in order.
    pub const OWN: [SectionId; 9] = [
        SectionId::General,
        SectionId::Appearance,
        SectionId::Viewport,
        SectionId::Snap,
        SectionId::Graphics,
        SectionId::Update,
        SectionId::Layout,
        SectionId::Hotkeys,
        SectionId::AddOns,
    ];
}

/// A setting, named by what it is, never by its words.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[expect(missing_docs, reason = "each variant is the field of the section record of the same name")]
pub enum FieldId {
    Language,
    HelpLanguage,
    HelpOpens,
    StartWith,
    StartScreen,
    ImportAsk,
    Autosave,
    KernelThreads,
    MeshDensity,
    UndoCap,
    RecentLimit,
    /// The decimals a length is shown with.
    LengthDecimals,
    /// The decimals an angle is shown with.
    AngleDecimals,
    Scheme,
    UiScale,
    Icons,
    Projection,
    Shading,
    ModelEdges,
    Viewcube,
    GizmoSize,
    Mouse,
    ZoomAt,
    ZoomEditing,
    OrbitAbout,
    Pick,
    Ghost,
    FieldOfView,
    SnapInference,
    GridStep,
    TurnStep,
    Engine,
    Antialiasing,
    /// The adapter: a field of the machine state, drawn among the graphics rows.
    Adapter,
    UpdateEvery,
    Places,
    BarSize,
    BarLines,
    BarAlign,
    ToolBar,
    BarOpacity,
    PanelOpacity,
    BarCaptions,
    BarSets,
    Hotkeys,
    /// The switches of every add-on: one panel row on the page of the add-ons.
    AddOns,
    /// The places of the panels of one add-on, kept apart from the places of the program's and the CAD's panels: a
    /// panel row of ticks on the add-on's page.
    AddOnPlaces(WorkbenchCode),
    /// The whole record as a file: exported, or imported all at once.
    Profile,
    /// A field of a workbench's own record, by the name the workbench gives it.
    Workbench {
        /// The workbench.
        bench: WorkbenchCode,
        /// The field's name in its record.
        name: String,
    },
}
