//! The drawing of a help article: the blocks [`qymcad_help::parse`] made, in the colours of the scheme and the fonts
//! of the program. A general Markdown renderer would bring colours and fonts of its own; the parse lives in the help
//! crate, the drawing here, and nothing else draws an article.

use egui::load::SizedTexture;
use egui::{Grid, Id, Image, Link as LinkWidget, RichText, Sense, Ui};
use qymcad_help::{Block, Face, HeadingLevel, ImagePath, Link, Slant, Span, TableRow, Weight};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_scheme::{Palette, Role};
use qymcad_words::Words;

use crate::look::role_colour;
use crate::voice::{NoticeSize, say};

/// The size of the body text of an article, in points.
const BODY_SIZE: f32 = 14.0;
/// The size of a picture's caption, in points: a step below the body, it says what to look at.
const CAPTION_SIZE: f32 = 12.5;
/// The indent of a list item or a quote, in points.
const INDENT: f32 = 14.0;
/// The radius of a bullet's dot, in points.
const BULLET_RADIUS: f32 = 2.5;
/// The room a bullet takes before the words, in points.
const BULLET_ROOM: f32 = 10.0;
/// The space above a block, in points.
const BLOCK_GAP: f32 = 3.0;
/// The space around a picture or a rule, in points.
const WIDE_GAP: f32 = 6.0;
/// The margin inside a code block, in points.
const CODE_MARGIN: f32 = 6.0;
/// The rounding of a code block and a picture, in points.
const ROUNDING: f32 = 4.0;
/// The gap between the columns of a table, in points.
const COLUMN_GAP: f32 = 16.0;
/// The gap between the rows of a table, in points.
const ROW_GAP: f32 = 4.0;

/// The pictures of the help, as textures the toolkit can draw. The caller loads them (the help index holds their
/// bytes) and keeps them; an animation is a folder of frames, and which frame stands is the caller's to say.
pub trait Pictures {
    /// The texture of a picture, or none when it cannot be shown.
    fn picture(&self, path: &ImagePath) -> Option<SizedTexture>;
}

/// What an article is drawn with.
pub struct MarkdownView<'a> {
    /// The id the article's tables are told apart under: each table keeps its column widths under its own id.
    pub id: Id,
    /// The colours of the scheme.
    pub palette: &'a Palette,
    /// The words of the person's language.
    pub words: &'a Words,
    /// The pictures.
    pub pictures: &'a dyn Pictures,
}

/// Draws the blocks of an article; the link the person clicked, if any: another article of the help or an address
/// on the web, which the caller follows.
pub fn markdown(ui: &mut Ui, blocks: &[Block], view: &MarkdownView<'_>) -> Option<Link> {
    let mut clicked = None;
    let mut tables = 0_usize;
    for block in blocks {
        let line = Line { view, size: BODY_SIZE, heading: Heading::No, colour: Role::TextStrong, lead: Lead::None };
        match block {
            Block::Heading { level, spans } => {
                let look = heading_look(*level);
                ui.add_space(look.gap);
                let heading = Line { size: look.size, heading: Heading::Yes, ..line };
                note(&mut clicked, spans_line(ui, spans, &heading));
                if matches!(level, HeadingLevel::One | HeadingLevel::Two) {
                    ui.separator();
                }
            }
            Block::Paragraph { spans } => {
                ui.add_space(BLOCK_GAP);
                note(&mut clicked, spans_line(ui, spans, &line));
            }
            Block::Bullet { spans } => note(&mut clicked, spans_line(ui, spans, &Line { lead: Lead::Dot, ..line })),
            Block::Numbered { number, spans } => {
                note(&mut clicked, spans_line(ui, spans, &Line { lead: Lead::Number(*number), ..line }));
            }
            Block::Quote { spans } => {
                note(&mut clicked, spans_line(ui, spans, &Line { colour: Role::TextDim, lead: Lead::Indent, ..line }));
            }
            Block::Code { text } => code_block(ui, text, view),
            Block::Rule => {
                ui.add_space(WIDE_GAP);
                ui.separator();
            }
            Block::Table { head, rows } => {
                note(&mut clicked, table(ui, head.as_ref(), rows, &Table { view, number: tables }));
                tables += 1;
            }
            Block::Image { path, alt } => {
                ui.add_space(WIDE_GAP);
                picture(ui, path, view);
                if !alt.is_empty() {
                    // The caption always, not only when the picture is missing: it says what to look at.
                    let caption = Line { size: CAPTION_SIZE, colour: Role::TextDim, ..line };
                    note(&mut clicked, spans_line(ui, alt, &caption));
                }
                ui.add_space(WIDE_GAP);
            }
        }
    }
    clicked
}

