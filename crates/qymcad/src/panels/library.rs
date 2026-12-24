//! THE PARTS LIBRARY WINDOW: the categories of each tier on the left, the parts of the one picked or found on the
//! right, each put into the assembly worked in by its Insert.

use egui_phosphor::regular as ph;
use qymcad_ui::{FieldWidth, SearchField, glyph_words};
use std::collections::BTreeMap;

use qymcad_doc::{ComponentRec, Id};
use qymcad_home::{ResourceId, ResourceKind};
use qymcad_io::{PartManifest, PngBytes, ReadLimits, read_part_manifest, read_thumbnail};
use qymcad_library::{CategoryNode, CategoryPath, Library, LibraryPart, PartEntry, Tier};
use qymcad_phrase::{Arg, DisplayName, Phrase, key};
use qymcad_session::{FileRequest, InsertPartAsk};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};
use qymcad_words::Words;

use super::dialogs::{LIBRARY, ResourceFolder, folder_button};
use crate::ask::{Ask, FileAsk};
use crate::program::Program;

/// The width of the list of categories, points.
const CATEGORIES_WIDTH: f32 = 130.0;
/// The width of the library's search, points.
const SEARCH_WIDTH: f32 = 200.0;

/// The windows of this module.
pub(crate) fn all() -> Vec<Box<dyn Dialog<Ask>>> {
    vec![Box::new(PartsLibrary::default())]
}

/// THE PARTS LIBRARY: the categories of each tier on the left, the parts of the one picked on the right, a search
/// over every category on top, as the released window laid it: each part a card with its picture, its name, its
/// description and tags, and the button that puts it into the assembly worked in.
#[derive(Default)]
struct PartsLibrary {
    /// The shelves, read when the window first opens and again on Refresh.
    library: Option<Library>,
    /// What the window read of each part's bundle: its manifest and its picture, read once per shelf.
    shown: BTreeMap<ResourceId, PartShown>,
    /// How many times the shelves were read: the name of a picture's texture carries it, so a picture changed on the
    /// disk is decoded again after Refresh.
    reading: u32,
    /// The category picked.
    picked: Option<PickedCategory>,
    /// What is searched.
    search: String,
}

/// A CATEGORY PICKED: the tier its tree is of, and its place in it. Every tree has a top, and two may have folders of
/// one name: the place alone names a category of each.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PickedCategory {
    tier: Tier,
    path: CategoryPath,
}

/// What the window read of a part's bundle without opening it.
struct PartShown {
    /// What the bundle says of the part; `None` for a bundle without a manifest.
    manifest: Option<PartManifest>,
    /// Its picture; `None` for a bundle without one.
    picture: Option<PngBytes>,
}

impl PartShown {
    /// What `part`'s bundle says of it, read from its bytes.
    fn of(part: &LibraryPart) -> PartShown {
        let bytes = part.bytes();
        PartShown {
            manifest: read_part_manifest(&bytes, &ReadLimits::STANDARD).ok(),
            picture: read_thumbnail(&bytes, &ReadLimits::STANDARD).ok().flatten(),
        }
    }
}

/// A part listed on the right: its entry in the tree and its bundle on the shelf.
struct Listed<'a> {
    entry: &'a PartEntry,
    part: &'a LibraryPart,
}

