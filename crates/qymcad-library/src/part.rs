//! A standard part of the library: a `.qpart` bundle shelved by its place in the category tree.
//!
//! The library does not open the bundle: the file crate reads its manifest, document and meshes when the part is shown
//! or inserted. Here a part is checked to be a bundle at all (the archive signature), named by its file stem and placed
//! by its folder, so a stray file in the library is rejected with words instead of failing at the insert.

use std::fmt;
use std::sync::Arc;

use qymcad_home::{Limits, Refusal, Resource, ResourceBytes, ResourceId, ResourceKind, ResourceName};
use qymcad_phrase::{DisplayName, Phrase, key};

/// The first bytes of a zip archive, which a `.qpart` and a `.qcad` bundle are.
pub(crate) const BUNDLE_SIGNATURE: &[u8] = b"PK\x03\x04";

/// The place of a category in the tree: its folder names from the top, empty for the top itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CategoryPath(Vec<String>);

impl CategoryPath {
    /// The top of the tree.
    #[must_use]
    pub fn top() -> CategoryPath {
        CategoryPath(Vec::new())
    }

    /// A path from `/`-separated folder names; empty text is the top. None when a part is empty, `.` or `..`.
    #[must_use]
    pub fn parse(text: &str) -> Option<CategoryPath> {
        if text.is_empty() {
            return Some(CategoryPath::top());
        }
        let parts: Vec<String> = text.split('/').map(str::to_owned).collect();
        let fit = parts.iter().all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains('\\'));
        fit.then_some(CategoryPath(parts))
    }

    /// The folder names from the top.
    #[must_use]
    pub fn parts(&self) -> &[String] {
        &self.0
    }

    /// The category one level up; none at the top.
    #[must_use]
    pub fn parent(&self) -> Option<CategoryPath> {
        let (_, up) = self.0.split_last()?;
        Some(CategoryPath(up.to_vec()))
    }

    /// The last folder name; none at the top.
    #[must_use]
    pub fn folder(&self) -> Option<&str> {
        self.0.last().map(String::as_str)
    }

    /// The category of a sub-folder.
    #[must_use]
    pub fn child(&self, folder: &str) -> CategoryPath {
        let mut parts = self.0.clone();
        parts.push(folder.to_owned());
        CategoryPath(parts)
    }
}

/// The `/`-separated spelling, empty for the top.
impl fmt::Display for CategoryPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.join("/"))
    }
}

/// A standard part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryPart {
    id: ResourceId,
    category: CategoryPath,
    stem: String,
    bytes: Arc<[u8]>,
}

impl LibraryPart {
    /// The category it lies in.
    #[must_use]
    pub fn category(&self) -> &CategoryPath {
        &self.category
    }

    /// The name shown until the bundle's manifest is read: its file name, as the person or the program wrote it.
    #[must_use]
    pub fn title(&self) -> DisplayName {
        DisplayName::Given(self.stem.clone())
    }

    /// The bundle, for the file crate to open.
    #[must_use]
    pub fn bytes(&self) -> Arc<[u8]> {
        Arc::clone(&self.bytes)
    }
}

impl Resource for LibraryPart {
    const KIND: ResourceKind = ResourceKind::LibraryPart;
    /// 64 MB: a part with the meshes of a detailed model. The shipped parts weigh 6 and 22 KB.
    const LIMITS: Limits = Limits { max_bytes: 64 * 1024 * 1024, max_entries: 1 };

    /// A part needs its place in the tree for its id and title; without one it is refused.
    fn read(_bytes: ResourceBytes) -> Result<LibraryPart, Refusal> {
        Err(Refusal::new(Phrase::new(key!("library-part-unnamed"))))
    }

    fn read_named(name: &ResourceName, bytes: ResourceBytes) -> Result<LibraryPart, Refusal> {
        let bytes = bundle(bytes)?;
        let category = CategoryPath::parse(name.parent())
            .ok_or_else(|| Refusal::new(Phrase::new(key!("library-part-unnamed"))))?;
        let id =
            ResourceId::new(name.as_str()).ok_or_else(|| Refusal::new(Phrase::new(key!("library-part-unnamed"))))?;
        Ok(LibraryPart { id, category, stem: name.last().to_owned(), bytes })
    }

    fn id(&self) -> ResourceId {
        self.id.clone()
    }
}

/// The bytes of a bundle file: one file that starts as an archive does.
pub(crate) fn bundle(bytes: ResourceBytes) -> Result<Arc<[u8]>, Refusal> {
    match bytes {
        ResourceBytes::File(bytes) if bytes.starts_with(BUNDLE_SIGNATURE) => Ok(Arc::from(bytes)),
        ResourceBytes::File(_) | ResourceBytes::Folder(_) => {
            Err(Refusal::new(Phrase::new(key!("library-not-a-bundle"))))
        }
    }
}
