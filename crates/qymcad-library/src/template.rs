//! A document template: an ordinary document a new one starts from, kept in the templates folder.
//!
//! A template is not a format of its own: a second format obliged to carry everything a document carries would drift
//! from it at the first new property. Whatever a person put into the document - properties, datums, prepared
//! sketches - is what a new document from it starts with. The file crate opens it; the session forgets its path, so
//! the new document is unnamed, clean and not among the recent files.

use std::sync::Arc;

use qymcad_home::{
    Home, Limits, Refusal, Resource, ResourceBytes, ResourceId, ResourceKind, ResourceName, ResourceShelf,
    safe_file_stem,
};
use qymcad_phrase::{DisplayName, Phrase, key};

use crate::part::bundle;

/// A template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    id: ResourceId,
    stem: String,
    bytes: Arc<[u8]>,
}

impl Template {
    /// Its name: the file name the person gave it.
    #[must_use]
    pub fn title(&self) -> DisplayName {
        DisplayName::Given(self.stem.clone())
    }

    /// The document, for the file crate to open.
    #[must_use]
    pub fn bytes(&self) -> Arc<[u8]> {
        Arc::clone(&self.bytes)
    }
}

impl Resource for Template {
    const KIND: ResourceKind = ResourceKind::Template;
    /// 256 MB: a document with the meshes of a large assembly. A template is usually a nearly empty document.
    const LIMITS: Limits = Limits { max_bytes: 256 * 1024 * 1024, max_entries: 1 };

    /// A template is named by its file; without one it is refused.
    fn read(_bytes: ResourceBytes) -> Result<Template, Refusal> {
        Err(Refusal::new(Phrase::new(key!("template-unnamed"))))
    }

    fn read_named(name: &ResourceName, bytes: ResourceBytes) -> Result<Template, Refusal> {
        let bytes = bundle(bytes).map_err(|_| Refusal::new(Phrase::new(key!("template-not-a-document"))))?;
        let id = ResourceId::new(name.as_str()).ok_or_else(|| Refusal::new(Phrase::new(key!("template-unnamed"))))?;
        Ok(Template { id, stem: name.last().to_owned(), bytes })
    }

    fn id(&self) -> ResourceId {
        self.id.clone()
    }
}

/// Save a document as a template under a title the person typed. The file name is the title made safe, so no title can
/// write outside the templates folder; a template of the same name is replaced, another file is never overwritten.
///
/// # Errors
///
/// A refusal when the bytes are not a document or the file cannot be written.
pub fn save_template(
    shelf: &mut ResourceShelf<Template>,
    home: &Home,
    title: &str,
    document: Vec<u8>,
) -> Result<ResourceId, Refusal> {
    let stem = safe_file_stem(title);
    let name = ResourceName::new(stem.as_str()).ok_or_else(|| Refusal::new(Phrase::new(key!("template-unnamed"))))?;
    let template = Template::read_named(&name, ResourceBytes::File(document.clone()))?;
    shelf.save(home, template, ResourceBytes::File(document))
}
