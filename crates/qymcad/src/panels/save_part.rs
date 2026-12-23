//! A COMPONENT SAVED AS A PART OF THE LIBRARY, from the menu of its row, as the released window asked it: the name
//! (the component's, offered), a description, tags, the category (typed, or one of the person's picked by a click)
//! and the picture of the part, drawn when the window opens. Save, live once a name is typed, hands the session the
//! one request that writes the part into the person's library; Cancel and Esc write nothing.

use qymcad_ui::glyph_words;
use std::collections::BTreeMap;

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, ComponentRec, Id};
use qymcad_io::{PartManifest, PngBytes};
use qymcad_library::{CategoryPath, Library, PartPlace};
use qymcad_phrase::key;
use qymcad_raster::{CpuRenderer, PixelSize};
use qymcad_session::{FileRequest, SavePartAsk};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};

use super::dialogs::SAVE_PART;
use crate::ask::{Ask, FileAsk};
use crate::program::{Program, World};

/// The side of the picture saved with a part, pixels.
const PICTURE_SIDE: u32 = 256;
/// The side the picture is shown at in the window, points: the released window's.
const SHOWN_SIDE: f32 = 150.0;
/// The width of a field of the window, points.
const FIELD_WIDTH: f32 = 240.0;

/// The windows of this module.
pub(crate) fn all() -> Vec<Box<dyn Dialog<Ask>>> {
    vec![Box::new(SavePart::default())]
}

/// A COMPONENT ASKED TO BE SAVED AS A PART: which one, its picture drawn at the asking, and the how-many-th asking it
/// is, so the window takes each asking once and the person's typing after it.
#[derive(Clone, Debug)]
pub(crate) struct SavePartAsked {
    /// The component.
    pub(crate) component: Id<ComponentRec>,
    /// Its picture: the home view of its bodies alone; `None` when it has none to draw.
    pub(crate) picture: Option<PngBytes>,
    /// The how-many-th asking it is.
    pub(crate) number: u64,
}

/// THE ASKING TO SAVE `component`, its picture drawn now from what the view shows of it, the how-many-th after
/// `before`.
pub(crate) fn asked(world: &World, component: Id<ComponentRec>, before: Option<&SavePartAsked>) -> SavePartAsked {
    let mut cache = qymcad_scene::SceneCache::on(world.pool.budget());
    let scene = crate::scene::scene_cut(world, &crate::scene::HeldAsk::default(), &mut cache, None);
    let part = qymcad_scene::part_scene(&scene, component);
    let mut renderer = CpuRenderer::new(world.pool.budget());
    let size = PixelSize { width: PICTURE_SIDE, height: PICTURE_SIDE };
    let picture = qymcad_raster::thumbnail(&mut renderer, &part, &world.looks.palette, size)
        .ok()
        .and_then(|picture| picture.png().ok())
        .map(|bytes| PngBytes { bytes });
    let number = before.map_or(1, |before| before.number.wrapping_add(1));
    SavePartAsked { component, picture, number }
}

/// A field of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Field {
    /// The name of the part.
    Name,
    /// A line or two about it.
    Description,
    /// Words to find it by, comma separated.
    Tags,
    /// The category it goes into, its folders split by `/`.
    Category,
}

/// What the person typed into the window.
#[derive(Default)]
struct SavePart {
    /// The asking the fields were filled for.
    number: u64,
    /// What is typed in each field.
    typed: BTreeMap<Field, String>,
    /// The categories of the person's library, read when the window takes an asking.
    known: Vec<CategoryPath>,
}

impl Dialog<Ask> for SavePart {
    fn id(&self) -> DialogId {
        DialogId::new(SAVE_PART)
    }

