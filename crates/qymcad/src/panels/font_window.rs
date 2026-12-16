//! THE WINDOW OF THE FONTS of the machine, opened by the font button of the text tool, as the released program opened
//! its own window rather than the system's (`font_picker_window`, written for every system alike; the system's
//! chooser only behind "From a file..."). A search by name, the count found, and a row per face of the shelf with
//! its name written in its own face, so the face is seen before it is taken; a face that cannot write its own name
//! (an icon font: thousands of glyphs and not one letter) is shown in the interface font and takes no click. A row
//! clicked puts the face into the field of the tool and closes the window. The one job owned here: the window and
//! what a row of it asks.

use std::collections::BTreeMap;

use egui_phosphor::regular as ph;
use qymcad_fonts::{FontFace, FontSource, PLAIN_STYLE, bake_line};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView, ShellRequest};
use qymcad_tool::FontDoor;
use qymcad_words::{Query, Words};

use crate::ask::{Ask, FontAsk};
use crate::program::Program;

/// The window of the fonts.
pub(crate) const FONTS: &str = "fonts";

/// The height of a row, points: the released 26.
const ROW: f32 = 26.0;
/// The most the list stands before it scrolls, points: the released 420.
const LIST: f32 = 420.0;
/// The width of the search box, points: the released 200.
const SEARCH: f32 = 200.0;
/// The width the window opens at, points: the released 460.
const WIDTH: f32 = 460.0;
/// The room left above and below the name in a row, points: the released name at the row less 10.
const ROW_ROOM: f32 = 10.0;

/// The window and what it keeps: the search typed and the names baked in their faces, by face.
#[derive(Default)]
pub(crate) struct FontWindow {
    search: String,
    baked: BTreeMap<String, Option<egui::TextureHandle>>,
}

impl Dialog<Ask> for FontWindow {
    fn id(&self) -> DialogId {
        DialogId::new(FONTS)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::TEXT_AA, key!("font-window"))
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(WIDTH, LIST)
    }

    fn crossed(&mut self, _view: &dyn PanelView) -> Vec<Ask> {
        vec![Ask::Font(FontAsk::Left)]
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let words = &world.words;
        let mut asks = Vec::new();
        let _search = ui.horizontal(|ui| {
            let id = egui::Id::new("font-search");
            qymcad_ui::SearchField {
                id,
                hint: key!("font-search"),
                words,
                width: qymcad_ui::FieldWidth::Points(SEARCH),
            }
            .draw(ui, &mut self.search);
            let file =
                ui.button(words.say_key(key!("font-from-file"))).on_hover_text(words.say_key(key!("opt-pick-font")));
            if file.clicked() {
                asks.push(Ask::Font(FontAsk::FromFile));
            }
        });
        // the system's chooser takes over: the window goes, its choice coming back to the field as a file
        if asks.iter().any(|ask| matches!(ask, Ask::Font(FontAsk::FromFile))) {
            return DialogOutcome::Closed(asks);
        }
        let shown = found(world.fonts.shelf().faces(), &self.search, words);
        let found = Phrase::new(key!("font-found")).with("n", Arg::count(shown.len()));
        ui.label(words.say(&found));
        ui.separator();
        let mut chosen = None;
        let _list = egui::ScrollArea::vertical().max_height(LIST).show_rows(ui, ROW, shown.len(), |ui, range| {
            for face in shown.iter().skip(range.start).take(range.len()) {
                if self.row(ui, program, face).clicked() {
                    chosen = Some(*face);
                }
            }
        });
        if let Some(face) = chosen {
            asks.push(Ask::Font(FontAsk::Face(field_text(face))));
            return DialogOutcome::Closed(asks);
        }
        DialogOutcome::Open(asks)
    }
}

/// ESC WHILE THE WINDOW STANDS is the window's: taken from the frame before the tool it was opened for reads the keys,
/// it closes the window and leaves the tool at its stage, as the released window closed on any Esc. The field the
/// window fills stands while it is open and is let go by every way it closes; were it ever left behind, the one Esc
/// taken here lets it go, so no second Esc is lost.
pub(crate) fn esc_taken(ctx: &egui::Context, program: &Program) -> Vec<Ask> {
    if program.hand.font_for.is_none()
        || !ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        return Vec::new();
    }
    vec![Ask::Font(FontAsk::Left), Ask::Shell(ShellRequest::Close(DialogId::new(FONTS)))]
}

