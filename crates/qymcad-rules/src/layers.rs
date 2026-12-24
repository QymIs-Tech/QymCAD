//! The layer table of the workspace as data: every crate, its layer, its order inside the resources layer and its
//! kind. A crate may depend on a crate of a lower layer only; inside the resources layer the order is `qymcad-home`
//! -> `qymcad-settings` -> the rest, because settings owns the choice enums the others read.

/// The order of a crate inside its layer. Only the resources layer has one; every other crate stands alone, and a
/// crate standing alone may not depend on a crate of its own layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Within {
    /// No order inside the layer: a dependency on the same layer is refused.
    Alone,
    /// The first of the resources layer: the home folders.
    ResourcesHome,
    /// The second of the resources layer: the settings, whose choice enums the rest reads.
    ResourcesSettings,
    /// The rest of the resources layer, which may read home and settings but not each other.
    ResourcesRest,
}

impl Within {
    /// Whether a crate at this order may depend on a crate of the same layer at `other`.
    #[must_use]
    pub fn may_read(self, other: Within) -> bool {
        self != Within::Alone && other != Within::Alone && other < self
    }
}

/// What a crate is, for the rules that bind one kind of crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A module of layers 0-7: no interface toolkit, no words.
    Module,
    /// A workbench of layer 8: sees the modules below it, but for the session.
    Workbench,
    /// An interface crate of layer 9, drawn with egui.
    Interface,
    /// The program, layer 10.
    App,
    /// A development crate: the harness and the rules.
    Dev,
}

/// One row of the layer table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrateRow {
    /// The package name.
    pub name: &'static str,
    /// The layer, 0 at the base.
    pub layer: u8,
    /// The order inside the layer.
    pub within: Within,
    /// What the crate is.
    pub kind: Kind,
}

const fn row(name: &'static str, layer: u8, kind: Kind) -> CrateRow {
    CrateRow { name, layer, within: Within::Alone, kind }
}

const fn resource(name: &'static str, within: Within) -> CrateRow {
    CrateRow { name, layer: 4, within, kind: Kind::Module }
}

/// The layer table of the workspace.
pub const LAYER_TABLE: [CrateRow; 52] = [
    row("qymcad-math", 0, Kind::Module),
    row("qymcad-threads", 0, Kind::Module),
    row("qymcad-phrase", 0, Kind::Module),
    row("qymcad-value", 1, Kind::Module),
    row("qymcad-curve2", 1, Kind::Module),
    row("qymcad-mesh", 1, Kind::Module),
    row("qymcad-solver", 2, Kind::Module),
    row("qymcad-meshfit", 2, Kind::Module),
    row("qymcad-kernel-port", 2, Kind::Module),
    row("qymcad-toolpath", 2, Kind::Module),
    row("qymcad-occt", 3, Kind::Module),
    row("qymcad-doc", 3, Kind::Module),
    row("qymcad-ops", 4, Kind::Module),
    row("qymcad-jobs", 4, Kind::Module),
    row("qymcad-rebuild", 4, Kind::Module),
    row("qymcad-io", 4, Kind::Module),
    row("qymcad-compat", 4, Kind::Module),
    row("qymcad-cam", 4, Kind::Module),
    resource("qymcad-home", Within::ResourcesHome),
    resource("qymcad-settings", Within::ResourcesSettings),
    resource("qymcad-words", Within::ResourcesRest),
    resource("qymcad-help", Within::ResourcesRest),
    resource("qymcad-scheme", Within::ResourcesRest),
    resource("qymcad-post", Within::ResourcesRest),
    resource("qymcad-tooling", Within::ResourcesRest),
    resource("qymcad-icons", Within::ResourcesRest),
    resource("qymcad-fonts", Within::ResourcesRest),
    resource("qymcad-library", Within::ResourcesRest),
    resource("qymcad-diag", Within::ResourcesRest),
    resource("qymcad-update", Within::ResourcesRest),
    row("qymcad-view", 5, Kind::Module),
    row("qymcad-scene", 5, Kind::Module),
    row("qymcad-pick", 5, Kind::Module),
    row("qymcad-select", 5, Kind::Module),
    row("qymcad-notice", 5, Kind::Module),
    row("qymcad-raster", 5, Kind::Module),
    row("qymcad-session", 6, Kind::Module),
    row("qymcad-tree", 6, Kind::Module),
    row("qymcad-tool", 7, Kind::Module),
    row("qymcad-plugin-host", 7, Kind::Module),
    row("qymcad-plugin-sdk", 7, Kind::Module),
    row("qymcad-sketch", 8, Kind::Workbench),
    row("qymcad-part", 8, Kind::Workbench),
    row("qymcad-assembly", 8, Kind::Workbench),
    row("qymcad-machining", 8, Kind::Workbench),
    row("qymcad-gpu", 9, Kind::Interface),
    row("qymcad-shell", 9, Kind::Interface),
    row("qymcad-ui", 9, Kind::Interface),
    row("qymcad-viewport", 9, Kind::Interface),
    row("qymcad", 10, Kind::App),
    row("qymcad-harness", 11, Kind::Dev),
    row("qymcad-rules", 11, Kind::Dev),
];