/// Keeps the first link clicked.
fn note(clicked: &mut Option<Link>, link: Option<Link>) {
    if clicked.is_none() {
        *clicked = link;
    }
}

/// Whether a line is a heading: its spans are all bold.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Heading {
    Yes,
    No,
}

/// What stands before the words of a line.
#[derive(Clone, Copy)]
enum Lead {
    /// Nothing.
    None,
    /// An indent (a quote).
    Indent,
    /// An indent and a dot (a bulleted item).
    Dot,
    /// An indent and the number written (a numbered item).
    Number(u32),
}

/// How one line of an article is set.
#[derive(Clone, Copy)]
struct Line<'a> {
    view: &'a MarkdownView<'a>,
    size: f32,
    heading: Heading,
    colour: Role,
    lead: Lead,
}

/// The size of a heading and the space above it, in points.
#[derive(Clone, Copy)]
struct HeadingLook {
    size: f32,
    gap: f32,
}

/// The look of a heading of each level: the title close under the top, the sections set off from what precedes them.
fn heading_look(level: HeadingLevel) -> HeadingLook {
    match level {
        HeadingLevel::One => HeadingLook { size: 22.0, gap: 2.0 },
        HeadingLevel::Two => HeadingLook { size: 17.0, gap: 8.0 },
        HeadingLevel::Three => HeadingLook { size: 15.0, gap: 8.0 },
        HeadingLevel::Four => HeadingLook { size: BODY_SIZE, gap: 8.0 },
    }
}

/// One line of spans, wrapped to the width at hand while the spans run on: a paragraph does not break at every bold
/// word. Answers the link clicked.
fn spans_line(ui: &mut Ui, spans: &[Span], line: &Line<'_>) -> Option<Link> {
    let mut clicked = None;
    let _line = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        lead(ui, line);
        for span in spans {
            if let Some(link) = span_widget(ui, span, line) {
                clicked = Some(link);
            }
        }
    });
    clicked
}

/// What stands before the words: an indent, a drawn dot (a glyph of a font could be missing and show a box), or the
/// number of the item in words.
fn lead(ui: &mut Ui, line: &Line<'_>) {
    match line.lead {
        Lead::None => {}
        Lead::Indent => ui.add_space(INDENT),
        Lead::Dot => {
            ui.add_space(INDENT);
            let (rect, _response) = ui.allocate_exact_size(egui::vec2(BULLET_ROOM, line.size), Sense::hover());
            let dot = egui::pos2(rect.left() + BULLET_RADIUS, rect.center().y);
            ui.painter().circle_filled(dot, BULLET_RADIUS, role_colour(line.view.palette, Role::TextDim));
        }
        Lead::Number(number) => {
            ui.add_space(INDENT);
            let written = Phrase::new(key!("help-list-number")).with("number", Arg::count(number));
            ui.label(RichText::new(line.view.words.say(&written)).size(line.size).strong());
        }
    }
}