impl Dialog<Ask> for PartsLibrary {
    fn id(&self) -> DialogId {
        DialogId::new(LIBRARY)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::PACKAGE, key!("pl-title"))
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(640.0, 440.0)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let words = &world.words;
        let read = world.session.read();
        let home = read.home();
        let mut asks = Vec::new();
        let _top = ui.horizontal(|ui| {
            let refresh = glyph_words(ph::ARROWS_CLOCKWISE, &words.say_key(key!("win-refresh")));
            if ui.button(refresh).on_hover_text(words.say_key(key!("pl-rescan"))).clicked() {
                self.library = None;
                self.shown.clear();
                self.picked = None;
                self.reading = self.reading.wrapping_add(1);
            }
            let folder = ResourceFolder { kind: ResourceKind::LibraryPart, words: key!("pl-open-folder") };
            asks.extend(folder_button(ui, words, folder));
            ui.separator();
            let width = FieldWidth::Points(SEARCH_WIDTH);
            let id = egui::Id::new("library-search-field");
            SearchField { id, hint: key!("pl-search"), words, width }.draw(ui, &mut self.search);
        });
        ui.separator();
        let library = self.library.get_or_insert_with(|| Library::load(home));
        let trees = library.trees(home);
        let _columns = ui.horizontal_top(|ui| {
            let _list = ui.vertical(|ui| {
                ui.set_width(CATEGORIES_WIDTH);
                for tree in &trees {
                    category(ui, words, OfTier { tier: tree.tier, node: &tree.root }, &mut self.picked);
                }
            });
            ui.separator();
            let _parts = ui.vertical(|ui| {
                let query = qymcad_words::Query::new(&self.search);
                // while searching every part of every category that matches, else the parts of the category picked
                let entries: Vec<&PartEntry> = if let Some(query) = &query {
                    let mut all = Vec::new();
                    for tree in &trees {
                        every_part(&tree.root, &mut all);
                    }
                    // only a part on the shelf is found, so the count says what the cards show
                    let matching: Vec<&PartEntry> = all
                        .into_iter()
                        .filter(|entry| {
                            let Some(shelved) = library.parts.get(&entry.id) else { return false };
                            let shown =
                                self.shown.entry(entry.id.clone()).or_insert_with(|| PartShown::of(&shelved.item));
                            matches(words, query, &entry.title, shown.manifest.as_ref())
                        })
                        .collect();
                    ui.weak(words.say(&Phrase::new(key!("pl-found-n")).with("n", Arg::count(matching.len()))));
                    matching
                } else {
                    let picked = self.picked.as_ref().and_then(|picked| {
                        let mut own = trees.iter().filter(|tree| tree.tier == picked.tier);
                        own.find_map(|tree| find(&tree.root, &picked.path))
                    });
                    let Some(node) = picked else {
                        ui.weak(words.say_key(key!("pl-pick-category")));
                        return;
                    };
                    node.parts.iter().collect()
                };
                if entries.is_empty() {
                    ui.weak(words.say_key(key!("pl-empty")));
                }
                let listed: Vec<Listed<'_>> = entries
                    .into_iter()
                    .filter_map(|entry| {
                        library.parts.get(&entry.id).map(|shelved| Listed { entry, part: &shelved.item })
                    })
                    .collect();
                let into = insert_target(read);
                let _cards = egui::ScrollArea::vertical().id_salt("library-parts").show(ui, |ui| {
                    for one in &listed {
                        let shown = self.shown.entry(one.entry.id.clone()).or_insert_with(|| PartShown::of(one.part));
                        let card =
                            Card { words, shown, title: &one.entry.title, reading: self.reading, id: &one.entry.id };
                        if card.draw(ui) == Pressed::Insert {
                            let ask = InsertPartAsk { bundle: one.part.bytes(), into };
                            asks.push(Ask::File(FileAsk::Request(FileRequest::InsertPart(ask))));
                        }
                    }
                });
            });
        });
        DialogOutcome::Open(asks)
    }
}

/// Whether a part matches what is searched: its name, its manifest's name, a word of its description or one of its
/// tags: the released search matched names and tags, and a description says what a part is for in the same words.
fn matches(words: &Words, query: &qymcad_words::Query, title: &DisplayName, manifest: Option<&PartManifest>) -> bool {
    if words.matches_name(query, title).is_some() {
        return true;
    }
    let Some(manifest) = manifest else { return false };
    let given = |text: &str| words.matches_name(query, &DisplayName::Given(text.to_owned())).is_some();
    given(&manifest.name) || given(&manifest.description) || manifest.tags.iter().any(|tag| given(tag))
}

/// Every part under a category, its sub-categories included, in the order of the tree.
fn every_part<'a>(node: &'a CategoryNode, all: &mut Vec<&'a PartEntry>) {
    all.extend(node.parts.iter());
    for child in &node.children {
        every_part(child, all);
    }
}

/// WHERE A PART OF THE LIBRARY GOES, as the released insert placed it: into the assembly worked in; with a part worked
/// in, into the assembly that holds it; else into the root.
fn insert_target(read: qymcad_session::SessionView<'_>) -> Id<ComponentRec> {
    let doc = read.doc();
    qymcad_ops::assembly_at(doc, qymcad_ops::component_worked_in(doc, read.context())).unwrap_or_else(|| doc.root())
}

