//! THE PAGE OF THE COLOUR SCHEMES: the schemes side by side (the built-in ones marked by a moon or a sun, the
//! person's own by a pencil), a copy of one made, an own one edited, written to its file, renamed or deleted, and the
//! editor itself: the name, light or dark, whether the interface is painted, the shading, every colour by its group,
//! and a sample of a sketch painted by the scheme being edited.
//!
//! The edits go in live, with no Apply button: choosing a shade blind - close the window, look, come back - is
//! impossible. Writing to the file is a button of its own: until it is pressed the edit is a draft, and a restart
//! brings back what the file holds. A built-in scheme is never edited: "Make my own copy" makes one and edits it.
//!
//! The page answers what the person asked ([`SchemeEdit`]); the program carries it out on its shelf of schemes.

use crate::glyph_words;
use egui::{CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};
use egui_phosphor::regular as ph;
use qymcad_home::ResourceId;
use qymcad_math::Rgb;
use qymcad_phrase::key;
use qymcad_scheme::{Brightness, InterfacePaint, Palette, Role, RoleGroup, Shading, ShadingPart};
use qymcad_words::Words;

use crate::look::colour;

/// What the person asked of the page of the schemes.
#[derive(Clone, Debug, PartialEq)]
pub enum SchemeEdit {
    /// This scheme chosen.
    Choose(ResourceId),
    /// A copy of the scheme shown made the person's own, and chosen.
    Duplicate,
    /// The person's scheme shown deleted; the dark one chosen.
    Delete,
    /// The draft of the person's scheme written to its file.
    Save,
    /// The person's scheme shown renamed; its id and its file stay.
    Rename(String),
    /// Light or dark.
    Brightness(Brightness),
    /// The interface painted, or left in the toolkit's stock look.
    Interface(InterfacePaint),
    /// The shading numbers.
    Shading(Shading),
    /// One colour.
    Colour(RoleColour),
}

/// A colour of one role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoleColour {
    /// The role.
    pub role: Role,
    /// Its colour.
    pub colour: Rgb,
}

/// Whether the editor of the person's scheme stands open under the buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Editing {
    /// Closed: the buttons only.
    #[default]
    Closed,
    /// Open.
    Open,
}

/// The page's own state between frames, owned by the caller: the editor open or not, the name being typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SchemePageState {
    editing: Editing,
    rename: String,
    /// The scheme the name being typed belongs to: another scheme shown starts from its own name.
    renaming: Option<ResourceId>,
}

impl SchemePageState {
    /// Opens the editor: a scheme just made is edited at once.
    pub fn open(&mut self) {
        self.editing = Editing::Open;
    }
}

/// What the page shows: every scheme in the order of the list, the scheme chosen with its draft, the words.
pub struct SchemePageView<'a> {
    /// Every scheme: the built-in ones, then the person's.
    pub schemes: &'a [&'a Palette],
    /// The scheme in force, with the person's edits not yet written.
    pub shown: &'a Palette,
    /// The words of the page.
    pub words: &'a Words,
    /// What the last edit of the schemes came to (made, written, deleted, refused), said under the buttons as the
    /// released page said it.
    pub note: Option<&'a qymcad_notice::Notice>,
}

/// The width of the sample of a sketch, points.
const SAMPLE_WIDTH: f32 = 280.0;
/// The height of the sample of a sketch, points.
const SAMPLE_HEIGHT: f32 = 120.0;

/// Draws the page of the schemes; answers what the person asked, in the order asked.
pub fn scheme_page(ui: &mut Ui, view: &SchemePageView<'_>, state: &mut SchemePageState) -> Vec<SchemeEdit> {
    let words = view.words;
    let say = |key| words.say_key(key);
    let mut edits = Vec::new();
    let _list = ui.horizontal_wrapped(|ui| {
        for scheme in view.schemes {
            let mark = match (scheme.is_built_in(), scheme.brightness()) {
                (false, _) => ph::PENCIL_SIMPLE,
                (true, Brightness::Light) => ph::SUN,
                (true, Brightness::Dark) => ph::MOON,
            };
            let lit = scheme.id() == view.shown.id();
            let name = words.name(&scheme.display_name());
            if ui.selectable_label(lit, glyph_words(mark, &name)).clicked()
                && !lit
                && let Some(id) = ResourceId::new(scheme.id())
            {
                edits.push(SchemeEdit::Choose(id));
            }
        }
    });
    let own = !view.shown.is_built_in();
    let _buttons = ui.horizontal(|ui| {
        if own {
            if ui.button(glyph_words(ph::PALETTE, &say(key!("scheme-edit")))).clicked() {
                state.editing = match state.editing {
                    Editing::Closed => Editing::Open,
                    Editing::Open => Editing::Closed,
                };
            }
            if ui.button(glyph_words(ph::TRASH, &say(key!("scheme-delete")))).clicked() {
                state.editing = Editing::Closed;
                edits.push(SchemeEdit::Delete);
            }
            if ui.button(glyph_words(ph::FLOPPY_DISK, &say(key!("scheme-save")))).clicked() {
                edits.push(SchemeEdit::Save);
            }
        } else if ui.button(glyph_words(ph::PALETTE, &say(key!("scheme-duplicate")))).clicked() {
            state.editing = Editing::Open;
            edits.push(SchemeEdit::Duplicate);
        }
    });
    if let Some(note) = view.note {
        let _note = crate::voice::say(ui, note, crate::voice::NoticeSize::Small, view.shown, words);
    }
    if own && state.editing == Editing::Open {
        edits.extend(editor(ui, view, state));
    }
    edits
}

