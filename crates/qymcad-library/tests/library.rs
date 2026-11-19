//! The library contract: the built-in library reads whole and speaks through catalogue keys; a person's library keeps
//! their titles, rejects what is not a bundle with words, and saves under safe names; the trees put every part under
//! its category; templates are saved and read back the same way.

use std::fs;
use std::path::{Path, PathBuf};

use qymcad_home::{Folder, Home, ResourceKind, ResourceShelf};
use qymcad_library::{
    Category, CategoryNode, CategoryPath, Library, PartPlace, Template, Tier, built_in_categories, built_in_parts,
    save_template,
};
use qymcad_phrase::{DisplayName, MessageKey};

#[path = "library/tiers.rs"]
mod tiers;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("qymcad-library").join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The bytes of a bundle as far as the library looks: the archive signature and anything after it.
fn bundle(tag: &str) -> Vec<u8> {
    let mut bytes = b"PK\x03\x04".to_vec();
    bytes.extend_from_slice(tag.as_bytes());
    bytes
}

fn key_text(name: &DisplayName) -> Option<&'static str> {
    match name {
        DisplayName::Made(phrase) => match &phrase.key {
            MessageKey::Builtin(key) => Some(key.as_str()),
            MessageKey::Plugin(_) => None,
        },
        DisplayName::Given(_) => None,
    }
}

/// The category of `node` in `folder`, if it has one.
fn find<'a>(node: &'a CategoryNode, folder: &str) -> Option<&'a CategoryNode> {
    node.children.iter().find(|child| child.category.path.folder() == Some(folder))
}

fn child<'a>(node: &'a CategoryNode, folder: &str) -> &'a CategoryNode {
    find(node, folder).unwrap_or_else(|| panic!("no category {folder} under {}", node.category.path))
}

#[test]
fn the_built_in_library_reads_whole_and_every_category_is_titled_by_a_catalogue_key() {
    assert_eq!(built_in_parts().len(), 2);
    assert_eq!(built_in_categories().len(), 4);
    let home = Home::under(scratch("built-in"));
    let library = Library::load(&home);
    assert!(library.rejected().is_empty(), "{:?}", library.rejected());
    for shelved in &library.categories.items {
        assert!(key_text(&shelved.item.title).is_some(), "{} is not titled by a key", shelved.item.path);
    }
    let trees = library.trees(&home);
    assert_eq!(trees[0].tier, Tier::BuiltIn);
    assert_eq!(key_text(&trees[0].root.category.title), Some("pl-builtin"));
    let folders: Vec<&str> = trees[0].root.children.iter().filter_map(|c| c.category.path.folder()).collect();
    assert_eq!(folders, vec!["boards", "motors", "profiles"]);
    let geared = child(child(&trees[0].root, "motors"), "geared");
    assert_eq!(key_text(&geared.category.title), Some("lib-cat-geared"));
    assert_eq!(geared.parts.len(), 1);
    assert_eq!(child(&trees[0].root, "boards").parts.len(), 1);
    assert_eq!(trees[1].tier, Tier::Mine);
    assert!(trees[1].root.children.is_empty() && trees[1].root.parts.is_empty());
}

#[test]
fn a_persons_library_keeps_their_titles_rejects_what_is_not_a_bundle_and_saves_under_safe_names() {
    let root = scratch("mine");
    let home = Home::under(root);
    let folder = home.folder(Folder::Resource(ResourceKind::LibraryPart));
    fs::create_dir_all(folder.join("Крепёж").join("Болты")).unwrap();
    fs::write(folder.join("Крепёж").join("category.ron"), "(title: \"Мой крепёж\", title_key: \"close\", order: 2)")
        .unwrap();
    fs::write(folder.join("Крепёж").join("Болты").join("M8.qpart"), bundle("m8")).unwrap();
    fs::write(folder.join("Крепёж").join("junk.qpart"), b"not a bundle").unwrap();
    fs::write(folder.join("Крепёж").join("Болты").join("category.ron"), "(broken").unwrap();

    let mut library = Library::load(&home);
    let rejected: Vec<String> = library.rejected().iter().map(|r| r.why.key.text().to_owned()).collect();
    assert_eq!(rejected, vec!["library-not-a-bundle".to_owned(), "library-category-broken".to_owned()]);

    let trees = library.trees(&home);
    let fasteners = child(&trees[1].root, "Крепёж");
    assert_eq!(fasteners.category.title, DisplayName::Given("Мой крепёж".into()), "a typed title is looked up");
    assert_eq!(fasteners.category.order, 2);
    let bolts = child(fasteners, "Болты");
    assert_eq!(bolts.category.title, DisplayName::Given("Болты".into()), "a folder without a description");
    assert_eq!(bolts.parts[0].title, DisplayName::Given("M8".into()));

    let bolts_path = CategoryPath::parse("Крепёж/Болты").unwrap();
    assert_eq!(library.my_categories(), vec![CategoryPath::parse("Крепёж").unwrap(), bolts_path.clone()]);
    let place = PartPlace { category: bolts_path, title: "M10 / ../long".into() };
    let id = library.save_part(&home, &place, bundle("m10")).unwrap();
    assert_eq!(id.as_str(), "Крепёж/Болты/M10 _ .._long");
    assert!(folder.join("Крепёж").join("Болты").join("M10 _ .._long.qpart").exists());
    let refused = library.save_part(
        &home,
        &PartPlace { category: CategoryPath::top(), title: "x".into() },
        b"not a bundle".to_vec(),
    );
    assert!(refused.is_err());
}

#[test]
fn a_portable_program_keeps_its_library_beside_itself() {
    let root = scratch("portable");
    let home = Home::under(root.join("user")).portable_beside(root.join("program"));
    let folder = home.folder(Folder::Resource(ResourceKind::LibraryPart));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("Plate.qpart"), bundle("plate")).unwrap();
    let library = Library::load(&home);
    let trees = library.trees(&home);
    assert_eq!(trees[1].tier, Tier::Portable);
    assert_eq!(trees[1].root.parts.len(), 1);
    assert!(folder.starts_with(root.join("program")));
}

#[test]
fn a_template_is_saved_under_a_safe_name_and_read_back() {
    let root = scratch("templates");
    let home = Home::under(root);
    let mut shelf: ResourceShelf<Template> = ResourceShelf::load(&home, &[]);
    let id = save_template(&mut shelf, &home, "Bracket: 2 mm", bundle("doc")).unwrap();
    assert_eq!(id.as_str(), "Bracket_ 2 mm");
    assert!(save_template(&mut shelf, &home, "junk", b"text".to_vec()).is_err());
    let folder = home.folder(Folder::Resource(ResourceKind::Template));
    fs::write(folder.join("broken.qcad"), b"text").unwrap();
    let again: ResourceShelf<Template> = ResourceShelf::load(&home, &[]);
    assert_eq!(again.items.len(), 1);
    assert_eq!(again.items[0].item.title(), DisplayName::Given("Bracket_ 2 mm".into()));
    assert_eq!(again.items[0].item.bytes().as_ref(), bundle("doc").as_slice());
    assert_eq!(again.rejected.len(), 1);
}

#[test]
fn a_category_without_a_description_is_titled_by_its_folder() {
    let category = Category::of_folder(CategoryPath::parse("a/b").unwrap());
    assert_eq!(category.title, DisplayName::Given("b".into()));
    assert_eq!(category.path.parent(), CategoryPath::parse("a"));
}
