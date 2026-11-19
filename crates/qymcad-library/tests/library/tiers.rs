//! The built-in and the person's library list parts and categories: the shipped catalogue whole, a nested scan of the
//! person's folder, a missing folder, the portable folder beside the program, the order of categories, the names a
//! file may be saved under, and built-in titles by catalogue key against a person's titles kept as typed.
//!
//! Each case collects its failures; the probe reports them all together.

use std::fs;
use std::path::PathBuf;

use qymcad_home::{Folder, Home, ResourceKind};
use qymcad_library::{CategoryNode, CategoryPath, Library, PartPlace, Tier};
use qymcad_phrase::DisplayName;

use crate::{bundle, find, key_text, scratch};

/// A category folder and the `order` its `category.ron` writes.
struct Ordered {
    folder: &'static str,
    order: i32,
}

/// What is typed or written on disk, and the name it is expected to come back as.
struct Named {
    typed: &'static str,
    shown: &'static str,
}

fn total_parts(node: &CategoryNode) -> usize {
    node.parts.len() + node.children.iter().map(total_parts).sum::<usize>()
}

fn every_category(node: &CategoryNode, out: &mut Vec<CategoryNode>) {
    for child in &node.children {
        out.push(child.clone());
        every_category(child, out);
    }
}

fn parts_folder(home: &Home) -> PathBuf {
    home.folder(Folder::Resource(ResourceKind::LibraryPart))
}

/// The released program shipped three top-level built-in categories (boards, motors, profiles); every built-in
/// category is titled by a catalogue key, so no Cyrillic folder name and no bare key reaches an English screen.
fn built_in_catalogue(failures: &mut Vec<String>) {
    let home = Home::under(scratch("built-in"));
    let trees = Library::load(&home).trees(&home);
    let root = &trees[0].root;
    if trees[0].tier != Tier::BuiltIn {
        failures.push(format!("the first tree is {:?}, not the built-in one", trees[0].tier));
    }
    if root.children.len() < 3 {
        failures.push(format!("{} top-level built-in categories, the release shipped 3", root.children.len()));
    }
    let mut categories = Vec::new();
    every_category(root, &mut categories);
    let keys: Vec<Option<String>> =
        categories.iter().map(|node| key_text(&node.category.title).map(str::to_owned)).collect();
    if !keys.contains(&Some("lib-cat-profiles".to_owned())) {
        failures.push(format!("no built-in category titled lib-cat-profiles: {keys:?}"));
    }
    for node in &categories {
        if key_text(&node.category.title).is_none() {
            failures.push(format!("built-in {} is titled by its folder, not a key", node.category.path));
        }
    }
    if total_parts(root) < 2 {
        failures.push(format!("{} built-in parts, the release shipped 2", total_parts(root)));
    }
}

/// A nested scan: a part in `Profiles` with `order`, `icon` and `title` in its `category.ron`, a part two levels down
/// in `Fasteners/Bolts` with no description at all.
fn nested_scan(failures: &mut Vec<String>) {
    let home = Home::under(scratch("nested"));
    let folder = parts_folder(&home);
    fs::create_dir_all(folder.join("Profiles")).unwrap();
    fs::create_dir_all(folder.join("Fasteners").join("Bolts")).unwrap();
    fs::write(folder.join("Profiles").join("profile_2020.qpart"), bundle("profile")).unwrap();
    fs::write(folder.join("Fasteners").join("Bolts").join("bolt_m8.qpart"), bundle("bolt")).unwrap();
    fs::write(folder.join("Profiles").join("category.ron"), "(title: \"Profiles\", order: 1, icon: \"cube\")").unwrap();
    let trees = Library::load(&home).trees(&home);
    let root = &trees[1].root;
    if total_parts(root) != 2 {
        failures.push(format!("{} parts in the person's tree, expected 2", total_parts(root)));
    }
    match find(root, "Profiles") {
        Some(profiles) => {
            if profiles.category.order != 1 || profiles.category.icon.as_deref() != Some("cube") {
                failures.push(format!("Profiles: order {} icon {:?}", profiles.category.order, profiles.category.icon));
            }
            if profiles.category.title != DisplayName::Given("Profiles".into()) {
                failures.push(format!("Profiles titled {:?}", profiles.category.title));
            }
            if profiles.parts.len() != 1 {
                failures.push(format!("Profiles holds {} parts", profiles.parts.len()));
            }
        }
        None => failures.push("no Profiles category".into()),
    }
    match find(root, "Fasteners").and_then(|fasteners| find(fasteners, "Bolts")) {
        Some(bolts) if bolts.parts.len() == 1 => {
            if bolts.parts[0].title != DisplayName::Given("bolt_m8".into()) {
                failures.push(format!("the bolt is titled {:?}", bolts.parts[0].title));
            }
        }
        Some(bolts) => failures.push(format!("Fasteners/Bolts holds {} parts", bolts.parts.len())),
        None => failures.push("no Fasteners/Bolts category".into()),
    }
}

/// No folder of the person's at all: an empty tree, nothing rejected.
fn missing_folder(failures: &mut Vec<String>) {
    let home = Home::under(scratch("missing").join("nope"));
    let library = Library::load(&home);
    let trees = library.trees(&home);
    if !trees[1].root.children.is_empty() || !trees[1].root.parts.is_empty() {
        failures.push("a missing folder gave a non-empty tree".into());
    }
    if !library.rejected().is_empty() {
        failures.push(format!("a missing folder rejected {:?}", library.rejected()));
    }
}

