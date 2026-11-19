//! The library as the person sees it: the built-in tree and their own (or the portable one), each a tree of categories
//! holding parts, built from the two shelves of the one resource engine.
//!
//! One builder for both tiers. Reported behaviour: the built-in and the person's tree were built by two functions that
//! repeated the logic of an entry, and the scan ran on the frame thread; here the shelves are loaded once, by the
//! caller's job, and the tree is a pure function of them.

use std::collections::BTreeMap;

use include_dir::{Dir, include_dir};
use qymcad_home::{
    BuiltIn, Conflict, EmptyStem, Home, Refusal, Rejected, Resource, ResourceBytes, ResourceId, ResourceKind,
    ResourceName, ResourceShelf, Source, folders_of, safe_file_stem, safe_file_stem_or,
};
use qymcad_phrase::{DisplayName, Phrase, key};

use crate::category::Category;
use crate::part::{CategoryPath, LibraryPart};

/// The built-in library, embedded at build time from `library/parts` beside this crate's manifest. Read only.
static BUILT_IN: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/library/parts");

/// The built-in parts as the resource engine takes them.
#[must_use]
pub fn built_in_parts() -> Vec<BuiltIn> {
    BuiltIn::all_in(&BUILT_IN, ResourceKind::LibraryPart)
}

/// The built-in category descriptions as the resource engine takes them.
#[must_use]
pub fn built_in_categories() -> Vec<BuiltIn> {
    BuiltIn::all_in(&BUILT_IN, ResourceKind::LibraryCategory)
}

/// Which tier of the library a tree is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// Shipped with the program.
    BuiltIn,
    /// The person's own, in their folder of the program.
    Mine,
    /// The person's own, in the portable folder beside the program.
    Portable,
}

impl Tier {
    /// The name of the tier's root.
    #[must_use]
    pub fn title(self) -> DisplayName {
        DisplayName::Made(Phrase::new(match self {
            Tier::BuiltIn => key!("pl-builtin"),
            Tier::Mine => key!("pl-mine"),
            Tier::Portable => key!("pl-mine-portable"),
        }))
    }
}

/// A part in a tree.
#[derive(Clone, Debug, PartialEq)]
pub struct PartEntry {
    /// Its id on the parts shelf.
    pub id: ResourceId,
    /// Its name until its manifest is read.
    pub title: DisplayName,
    /// Whether another part with this id was met before it.
    pub conflict: Conflict,
}

/// A category in a tree, with its parts and sub-categories in order.
#[derive(Clone, Debug, PartialEq)]
pub struct CategoryNode {
    /// The category.
    pub category: Category,
    /// Its parts, by file name.
    pub parts: Vec<PartEntry>,
    /// Its sub-categories, by order then folder name.
    pub children: Vec<CategoryNode>,
}

/// One tier's tree.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryTree {
    /// The tier.
    pub tier: Tier,
    /// Its root: the top category, titled by the tier.
    pub root: CategoryNode,
}

/// The library: the shelves of parts and of categories.
#[derive(Clone, Debug)]
pub struct Library {
    /// Every part, built-in first.
    pub parts: ResourceShelf<LibraryPart>,
    /// Every category description, built-in first.
    pub categories: ResourceShelf<Category>,
    /// Every folder of the person's library, an empty one too.
    pub folders: Vec<CategoryPath>,
}

impl Library {
    /// Read the built-in library and the person's (portable when the program is). A file that does not read is
    /// listed in [`Library::rejected`].
    #[must_use]
    pub fn load(home: &Home) -> Library {
        Library {
            parts: ResourceShelf::load(home, &built_in_parts()),
            categories: ResourceShelf::load(home, &built_in_categories()),
            folders: folders_of(home, ResourceKind::LibraryPart)
                .iter()
                .filter_map(|folder| CategoryPath::parse(folder.as_str()))
                .collect(),
        }
    }

    /// Every file of either shelf that did not read.
    #[must_use]
    pub fn rejected(&self) -> Vec<Rejected> {
        self.parts.rejected.iter().chain(&self.categories.rejected).cloned().collect()
    }

    /// The trees: the built-in one, then the person's.
    #[must_use]
    pub fn trees(&self, home: &Home) -> Vec<LibraryTree> {
        let mine = if home.is_portable_for(ResourceKind::LibraryPart) { Tier::Portable } else { Tier::Mine };
        vec![self.tree(Tier::BuiltIn), self.tree(mine)]
    }

