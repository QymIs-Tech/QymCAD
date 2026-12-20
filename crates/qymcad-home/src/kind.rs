//! The kinds of resource a person brings, and how each lies in its folder: which files are one, whether a folder is
//! one, and whether sub-folders are categories.
//!
//! One table, read by the shelf that loads a kind, by the shelf that saves one and by the watcher that notices a
//! change, so the three never disagree about which file belongs to which kind.

use serde::{Deserialize, Serialize};

/// A kind of file a person brings and chooses without rebuilding the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ResourceKind {
    /// A colour scheme (`.ron`).
    Scheme,
    /// An icon theme: a folder of SVG files with a manifest, or the same packed into one `.qicons` file.
    IconTheme,
    /// A document template (`.qcad`): an ordinary document a new one starts from.
    Template,
    /// A standard part of the parts library (`.qpart`), in a tree of category folders.
    LibraryPart,
    /// The description of a category of the parts library (`category.ron` inside the category's folder).
    LibraryCategory,
    /// A font file for the text of sketches.
    Font,
    /// A settings profile exported to move settings to another machine (`.ron`).
    SettingsProfile,
    /// A dictionary of the interface: a folder per language.
    Dictionary,
    /// The description of a controller a machining add-on writes G-code for (`.ron`): its dialect as data and block
    /// templates, read by `qymcad-post`.
    Controller,
    /// A machine profile of a machining add-on (`.ron`).
    Machine,
    /// A library of cutters of a machining add-on (`.ron`): cutters with their sizes, read by `qymcad-tooling`.
    ToolLibrary,
    /// A library of holders of a machining add-on (`.ron`): holders by their steps, read by `qymcad-tooling`.
    HolderLibrary,
    /// A library of materials of a machining add-on (`.ron`): materials with their cutting data, read by
    /// `qymcad-tooling`.
    MaterialLibrary,
    /// A library of templates of operations of a machining add-on (`.ron`): operations with their cutters and values,
    /// no geometry, read by `qymcad-cam`.
    OpTemplate,
}

/// Which entries of a kind's folder are resources of that kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryRule {
    /// Files with one of these extensions (compared without case); the first is the one a saved file gets.
    Files {
        /// The extensions, without the dot.
        extensions: &'static [&'static str],
    },
    /// Files with one of these extensions, or folders: a folder is one resource with all the files inside it.
    FilesOrFolders {
        /// The extensions of the packed form, without the dot.
        extensions: &'static [&'static str],
        /// Extensions a person gives the packed form by mistake (a theme zipped by hand as `.zip`): such a file is
        /// refused with words naming the extension wanted, not passed over in silence.
        mistaken: &'static [&'static str],
    },
    /// Folders only: each folder is one resource.
    Folders,
    /// One file of exactly this name inside a category folder; the resource is the folder it describes.
    Named {
        /// The file name.
        name: &'static str,
    },
}

/// Whether sub-folders of a kind's folder are categories to descend into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    /// Only the entries directly in the folder.
    Flat,
    /// Sub-folders are categories, and resources lie at any depth below them.
    Nested,
}

impl ResourceKind {
    /// Every kind, in the order the program lists them.
    pub const ALL: [ResourceKind; 14] = [
        ResourceKind::Scheme,
        ResourceKind::IconTheme,
        ResourceKind::Template,
        ResourceKind::LibraryPart,
        ResourceKind::LibraryCategory,
        ResourceKind::Font,
        ResourceKind::SettingsProfile,
        ResourceKind::Dictionary,
        ResourceKind::Controller,
        ResourceKind::Machine,
        ResourceKind::ToolLibrary,
        ResourceKind::HolderLibrary,
        ResourceKind::MaterialLibrary,
        ResourceKind::OpTemplate,
    ];