/// THE EDITOR of the person's scheme: the name, light or dark, the interface painted, the shading, the sample of a
/// sketch, every colour by its group.
fn editor(ui: &mut Ui, view: &SchemePageView<'_>, state: &mut SchemePageState) -> Vec<SchemeEdit> {
    let words = view.words;
    let say = |key| words.say_key(key);
    let palette = view.shown;
    let mut edits = Vec::new();
    ui.separator();
    let id = ResourceId::new(palette.id());
    if state.renaming != id {
        state.renaming = id;
        state.rename = words.name(&palette.display_name());
    }
    let _name = ui.horizontal(|ui| {
        ui.label(say(key!("scheme-name")));
        let _field = ui.add(egui::TextEdit::singleline(&mut state.rename).desired_width(180.0));
        if ui.button(say(key!("scheme-rename"))).clicked() {
            edits.push(SchemeEdit::Rename(state.rename.trim().to_owned()));
        }
    });
    let mut light = palette.brightness() == Brightness::Light;
    if ui.checkbox(&mut light, say(key!("scheme-is-light"))).changed() {
        edits.push(SchemeEdit::Brightness(if light { Brightness::Light } else { Brightness::Dark }));
    }
    let mut painted = palette.interface() == InterfacePaint::Painted;
    if ui.checkbox(&mut painted, say(key!("scheme-ui-on"))).on_hover_text(say(key!("scheme-ui-on-hint"))).changed() {
        edits.push(SchemeEdit::Interface(if painted { InterfacePaint::Painted } else { InterfacePaint::Stock }));
    }
    let _shading = egui::CollapsingHeader::new(say(key!("scheme-shading"))).show(ui, |ui| {
        let mut shading = palette.shading();
        let mut changed = false;
        for part in ShadingPart::ALL {
            let number = shading_number(&mut shading, *part);
            let slider = egui::Slider::new(number, 0.0..=1.0).text(say(part.key()));
            changed |= ui.add(slider).on_hover_text(say(part.hint())).changed();
        }
        if changed {
            edits.push(SchemeEdit::Shading(shading));
        }
    });
    sample(ui, palette);
    let groups: Vec<RoleGroup> = RoleGroup::ALL.to_vec();
    let mut place = 0;
    while let Some(group) = groups.get(place).copied() {
        match group.section() {
            None => {
                edits.extend(role_group(ui, palette, group, words));
                place += 1;
            }
            Some(section) => {
                // the groups of a section stand under its one heading, each a heading of its own inside
                let inside: Vec<RoleGroup> =
                    groups.iter().skip(place).take_while(|other| other.section() == Some(section)).copied().collect();
                place += inside.len();
                let _section =
                    egui::CollapsingHeader::new(say(section.key())).id_salt(section.key().as_str()).show(ui, |ui| {
                        for group in inside {
                            edits.extend(role_group(ui, palette, group, words));
                        }
                    });
            }
        }
    }
    edits
}

/// One group of colours: a heading, and under it every role of the group with its colour button.
fn role_group(ui: &mut Ui, palette: &Palette, group: RoleGroup, words: &Words) -> Vec<SchemeEdit> {
    let mut edits = Vec::new();
    let caption = words.say_key(group.key());
    let _group = egui::CollapsingHeader::new(caption).id_salt(group.key().as_str()).show(ui, |ui| {
        egui::Grid::new(group.key().as_str()).num_columns(2).spacing([8.0, 2.0]).show(ui, |ui| {
            for role in group.roles() {
                let was = palette.colour(role);
                let mut rgb = [was.r, was.g, was.b];
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    let [r, g, b] = rgb;
                    edits.push(SchemeEdit::Colour(RoleColour { role, colour: Rgb { r, g, b } }));
                }
                let caption = words.say_key(role.key());
                match role.token() {
                    Some(token) => ui.label(format!("{caption} (--{token})")),
                    None => ui.label(caption),
                };
                ui.end_row();
            }
        });
    });
    edits
}