    fn modality(&self) -> Modality {
        Modality::Modal
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::PACKAGE, key!("io-save-as-part"))
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let Some(asked) = &program.hand.saving_part else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let words = &world.words;
        let read = world.session.read();
        if self.number != asked.number {
            let name = crate::panels::said_name(words, read.doc(), AnyId::Component(asked.component));
            let known = Library::load(read.home()).my_categories();
            let typed = BTreeMap::from([(Field::Name, name)]);
            *self = SavePart { number: asked.number, typed, known };
        }
        let _top = ui.horizontal(|ui| {
            picture(ui, words, asked);
            let _fields = ui.vertical(|ui| {
                let field = |ui: &mut egui::Ui, caption, text: &mut String, hint: Option<qymcad_phrase::Key>| {
                    ui.label(words.say_key(caption));
                    let mut edit = egui::TextEdit::singleline(text).desired_width(FIELD_WIDTH);
                    if let Some(hint) = hint {
                        edit = edit.hint_text(words.say_key(hint));
                    }
                    let _typed = ui.add(edit);
                };
                for row in FIELDS {
                    field(ui, row.caption, self.typed.entry(row.field).or_default(), row.hint);
                }
            });
        });
        // a category of the person's library picked by a click, as the released window offered the folders it had
        if !self.known.is_empty() {
            let _known = ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(words.say_key(key!("io-existing"))).weak().small());
                for path in &self.known {
                    let spelled = path.to_string();
                    if ui.small_button(spelled.as_str()).clicked() {
                        let _was = self.typed.insert(Field::Category, spelled);
                    }
                }
            });
        }
        ui.separator();
        // Save stands greyed while no name is typed or the category is no path of folders
        let named = !self.text(Field::Name).is_empty() && CategoryPath::parse(self.text(Field::Category)).is_some();
        let mut saved = false;
        let mut cancelled = ui.input(|input| input.key_pressed(egui::Key::Escape));
        let _row = ui.horizontal(|ui| {
            let save = glyph_words(ph::FLOPPY_DISK, &words.say_key(key!("io-save")));
            saved = ui.add_enabled(named, egui::Button::new(save)).clicked();
            cancelled |= ui.button(words.say_key(key!("io-cancel"))).clicked();
            ui.label(egui::RichText::new(words.say_key(key!("io-to-my-parts"))).weak().small());
        });
        if saved && let Some(request) = self.request(asked) {
            return DialogOutcome::Closed(vec![Ask::File(FileAsk::Request(request))]);
        }
        if cancelled {
            return DialogOutcome::Closed(Vec::new());
        }
        DialogOutcome::Open(Vec::new())
    }
}

impl SavePart {
    /// What is typed in `field`, trimmed.
    fn text(&self, field: Field) -> &str {
        self.typed.get(&field).map_or("", |text| text.trim())
    }

    /// The request of the part typed: its place by the category typed (the top of the person's library when none),
    /// its manifest by the fields, its picture; `None` for a category that is no path.
    fn request(&self, asked: &SavePartAsked) -> Option<FileRequest> {
        let category = CategoryPath::parse(self.text(Field::Category))?;
        let name = self.text(Field::Name).to_owned();
        let tags = self.text(Field::Tags).split(',').map(str::trim).filter(|tag| !tag.is_empty()).map(str::to_owned);
        let description = self.text(Field::Description).to_owned();
        let manifest = PartManifest { name: name.clone(), description, tags: tags.collect(), author: String::new() };
        let place = PartPlace { category, title: name };
        let ask = SavePartAsk { component: asked.component, place, manifest, thumbnail: asked.picture.clone() };
        Some(FileRequest::SavePart(ask))
    }
}

/// A field of the window as it is drawn: which, its caption and the hint in it while it is empty.
struct FieldRow {
    field: Field,
    caption: qymcad_phrase::Key,
    hint: Option<qymcad_phrase::Key>,
}

/// The fields, in the released order.
const FIELDS: [FieldRow; 4] = [
    FieldRow { field: Field::Name, caption: key!("io-name"), hint: None },
    FieldRow { field: Field::Description, caption: key!("io-description"), hint: Some(key!("io-description-example")) },
    FieldRow { field: Field::Tags, caption: key!("io-tags"), hint: Some(key!("io-comma-separated")) },
    FieldRow { field: Field::Category, caption: key!("io-category"), hint: Some(key!("io-category-example")) },
];

/// The picture of the part, or a cube with "no preview" where there is none.
fn picture(ui: &mut egui::Ui, words: &qymcad_words::Words, asked: &SavePartAsked) {
    let side = egui::vec2(SHOWN_SIDE, SHOWN_SIDE);
    let name = format!("save-part-{}", asked.number);
    let texture = asked
        .picture
        .as_ref()
        .and_then(|picture| super::picture::png_texture(ui.ctx(), &name, &picture.bytes, egui::TextureOptions::LINEAR));
    if let Some(texture) = texture {
        let image = egui::Image::from_texture(egui::load::SizedTexture::new(texture.id(), side));
        ui.add(image.corner_radius(4.0));
    } else {
        let words = format!("{}\n{}", ph::CUBE, words.say_key(key!("io-no-preview")));
        ui.add_sized(side, egui::Label::new(egui::RichText::new(words).weak()));
    }
}