/// The crates one crate may depend on inside its own layer, besides the resources order of [`Within`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SameLayerSight {
    /// The depending crate.
    pub name: &'static str,
    /// The crates of its own layer it may depend on.
    pub sees: &'static [&'static str],
}

/// The allowed dependencies inside one layer: the math refuses in phrases, the threads take over the work their helpers
/// counted, curves and meshes read values, the mesh fit
/// answers in kernel types, the rebuild translates the operations and runs on the job runner, the bundle reader brings
/// an older document to the current schema through the compatibility steps, the data of the machining names the
/// controller of a setup by the id of its resource and keeps its templates of operations as a library of records,
/// icons are coloured by the scheme, the plugin host adapts plugins to the tool contract. No other edge inside a layer
/// is allowed.
pub const SAME_LAYER_SIGHT: [SameLayerSight; 13] = [
    SameLayerSight { name: "qymcad-math", sees: &["qymcad-phrase"] },
    SameLayerSight { name: "qymcad-threads", sees: &["qymcad-phrase", "qymcad-math"] },
    SameLayerSight { name: "qymcad-curve2", sees: &["qymcad-value"] },
    SameLayerSight { name: "qymcad-mesh", sees: &["qymcad-value"] },
    SameLayerSight { name: "qymcad-meshfit", sees: &["qymcad-kernel-port"] },
    SameLayerSight { name: "qymcad-rebuild", sees: &["qymcad-ops", "qymcad-jobs"] },
    SameLayerSight { name: "qymcad-icons", sees: &["qymcad-scheme"] },
    SameLayerSight { name: "qymcad-pick", sees: &["qymcad-select", "qymcad-view", "qymcad-scene"] },
    SameLayerSight { name: "qymcad-raster", sees: &["qymcad-scene", "qymcad-view"] },
    SameLayerSight { name: "qymcad-io", sees: &["qymcad-home", "qymcad-compat"] },
    SameLayerSight { name: "qymcad-cam", sees: &["qymcad-home", "qymcad-tooling"] },
    SameLayerSight { name: "qymcad-viewport", sees: &["qymcad-ui"] },
    SameLayerSight { name: "qymcad-plugin-host", sees: &["qymcad-tool"] },
];

/// The crates of its own layer a crate may depend on by [`SAME_LAYER_SIGHT`]; none for a crate the list does not name.
#[must_use]
pub fn sight_in_layer(name: &str) -> &'static [&'static str] {
    SAME_LAYER_SIGHT.iter().find(|sight| sight.name == name).map_or(&[], |sight| sight.sees)
}

/// The highest layer that may not see the interface toolkit nor the words.
pub(crate) const LAST_TOOLKIT_FREE_LAYER: u8 = 8;

/// The modules below it a workbench may not depend on: the session, whose doors reach a workbench only through the
/// operations' door traits (`OpDoor`, `ClipDoor`, `DerivedFacts`), so a tool never holds the session. Every other
/// module of a lower layer is in its sight (the values, the notices, the overlays of a ghost included); the kernel
/// implementation and the words are refused by their own rules.
pub(crate) const WORKBENCH_BLIND: [&str; 1] = ["qymcad-session"];

/// The only crates that may depend on the kernel implementation.
pub(crate) const KERNEL_USERS: [&str; 2] = ["qymcad", "qymcad-harness"];

/// The kernel implementation crate.
pub(crate) const KERNEL_CRATE: &str = "qymcad-occt";

/// The words crate, which no crate of layers 0-8 may depend on: modules return phrases, the interface says them.
pub(crate) const WORDS_CRATE: &str = "qymcad-words";

/// The external crates of the interface toolkit, by name prefix.
pub(crate) const TOOLKIT_PREFIXES: [&str; 3] = ["egui", "eframe", "wgpu"];

/// The row of a crate, or `None` when the table does not list it.
#[must_use]
pub fn row_of(name: &str) -> Option<CrateRow> {
    LAYER_TABLE.iter().copied().find(|row| row.name == name)
}