/// One span: a label, or a link in the colour of an action and underlined - nobody clicks text that differs in no way
/// from the text beside it. A link that leads nowhere known is drawn as text with its target on hover, so it stays
/// visible as broken. Answers the link clicked.
fn span_widget(ui: &mut Ui, span: &Span, line: &Line<'_>) -> Option<Link> {
    let palette = line.view.palette;
    let mut text = RichText::new(span.text.as_str()).size(line.size).color(role_colour(palette, line.colour));
    if span.look.face == Face::Code {
        text = text.monospace().color(role_colour(palette, Role::Active));
    }
    if span.look.weight == Weight::Bold || line.heading == Heading::Yes {
        text = text.strong();
    }
    if span.look.slant == Slant::Italic {
        text = text.italics();
    }
    match &span.link {
        Some(Link::Unknown(target)) => {
            let _broken = ui.label(text.color(role_colour(palette, Role::ErrorMild))).on_hover_text(target.as_str());
            None
        }
        Some(target) => {
            let shown = text.color(role_colour(palette, Role::Active)).underline();
            if ui.add(LinkWidget::new(shown)).clicked() { Some(target.clone()) } else { None }
        }
        None => {
            ui.label(text);
            None
        }
    }
}

/// A fenced code block, as written, on the panel colour.
fn code_block(ui: &mut Ui, text: &str, view: &MarkdownView<'_>) {
    ui.add_space(BLOCK_GAP);
    let fill = role_colour(view.palette, Role::PanelBg);
    let _code = egui::Frame::NONE.fill(fill).inner_margin(CODE_MARGIN).corner_radius(ROUNDING).show(ui, |ui| {
        let colour = role_colour(view.palette, Role::TextStrong);
        ui.label(RichText::new(text.trim_end()).monospace().color(colour));
    });
}

/// A picture to the width of the article but no larger than itself: a stretched screenshot reads as a blur, and a
/// button is exactly what has to be made out in it. A picture that cannot be shown is said, with its path: an empty
/// space reads as a broken program.
fn picture(ui: &mut Ui, path: &ImagePath, view: &MarkdownView<'_>) {
    if let Some(texture) = view.pictures.picture(path) {
        let width = texture.size.x.min(ui.available_width());
        let height = texture.size.y * width / texture.size.x.max(1.0);
        ui.add(Image::from_texture(texture).fit_to_exact_size(egui::vec2(width, height)).corner_radius(ROUNDING));
    } else {
        let missing = Phrase::new(key!("help-picture-missing")).with("path", Arg::Text(path.as_str().to_owned()));
        let notice = Notice { tone: Tone::Warning, phrase: missing };
        let _said = say(ui, &notice, NoticeSize::Small, view.palette, view.words);
    }
}

/// A table of an article and its number among the article's tables.
struct Table<'a> {
    view: &'a MarkdownView<'a>,
    number: usize,
}

/// A table, striped so the eye does not slide onto the neighbouring row. Each table keeps its column widths under an
/// id of its own: two tables under one id share their widths. A short row is padded with empty cells, or the next row
/// would shift into another row's columns. Answers the link clicked.
fn table(ui: &mut Ui, head: Option<&TableRow>, rows: &[TableRow], table: &Table<'_>) -> Option<Link> {
    let columns = head.iter().copied().chain(rows).map(|row| row.cells.len()).max().unwrap_or(1).max(1);
    let line =
        Line { view: table.view, size: BODY_SIZE, heading: Heading::No, colour: Role::TextStrong, lead: Lead::None };
    let mut clicked = None;
    ui.add_space(ROW_GAP);
    let _grid = Grid::new(table.view.id.with(table.number))
        .striped(true)
        .num_columns(columns)
        .spacing(egui::vec2(COLUMN_GAP, ROW_GAP))
        .show(ui, |ui| {
            if let Some(head) = head {
                note(&mut clicked, table_row(ui, head, columns, &Line { heading: Heading::Yes, ..line }));
            }
            for row in rows {
                note(&mut clicked, table_row(ui, row, columns, &line));
            }
        });
    ui.add_space(ROW_GAP);
    clicked
}

/// One row of a table, padded to `columns` cells.
fn table_row(ui: &mut Ui, row: &TableRow, columns: usize, line: &Line<'_>) -> Option<Link> {
    let mut clicked = None;
    for cell in &row.cells {
        note(&mut clicked, spans_line(ui, &cell.spans, line));
    }
    for _ in row.cells.len()..columns {
        ui.allocate_space(egui::Vec2::ZERO);
    }
    ui.end_row();
    clicked
}
