//! WHERE A FILE CHOOSER OPENS, whether the document is still a blank slate, and the name the window is titled by:
//! facts of the open document's file state the window asks before it puts something up.
//!
//! A chooser opens where the person's work is: Save As in the folder of the document's file with its file name; an
//! export in the folder the last export of THIS document went to, else the document's folder - the folder of an
//! export is never offered to another document, whose files live elsewhere; a template in the folder of templates.
//! Opening and importing leave the folder to the system: the file wanted is rarely beside the document open now. A
//! document never saved offers no folder: there is none a person could find again.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use qymcad_home::{FileStem, Folder, ResourceKind};

use crate::autosave::Dirty;
use crate::view::SessionView;

/// What a file chooser is put up for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChooserFor {
    /// A document to open.
    Open,
    /// The file the document is saved under.
    SaveAs,
    /// A file brought into the document.
    Import,
    /// A file the bodies are written into, with the extension of its format.
    Export {
        /// The extension the format writes first (`step`).
        extension: String,
        /// The name it is offered under, when what is written is one component or one sketch: the names of the path
        /// to it joined by `_` (`Torso_Head_Ear`); `None` for the whole document, offered under the document's name.
        stem: Option<FileStem>,
    },
    /// A folder several files are written into.
    ExportFolder,
    /// A template a new document starts from.
    Template,
}

/// Where a chooser starts: its folder and the file name it offers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChooserStart {
    /// The folder; `None` leaves it to the system.
    pub folder: Option<PathBuf>,
    /// The file name offered; `None` offers none.
    pub file_name: Option<String>,
}

/// Whether the open document is still a blank slate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slate {
    /// Nothing built, nothing brought in, no file: what the start screen may stand over.
    Blank,
    /// It holds work, or a file.
    Holds,
}

/// The name of the document as the title of the window carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocName {
    /// Never saved: no name is invented ("Document 1" would be a name nobody finds on the disk).
    Unnamed,
    /// The stem of its file: `Filter-v2`, never `Filter-v2.qcad` - the extension says nothing to whoever looks for
    /// their part among four windows, and a title bar is cut from the right.
    File(String),
}

/// WHAT THE WINDOW IS TITLED BY: which document it holds, and whether it holds work not saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocTitle {
    /// The name.
    pub name: DocName,
    /// Whether work is not saved.
    pub dirty: Dirty,
}

impl SessionView<'_> {
    /// THE TITLE OF THE DOCUMENT for the window.
    #[must_use]
    pub fn title(&self) -> DocTitle {
        let name = self.file().path.as_deref().map_or(DocName::Unnamed, |path| DocName::File(stem_of(path)));
        DocTitle { name, dirty: self.dirty() }
    }

    /// WHERE A CHOOSER FOR `wanted` OPENS for the open document.
    #[must_use]
    pub fn chooser_start(&self, wanted: ChooserFor) -> ChooserStart {
        let file = self.file();
        let path = file.path.as_deref();
        let own_folder = || path.and_then(folder_of);
        match wanted {
            ChooserFor::Open | ChooserFor::Import => ChooserStart::default(),
            ChooserFor::SaveAs => ChooserStart {
                folder: own_folder(),
                file_name: path.and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned()),
            },
            ChooserFor::Export { extension, stem } => ChooserStart {
                folder: file.export_folder.clone().or_else(own_folder),
                file_name: match stem {
                    Some(stem) => Some(stem.with_extension(&extension)),
                    None => {
                        path.and_then(Path::file_stem).map(|stem| format!("{}.{extension}", stem.to_string_lossy()))
                    }
                },
            },
            ChooserFor::ExportFolder => {
                ChooserStart { folder: file.export_folder.clone().or_else(own_folder), file_name: None }
            }
            ChooserFor::Template => ChooserStart {
                folder: Some(self.home().folder(Folder::Resource(ResourceKind::Template))),
                file_name: None,
            },
        }
    }

    /// WHETHER THE DOCUMENT IS A BLANK SLATE: no node on the timeline, no file brought in, no file of its own. A body
    /// brought in counts as work: a mesh comes with no node.
    #[must_use]
    pub fn slate(&self) -> Slate {
        let doc = self.doc();
        let empty = doc.timeline().in_order().next().is_none() && doc.sources().is_empty();
        if empty && self.file().path.is_none() { Slate::Blank } else { Slate::Holds }
    }
}

/// The folder a file lies in; none for a bare file name.
fn folder_of(path: &Path) -> Option<PathBuf> {
    path.parent().filter(|folder| folder.as_os_str() != OsStr::new("")).map(Path::to_path_buf)
}

/// The stem of a file's name, a path of either system taken apart by both separators: a path written on one system is
/// read on another, and the stem a person sees must not depend on which.
fn stem_of(path: &Path) -> String {
    let text = path.to_string_lossy();
    let file = text.rsplit(['/', '\\']).next().unwrap_or(&text);
    file.rsplit_once('.').map_or(file, |split| split.0).to_owned()
}