    /// The folder of this kind under the program's folder, `/`-separated. The names are the ones a person's files
    /// already lie under; renaming one would hide what they hold.
    #[must_use]
    pub const fn subfolder(self) -> &'static str {
        match self {
            ResourceKind::Scheme => "schemes",
            ResourceKind::IconTheme => "icon_themes",
            ResourceKind::Template => "templates",
            ResourceKind::LibraryPart | ResourceKind::LibraryCategory => "library/parts",
            ResourceKind::Font => "fonts",
            ResourceKind::SettingsProfile => "profiles",
            ResourceKind::Dictionary => "dictionaries",
            ResourceKind::Controller => "controllers",
            ResourceKind::Machine => "machines",
            ResourceKind::ToolLibrary => "cam/tools",
            ResourceKind::HolderLibrary => "cam/holders",
            ResourceKind::MaterialLibrary => "cam/materials",
            ResourceKind::OpTemplate => "cam/templates",
        }
    }

    /// Which entries of the folder are resources of this kind.
    #[must_use]
    pub const fn entries(self) -> EntryRule {
        match self {
            ResourceKind::Scheme
            | ResourceKind::SettingsProfile
            | ResourceKind::Controller
            | ResourceKind::Machine
            | ResourceKind::ToolLibrary
            | ResourceKind::HolderLibrary
            | ResourceKind::MaterialLibrary
            | ResourceKind::OpTemplate => EntryRule::Files { extensions: &["ron"] },
            ResourceKind::IconTheme => EntryRule::FilesOrFolders { extensions: &["qicons"], mistaken: &["zip"] },
            ResourceKind::Template => EntryRule::Files { extensions: &["qcad"] },
            ResourceKind::LibraryPart => EntryRule::Files { extensions: &["qpart"] },
            ResourceKind::LibraryCategory => EntryRule::Named { name: "category.ron" },
            ResourceKind::Font => EntryRule::Files { extensions: &["ttf", "otf", "ttc"] },
            ResourceKind::Dictionary => EntryRule::Folders,
        }
    }

    /// Whether sub-folders are categories. Only the parts library is a tree; in every other folder a sub-folder is
    /// either a resource itself or not looked at.
    #[must_use]
    pub const fn depth(self) -> Depth {
        match self {
            ResourceKind::LibraryPart | ResourceKind::LibraryCategory => Depth::Nested,
            ResourceKind::Scheme
            | ResourceKind::IconTheme
            | ResourceKind::Template
            | ResourceKind::Font
            | ResourceKind::SettingsProfile
            | ResourceKind::Dictionary
            | ResourceKind::Controller
            | ResourceKind::Machine
            | ResourceKind::ToolLibrary
            | ResourceKind::HolderLibrary
            | ResourceKind::MaterialLibrary
            | ResourceKind::OpTemplate => Depth::Flat,
        }
    }

    /// Whether the portable folder beside the program replaces the person's folder for this kind. Only the parts
    /// library moves with the program: a library on a stick travels with the program that reads it, while settings
    /// and schemes belong to the person at the machine.
    #[must_use]
    pub const fn travels(self) -> bool {
        matches!(self, ResourceKind::LibraryPart | ResourceKind::LibraryCategory)
    }
}

impl EntryRule {
    /// The extensions of the files of this rule, without the dot, the one a saved file gets first; none for a rule of
    /// folders or of one named file.
    #[must_use]
    pub const fn file_extensions(self) -> &'static [&'static str] {
        match self {
            EntryRule::Files { extensions } | EntryRule::FilesOrFolders { extensions, .. } => extensions,
            EntryRule::Folders | EntryRule::Named { .. } => &[],
        }
    }

    /// The extension a saved file of this rule gets; none for a rule of folders or of one named file.
    #[must_use]
    pub const fn save_extension(self) -> Option<&'static str> {
        match self.file_extensions().first() {
            Some(first) => Some(*first),
            None => None,
        }
    }

    /// Whether a file name is a resource under this rule.
    #[must_use]
    pub fn takes_file(self, file_name: &str) -> bool {
        match self {
            EntryRule::Files { extensions } | EntryRule::FilesOrFolders { extensions, .. } => {
                has_extension(file_name, extensions)
            }
            EntryRule::Named { name } => file_name.eq_ignore_ascii_case(name),
            EntryRule::Folders => false,
        }
    }

    /// Whether a file name carries an extension the rule names as a mistake for its own.
    #[must_use]
    pub(crate) fn mistakes_file(self, file_name: &str) -> bool {
        match self {
            EntryRule::FilesOrFolders { mistaken, .. } => has_extension(file_name, mistaken),
            EntryRule::Files { .. } | EntryRule::Named { .. } | EntryRule::Folders => false,
        }
    }

    /// Whether a folder is itself a resource under this rule.
    #[must_use]
    pub const fn takes_folder(self) -> bool {
        matches!(self, EntryRule::FilesOrFolders { .. } | EntryRule::Folders)
    }
}

/// Whether a file name has a stem and one of `extensions` (compared without case) after its last dot.
fn has_extension(file_name: &str, extensions: &[&str]) -> bool {
    file_name.rsplit_once('.').is_some_and(|(stem, extension)| {
        !stem.is_empty() && extensions.iter().any(|known| extension.eq_ignore_ascii_case(known))
    })
}