    /// The categories of the person's tier, for choosing where to save a part, sorted: every folder of their library,
    /// an empty one too, as released, and the categories their descriptions and parts name.
    #[must_use]
    pub fn my_categories(&self) -> Vec<CategoryPath> {
        let mut paths: Vec<CategoryPath> = self
            .categories
            .items
            .iter()
            .filter(|shelved| shelved.source != Source::BuiltIn)
            .map(|shelved| shelved.item.path.clone())
            .chain(
                self.parts
                    .items
                    .iter()
                    .filter(|shelved| shelved.source != Source::BuiltIn)
                    .map(|shelved| shelved.item.category().clone()),
            )
            .chain(self.folders.iter().cloned())
            .flat_map(|path| ancestors(&path))
            .filter(|path| *path != CategoryPath::top())
            .collect();
        paths.sort();
        paths.dedup();
        paths
    }

    /// Save a part into a category of the person's library under a title they typed; the file name is the title
    /// made safe. A part of the same name in the category is replaced; another file is never overwritten.
    ///
    /// # Errors
    ///
    /// A refusal when the bytes are not a bundle or the file cannot be written.
    pub fn save_part(&mut self, home: &Home, place: &PartPlace, bundle: Vec<u8>) -> Result<ResourceId, Refusal> {
        let stem = safe_file_stem_or(&place.title, EmptyStem::Part);
        let mut parts: Vec<String> =
            place.category.parts().iter().map(|folder| safe_file_stem(folder).as_str().to_owned()).collect();
        parts.push(stem.as_str().to_owned());
        let name = ResourceName::new(&parts.join("/"))
            .ok_or_else(|| Refusal::new(Phrase::new(key!("library-part-unnamed"))))?;
        let part = LibraryPart::read_named(&name, ResourceBytes::File(bundle.clone()))?;
        self.parts.save(home, part, ResourceBytes::File(bundle))
    }

    /// The tree of one tier.
    fn tree(&self, tier: Tier) -> LibraryTree {
        let built_in_tier = tier == Tier::BuiltIn;
        let ours = |source: &Source| (*source == Source::BuiltIn) == built_in_tier;
        let mut categories: BTreeMap<CategoryPath, Category> = BTreeMap::new();
        for shelved in self.categories.items.iter().filter(|shelved| ours(&shelved.source)) {
            if shelved.conflict == Conflict::None {
                categories.insert(shelved.item.path.clone(), shelved.item.clone());
            }
        }
        let mut parts: BTreeMap<CategoryPath, Vec<PartEntry>> = BTreeMap::new();
        for shelved in self.parts.items.iter().filter(|shelved| ours(&shelved.source)) {
            let path = shelved.item.category().clone();
            for ancestor in ancestors(&path) {
                categories.entry(ancestor.clone()).or_insert_with(|| Category::of_folder(ancestor));
            }
            parts.entry(path).or_default().push(PartEntry {
                id: shelved.item.id(),
                title: shelved.item.title(),
                conflict: shelved.conflict.clone(),
            });
        }
        for path in categories.keys().cloned().collect::<Vec<_>>() {
            for ancestor in ancestors(&path) {
                categories.entry(ancestor.clone()).or_insert_with(|| Category::of_folder(ancestor));
            }
        }
        let top = Category { path: CategoryPath::top(), title: tier.title(), order: 0, icon: None };
        LibraryTree { tier, root: node(top, &categories, &mut parts) }
    }
}

/// Where a part is saved: the category and the title the person typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartPlace {
    /// The category.
    pub category: CategoryPath,
    /// The title.
    pub title: String,
}

/// The node of `category`, with its parts and its sub-categories built from the maps.
fn node(
    category: Category,
    categories: &BTreeMap<CategoryPath, Category>,
    parts: &mut BTreeMap<CategoryPath, Vec<PartEntry>>,
) -> CategoryNode {
    let mut own = parts.remove(&category.path).unwrap_or_default();
    own.sort_by(|a, b| a.id.cmp(&b.id));
    let mut children: Vec<CategoryNode> = categories
        .values()
        .filter(|child| child.path.parent().as_ref() == Some(&category.path))
        .map(|child| node(child.clone(), categories, parts))
        .collect();
    children
        .sort_by(|a, b| a.category.order.cmp(&b.category.order).then_with(|| a.category.path.cmp(&b.category.path)));
    CategoryNode { category, parts: own, children }
}

/// Every category from the top down to `path`, `path` included, the top excluded.
fn ancestors(path: &CategoryPath) -> Vec<CategoryPath> {
    let mut found = Vec::new();
    let mut current = CategoryPath::top();
    for folder in path.parts() {
        current = current.child(folder);
        found.push(current.clone());
    }
    found
}