/// Portable: the parts lie in `<beside the program>/library/parts`; installed, they never lie beside the program.
fn portable_folder(failures: &mut Vec<String>) {
    let root = scratch("portable");
    let installed = Home::under(root.join("user"));
    if parts_folder(&installed).starts_with(root.join("program"))
        || installed.is_portable_for(ResourceKind::LibraryPart)
    {
        failures.push("an installed program keeps its parts beside itself".into());
    }
    let portable = installed.portable_beside(root.join("program"));
    let expected = root.join("program").join("library").join("parts");
    if parts_folder(&portable) != expected {
        failures.push(format!(
            "portable parts in {}, expected {}",
            parts_folder(&portable).display(),
            expected.display()
        ));
    }
    if Library::load(&portable).trees(&portable)[1].tier != Tier::Portable {
        failures.push("the portable tree is not marked portable".into());
    }
}

/// Every folder of the person's library is a place to save into, a folder with nothing in it too; a file is not one.
fn save_targets(failures: &mut Vec<String>) {
    let home = Home::under(scratch("targets"));
    let folder = parts_folder(&home);
    fs::create_dir_all(folder.join("Profiles").join("Aluminium")).unwrap();
    fs::create_dir_all(folder.join("Fasteners").join("Bolts")).unwrap();
    fs::write(folder.join("Profiles").join("p.qpart"), bundle("p")).unwrap();
    let found: Vec<String> = Library::load(&home).my_categories().iter().map(ToString::to_string).collect();
    let expected = ["Fasteners", "Fasteners/Bolts", "Profiles", "Profiles/Aluminium"];
    if found != expected {
        failures.push(format!("save targets {found:?}, expected {expected:?}"));
    }
}

/// Siblings sort by `order`, equal orders by name: Beta (1), Gamma (1), Alpha (3).
fn category_order(failures: &mut Vec<String>) {
    let home = Home::under(scratch("order"));
    let folder = parts_folder(&home);
    let written = [
        Ordered { folder: "Alpha", order: 3 },
        Ordered { folder: "Beta", order: 1 },
        Ordered { folder: "Gamma", order: 1 },
    ];
    for category in written {
        fs::create_dir_all(folder.join(category.folder)).unwrap();
        fs::write(folder.join(category.folder).join("category.ron"), format!("(order: {})", category.order)).unwrap();
    }
    let trees = Library::load(&home).trees(&home);
    let folders: Vec<&str> = trees[1].root.children.iter().filter_map(|c| c.category.path.folder()).collect();
    if folders != ["Beta", "Gamma", "Alpha"] {
        failures.push(format!("categories in the order {folders:?}"));
    }
}

/// The file a part is saved under: letters of any alphabet kept, separators and wildcards made `_`, a title with
/// nothing usable in it named `part`.
fn safe_names(failures: &mut Vec<String>) {
    let home = Home::under(scratch("names"));
    let mut library = Library::load(&home);
    let cases = [
        Named { typed: "Профиль 20×20", shown: "Профиль 20×20" },
        Named { typed: "a/b:c*?", shown: "a_b_c__" },
        Named { typed: "  ...  ", shown: "part" },
    ];
    for Named { typed, shown: stem } in cases {
        let place = PartPlace { category: CategoryPath::top(), title: typed.into() };
        match library.save_part(&home, &place, bundle(typed)) {
            Ok(id) if id.as_str() == stem => {}
            Ok(id) => failures.push(format!("{typed:?} saved as {:?}, expected {stem:?}", id.as_str())),
            Err(refusal) => failures.push(format!("{typed:?} refused: {refusal:?}")),
        }
    }
}

/// A person's category is never looked up: no description -> its folder; a `title` with no known key -> that title.
fn person_titles_untouched(failures: &mut Vec<String>) {
    let home = Home::under(scratch("titles"));
    let folder = parts_folder(&home);
    fs::create_dir_all(folder.join("My brackets")).unwrap();
    fs::write(folder.join("My brackets").join("b.qpart"), bundle("b")).unwrap();
    fs::create_dir_all(folder.join("fast")).unwrap();
    fs::write(folder.join("fast").join("category.ron"), "(title: \"Fasteners\")").unwrap();
    let trees = Library::load(&home).trees(&home);
    let cases = [Named { typed: "My brackets", shown: "My brackets" }, Named { typed: "fast", shown: "Fasteners" }];
    for Named { typed: folder_name, shown: title } in cases {
        match find(&trees[1].root, folder_name) {
            Some(node) if node.category.title == DisplayName::Given(title.into()) => {}
            Some(node) => failures.push(format!("{folder_name} titled {:?}, expected {title:?}", node.category.title)),
            None => failures.push(format!("no category {folder_name}")),
        }
    }
}

#[test]
fn the_built_in_and_the_persons_library_list_parts_and_categories() {
    let mut failures = Vec::new();
    built_in_catalogue(&mut failures);
    nested_scan(&mut failures);
    missing_folder(&mut failures);
    portable_folder(&mut failures);
    save_targets(&mut failures);
    category_order(&mut failures);
    safe_names(&mut failures);
    person_titles_untouched(&mut failures);
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