/// What a card of a part was pressed for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pressed {
    /// Nothing.
    Nothing,
    /// Its Insert.
    Insert,
}

/// A CARD OF A PART: its picture (or a cube where its bundle has none), its name, its description and tags, and the
/// Insert at the right.
struct Card<'a> {
    words: &'a Words,
    shown: &'a PartShown,
    title: &'a DisplayName,
    reading: u32,
    id: &'a ResourceId,
}

impl Card<'_> {
    fn draw(&self, ui: &mut egui::Ui) -> Pressed {
        let mut pressed = Pressed::Nothing;
        let _group = ui.group(|ui| {
            let _row = ui.horizontal(|ui| {
                let side = egui::vec2(THUMB_SIDE, THUMB_SIDE);
                let name = format!("library-{}-{}", self.reading, self.id.as_str());
                let texture = self.shown.picture.as_ref().and_then(|picture| {
                    super::picture::png_texture(ui.ctx(), &name, &picture.bytes, egui::TextureOptions::LINEAR)
                });
                if let Some(texture) = texture {
                    let image = egui::Image::from_texture(egui::load::SizedTexture::new(texture.id(), side));
                    ui.add(image.corner_radius(3.0));
                } else {
                    let cube = egui::RichText::new(ph::CUBE).size(THUMB_SIDE / 2.0).weak();
                    ui.add_sized(side, egui::Label::new(cube));
                }
                let _text = ui.vertical(|ui| {
                    let manifest = self.shown.manifest.as_ref();
                    let name = manifest.map_or_else(|| self.words.name(self.title), |m| m.name.clone());
                    ui.label(egui::RichText::new(name).strong());
                    if let Some(manifest) = manifest {
                        if !manifest.description.is_empty() {
                            ui.label(egui::RichText::new(&manifest.description).weak().small());
                        }
                        if !manifest.tags.is_empty() {
                            ui.label(egui::RichText::new(manifest.tags.join(" - ")).weak().small());
                        }
                    }
                });
                let _insert = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let insert = glyph_words(ph::ARROW_SQUARE_IN, &self.words.say_key(key!("win-insert")));
                    if ui.button(insert).clicked() {
                        pressed = Pressed::Insert;
                    }
                });
            });
        });
        pressed
    }
}

/// The side of the picture of a part on its card, points: the released card's.
const THUMB_SIDE: f32 = 52.0;

/// The number of parts under a category, its sub-categories included.
fn count(node: &CategoryNode) -> usize {
    node.parts.len() + node.children.iter().map(count).sum::<usize>()
}

/// The category of a path under a node, the node itself included.
fn find<'a>(node: &'a CategoryNode, path: &CategoryPath) -> Option<&'a CategoryNode> {
    if node.category.path == *path {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, path))
}

/// A category of the tree of a tier.
#[derive(Clone, Copy)]
struct OfTier<'a> {
    tier: Tier,
    node: &'a CategoryNode,
}

/// One category of the list: a folder with its count, opened to its sub-categories when it has any.
fn category(ui: &mut egui::Ui, words: &Words, shown: OfTier<'_>, picked: &mut Option<PickedCategory>) {
    let OfTier { tier, node } = shown;
    let caption = format!("{} {} ({})", ph::FOLDER_OPEN, words.name(&node.category.title), count(node));
    let own = PickedCategory { tier, path: node.category.path.clone() };
    let here = picked.as_ref() == Some(&own);
    // by its place and not by its caption: the caption holds the count, and a folder folded stays so as parts come
    let id = ui.make_persistent_id(format!("{own:?}"));
    if node.children.is_empty() {
        if ui.selectable_label(here, caption).clicked() {
            *picked = Some(own);
        }
        return;
    }
    let _header = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true)
        .show_header(ui, |ui| {
            if ui.selectable_label(here, caption).clicked() {
                *picked = Some(own);
            }
        })
        .body(|ui| {
            for child in &node.children {
                category(ui, words, OfTier { tier, node: child }, picked);
            }
        });
}
