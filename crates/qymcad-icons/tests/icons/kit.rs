//! What the ported checks of the icon themes share and the crate's checks do not have yet: a fresh folder under the
//! build's scratch folder, a file put into it, every file under a folder as it lies (leftovers included), a ZIP archive
//! written as given (a path that climbs, a size its directory lies about), and the default theme as the shelf takes a
//! built-in one.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use qymcad_home::{BuiltIn, Folder, Home, ResourceBytes, ResourceId, ResourceKind, ResourceName};
use qymcad_icons::{DEFAULT_THEME, IconId};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// A fresh empty folder for one check, under the build's scratch folder; the process id keeps two runs apart.
pub(crate) fn fresh_folder(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("qymcad-checks")
        .join(format!("icons-ported-{name}-{}", std::process::id()));
    let _gone = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("the scratch folder is made");
    root
}

/// Write `bytes` at `path` inside `root`, making the folders on the way.
pub(crate) fn put(root: &Path, path: &str, bytes: &[u8]) {
    let file = root.join(path);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).expect("the folders of the file are made");
    }
    std::fs::write(&file, bytes).expect("the file is written");
}

/// The person's folder of icon themes in `home`.
pub(crate) fn themes_folder(home: &Home) -> PathBuf {
    home.folder(Folder::Resource(ResourceKind::IconTheme))
}

/// Every file under `root` by path inside it, leftovers and temporary files included: what lies on the disk, not
/// what a reader takes.
pub(crate) fn every_file_under(root: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("the folder is listed") {
            let path = entry.expect("the entry is read").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let inside = path.strip_prefix(root).expect("the file is under the root");
                found.insert(inside.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found
}

/// One entry of an archive written as given.
pub(crate) struct RawEntry<'a> {
    /// The path, unchecked.
    pub path: &'a str,
    /// The content.
    pub data: &'a [u8],
    /// How it is stored.
    pub method: CompressionMethod,
}

/// A ZIP archive of `entries` as given and unsealed: no path or size is checked, so a check hands the reader what the
/// packager never writes.
pub(crate) fn raw_zip(entries: &[RawEntry<'_>]) -> Vec<u8> {
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for entry in entries {
        let options = SimpleFileOptions::default().compression_method(entry.method);
        writer.start_file(entry.path, options).expect("the entry is started");
        writer.write_all(entry.data).expect("the entry is written");
    }
    writer.finish().expect("the archive is finished").into_inner()
}

/// A default theme drawing every icon, as the shelf takes a built-in theme: the place of the built-in themes on a shelf
/// read from a home, so a theme of the person's that takes the default id meets one.
pub(crate) fn default_built_in() -> BuiltIn {
    BuiltIn {
        name: ResourceName::new(DEFAULT_THEME).expect("the default id is a name"),
        bytes: ResourceBytes::Folder(crate::themes::theme_files(DEFAULT_THEME, IconId::ALL)),
    }
}

/// The id of a theme.
pub(crate) fn id(text: &str) -> ResourceId {
    ResourceId::new(text).expect("the id is good")
}