/// The number of `shading` a part of it names.
fn shading_number(shading: &mut Shading, part: ShadingPart) -> &mut f32 {
    match part {
        ShadingPart::FloorBody => &mut shading.floor_body,
        ShadingPart::FloorMesh => &mut shading.floor_mesh,
        ShadingPart::FloorViewcube => &mut shading.floor_viewcube,
        ShadingPart::Lighten => &mut shading.body_lift.lighten,
        ShadingPart::Saturate => &mut shading.body_lift.saturate,
    }
}

/// A SAMPLE OF A SKETCH painted by the scheme being edited, so a colour changed is seen at once: the axes, a line, a
/// construction line, a driven line, the points of the three states, a constraint's badge and a dimension.
fn sample(ui: &mut Ui, palette: &Palette) {
    let (rect, _response) = ui.allocate_exact_size(vec2(SAMPLE_WIDTH, SAMPLE_HEIGHT), Sense::hover());
    let painter = ui.painter_at(rect);
    let paint = |role| colour(palette.colour(role));
    painter.rect_filled(rect, CornerRadius::same(4), paint(Role::ViewportBg));
    let at = |x: f32, y: f32| -> Pos2 { rect.min + vec2(x, y) };
    let thin = |role| Stroke::new(1.0, paint(role));
    let line = |role| Stroke::new(2.0, paint(role));
    painter.line_segment([at(20.0, 100.0), at(SAMPLE_WIDTH - 10.0, 100.0)], thin(Role::SketchAxisX));
    painter.line_segment([at(20.0, 10.0), at(20.0, 110.0)], thin(Role::SketchAxisY));
    painter.line_segment([at(40.0, 80.0), at(150.0, 80.0)], line(Role::SketchLine));
    painter.line_segment([at(150.0, 80.0), at(150.0, 30.0)], line(Role::SketchDriven));
    dashed(&painter, &Dash { from: at(40.0, 80.0), to: at(150.0, 30.0), stroke: line(Role::SketchConstruction) });
    for point in [
        SamplePoint { at: at(40.0, 80.0), role: Role::SketchPointDefined },
        SamplePoint { at: at(150.0, 80.0), role: Role::SketchPointFree },
        SamplePoint { at: at(150.0, 30.0), role: Role::SketchPointConflict },
    ] {
        painter.circle_filled(point.at, 3.5, paint(point.role));
    }
    let badge = Rect::from_center_size(at(95.0, 92.0), Vec2::splat(14.0));
    painter.rect_stroke(badge, CornerRadius::same(2), thin(Role::ConstraintOk), StrokeKind::Inside);
    let _badge = painter.text(
        badge.center(),
        egui::Align2::CENTER_CENTER,
        ph::EQUALS,
        FontId::proportional(10.0),
        paint(Role::ConstraintOk),
    );
    let dim_y = 18.0;
    painter.line_segment([at(40.0, dim_y), at(150.0, dim_y)], thin(Role::Dimension));
    for x in [40.0, 150.0] {
        painter.line_segment([at(x, dim_y - 4.0), at(x, 78.0)], thin(Role::DimHelper));
    }
    let _text = painter.text(
        at(95.0, dim_y - 2.0),
        egui::Align2::CENTER_BOTTOM,
        "110",
        FontId::proportional(12.0),
        paint(Role::Dimension),
    );
    let _driven = painter.text(
        at(175.0, 55.0),
        egui::Align2::LEFT_CENTER,
        "(50)",
        FontId::proportional(12.0),
        paint(Role::DimensionDriven),
    );
}

/// A point of the sample and the role it is painted by.
struct SamplePoint {
    at: Pos2,
    role: Role,
}

/// A dashed line of the sample.
struct Dash {
    from: Pos2,
    to: Pos2,
    stroke: Stroke,
}

/// Paints a dashed line: a construction line reads as one only dashed.
fn dashed(painter: &egui::Painter, dash: &Dash) {
    let dash_length = qymcad_math::single(qymcad_raster::CONSTRUCTION_DASH);
    let _dashes = painter.add(egui::Shape::dashed_line(&[dash.from, dash.to], dash.stroke, dash_length, dash_length));
}