impl FontWindow {
    /// One row: the name in its own face where the face writes it, else in the interface font and taking no click;
    /// the file under the pointer, which tells two editions of one name apart.
    fn row(&mut self, ui: &mut egui::Ui, program: &Program, face: &FontFace) -> egui::Response {
        let name = row_text(face);
        let fonts = &program.world.fonts;
        let writes = fonts.writes(face, &name);
        let sense = if writes { egui::Sense::click() } else { egui::Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), sense);
        let response = response.on_hover_text(source_text(face));
        if response.hovered() && writes {
            ui.painter().rect_filled(rect, 2.0, ui.visuals().widgets.hovered.bg_fill);
        }
        let ink = ui.visuals().strong_text_color();
        let left = rect.left_center() + egui::vec2(8.0, 0.0);
        let texture = if writes { self.baked(ui.ctx(), program, face, &name) } else { None };
        if let Some(texture) = texture {
            let size = texture.size_vec2();
            let at = egui::Rect::from_min_size(rect.left_top() + egui::vec2(8.0, (ROW - size.y) / 2.0), size);
            let mut mesh = egui::Mesh::with_texture(texture.id());
            mesh.add_rect_with_uv(at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), ink);
            ui.painter().add(egui::Shape::mesh(mesh));
        } else {
            // a face that cannot write its name is marked so in the interface font: chosen by mistake it writes nothing
            let mark = if writes { name } else { format!("{} {name}", ph::WARNING) };
            let font = egui::TextStyle::Body.resolve(ui.style());
            let _drawn = ui.painter().text(left, egui::Align2::LEFT_CENTER, mark, font, ink);
        }
        response
    }

    /// The name of `face` baked in the face itself at the height of a row, once per face.
    fn baked(
        &mut self,
        ctx: &egui::Context,
        program: &Program,
        face: &FontFace,
        name: &str,
    ) -> Option<egui::TextureHandle> {
        let id = format!("{}#{}", source_text(face), face.index);
        self.baked
            .entry(id.clone())
            .or_insert_with(|| {
                let bytes = program.world.fonts.bytes(face).ok()?;
                let line = bake_line(&bytes, ROW - ROW_ROOM, name)?;
                let pixels = line.coverage().iter().map(|a| egui::Color32::from_white_alpha(*a)).collect();
                let image = egui::ColorImage::new([line.width(), line.height()], pixels);
                Some(ctx.load_texture(id, image, egui::TextureOptions::LINEAR))
            })
            .clone()
    }
}

/// The faces whose row holds what is typed in the search box, by the one rule of a search ([`Words::matches_given`]):
/// the family or the style, whatever the case; every face when nothing is typed.
fn found<'f>(faces: &'f [FontFace], search: &str, words: &Words) -> Vec<&'f FontFace> {
    let query = Query::new(search);
    faces
        .iter()
        .filter(|face| query.as_ref().is_none_or(|query| words.matches_given(query, &row_text(face)).is_some()))
        .collect()
}

/// What a row says of a face: its family and style, and the file that tells it from a namesake.
fn row_text(face: &FontFace) -> String {
    let named = if face.style.is_empty() { face.family.clone() } else { format!("{} {}", face.family, face.style) };
    match &face.note {
        Some(note) => format!("{named} ({note})"),
        None => named,
    }
}

/// Where a face comes from, in words: its file, or the family of the face baked into the program.
fn source_text(face: &FontFace) -> String {
    match &face.source {
        FontSource::File { path } => path.display().to_string(),
        FontSource::Bundled => face.family.clone(),
    }
}

/// What the field of the font is given for a face, so the text tool takes that very face: its family for the plain
/// face it takes by its family ("Regular"), its whole name "family style" for any other, the file of a face with a
/// namesake in another file, which a name would not tell apart.
fn field_text(face: &FontFace) -> String {
    if face.note.is_some()
        && let FontSource::File { path } = &face.source
    {
        return path.display().to_string();
    }
    if face.style == PLAIN_STYLE { face.family.clone() } else { format!("{} {}", face.family, face.style) }
}

#[cfg(test)]
mod tests;
