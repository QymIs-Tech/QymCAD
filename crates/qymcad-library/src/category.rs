//! A category of the parts library: a folder, described by an optional `category.ron`.
//!
//! The file is `(title: "Profiles", title_key: "lib-cat-profiles", order: 1, icon: "cube")`, every field optional. A
//! built-in category names itself by a catalogue key, so the shipped library speaks the interface's language; a
//! category the person made keeps the title they typed, never looked up. Reported behaviour: category names arrived as
//! data, the guard against an untranslated key never saw them, and an English interface showed them in another
//! language.

use qymcad_home::{Limits, Refusal, Resource, ResourceBytes, ResourceId, ResourceKind, ResourceName};
use qymcad_phrase::{DisplayName, Key, Phrase, key};
use serde::Deserialize;

use crate::part::CategoryPath;

/// A catalogue key a built-in category may name itself by, with the text `category.ron` writes for it.
struct KnownTitle {
    written: &'static str,
    key: Key,
}

/// The keys of the built-in categories. A key written in a `category.ron` that is not here is not looked up: the
/// file's `title`, else the folder name, is shown, as for any category of the person's.
const KNOWN_TITLES: [KnownTitle; 4] = [
    KnownTitle { written: "lib-cat-motors", key: key!("lib-cat-motors") },
    KnownTitle { written: "lib-cat-geared", key: key!("lib-cat-geared") },
    KnownTitle { written: "lib-cat-boards", key: key!("lib-cat-boards") },
    KnownTitle { written: "lib-cat-profiles", key: key!("lib-cat-profiles") },
];

/// `category.ron` as written; every field may be left out.
#[derive(Deserialize, Default)]
#[serde(default)]
struct CategoryFile {
    title: String,
    title_key: String,
    order: i32,
    icon: String,
}

/// A category of the library.
#[derive(Clone, Debug, PartialEq)]
pub struct Category {
    /// Its place in the tree.
    pub path: CategoryPath,
    /// Its name.
    pub title: DisplayName,
    /// Its place among its siblings, smaller first; equal ones sort by folder name.
    pub order: i32,
    /// The name of its icon in the icon themes, when it has its own.
    pub icon: Option<String>,
}

impl Category {
    /// A category with no `category.ron`: titled by its folder, ordered by name, the default icon.
    #[must_use]
    pub fn of_folder(path: CategoryPath) -> Category {
        let title = DisplayName::Given(path.folder().unwrap_or_default().to_owned());
        Category { path, title, order: 0, icon: None }
    }
}

impl Resource for Category {
    const KIND: ResourceKind = ResourceKind::LibraryCategory;
    /// A description is a line of text; 64 KB refuses anything that is not one.
    const LIMITS: Limits = Limits { max_bytes: 64 * 1024, max_entries: 1 };

    /// A category needs its folder for its id; without one it is refused.
    fn read(_bytes: ResourceBytes) -> Result<Category, Refusal> {
        Err(Refusal::new(Phrase::new(key!("library-category-unnamed"))))
    }

    fn read_named(name: &ResourceName, bytes: ResourceBytes) -> Result<Category, Refusal> {
        let broken = || Refusal::new(Phrase::new(key!("library-category-broken")));
        let ResourceBytes::File(bytes) = bytes else { return Err(broken()) };
        let text = String::from_utf8(bytes).map_err(|_| broken())?;
        let file: CategoryFile = ron::from_str(&text).map_err(|_| broken())?;
        let path = CategoryPath::parse(name.as_str()).ok_or_else(broken)?;
        let known = KNOWN_TITLES.iter().find(|known| known.written == file.title_key);
        let title = match known {
            Some(known) => DisplayName::Made(Phrase::new(known.key)),
            None if !file.title.trim().is_empty() => DisplayName::Given(file.title),
            None => DisplayName::Given(name.last().to_owned()),
        };
        let icon = (!file.icon.trim().is_empty()).then_some(file.icon);
        Ok(Category { path, title, order: file.order, icon })
    }

    fn id(&self) -> ResourceId {
        ResourceId::new(&self.path.to_string()).unwrap_or_else(|| ResourceId::declared("top"))
    }
}
