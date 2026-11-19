//! The Markdown subset the articles are written in, parsed into [`Block`]s. The one job owned here is parsing; the UI
//! draws the blocks with the colours of the scheme and the program's fonts, which a general Markdown renderer would
//! bring its own of.
//!
//! The parse is line-based: the articles are headings, paragraphs, lists, quotes, code, tables and pictures, not
//! arbitrary HTML. A line wrapped by width continues the block it began in (a list item stays one item), and a block
//! that is not closed at the end of the article (a code fence, a table) is kept rather than swallowed.

use crate::inline::spans;
use crate::{ArticleId, ImagePath};

/// How many `#` a heading may have; deeper headings are drawn at the fourth level.
const DEEPEST_HEADING: usize = 4;

/// The level of a heading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadingLevel {
    /// `#`: the title of the article.
    One,
    /// `##`: a section.
    Two,
    /// `###`.
    Three,
    /// `####` and deeper.
    Four,
}

/// The weight of a span of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Weight {
    /// Ordinary.
    #[default]
    Regular,
    /// `**bold**`.
    Bold,
}

/// The slant of a span of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Slant {
    /// Ordinary.
    #[default]
    Upright,
    /// `*italic*`.
    Italic,
}

/// The face of a span of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Face {
    /// The text face.
    #[default]
    Prose,
    /// `` `code` ``: a formula, a key, a name typed as it stands.
    Code,
}

/// How a span looks. Three independent properties, so bold italic text is expressible.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpanLook {
    /// The weight.
    pub weight: Weight,
    /// The slant.
    pub slant: Slant,
    /// The face.
    pub face: Face,
}

/// Where a link leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    /// Another article of the help (`part/08-hole`).
    Article(ArticleId),
    /// An address on the web (`https://...`), opened through the operating system.
    Web(String),
    /// A target that is neither: drawn as text with its target shown, so a broken link stays visible.
    Unknown(String),
}

impl Link {
    /// The link of a target as an article writes it.
    pub(crate) fn of(target: &str) -> Link {
        if target.starts_with("https://") || target.starts_with("http://") {
            return Link::Web(target.to_owned());
        }
        ArticleId::new(target).map_or_else(|| Link::Unknown(target.to_owned()), Link::Article)
    }
}

/// A run of text with one look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    /// The text.
    pub text: String,
    /// How it looks.
    pub look: SpanLook,
    /// Where it leads, when it is a link: a help without cross-references is a stack of loose sheets.
    pub link: Option<Link>,
}

/// A cell of a table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The text of the cell.
    pub spans: Vec<Span>,
}

/// A row of a table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableRow {
    /// The cells, left to right.
    pub cells: Vec<Cell>,
}

/// A block of an article.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// A heading.
    Heading {
        /// Its level.
        level: HeadingLevel,
        /// Its text.
        spans: Vec<Span>,
    },
    /// A paragraph.
    Paragraph {
        /// Its text.
        spans: Vec<Span>,
    },
    /// An item of a bulleted list (`- ` or `* `).
    Bullet {
        /// Its text.
        spans: Vec<Span>,
    },
    /// An item of a numbered list (`3. `).
    Numbered {
        /// The number written.
        number: u32,
        /// Its text.
        spans: Vec<Span>,
    },
    /// A quote (`> `); consecutive quote lines are one quote.
    Quote {
        /// Its text.
        spans: Vec<Span>,
    },
    /// A fenced code block, shown as written.
    Code {
        /// The lines, each ending in a newline.
        text: String,
    },
    /// A horizontal rule (`---`).
    Rule,
    /// A table: its `| ... |` lines run without empty lines between them; a `|---|` line makes the line above it
    /// the head.
    Table {
        /// The head row, when a separator line follows it.
        head: Option<TableRow>,
        /// The rows of data.
        rows: Vec<TableRow>,
    },
    /// A picture or an animation on a line of its own, with its caption: the caption is always shown, it says what
    /// to look at.
    Image {
        /// The picture.
        path: ImagePath,
        /// The caption.
        alt: Vec<Span>,
    },
}

/// The kind of the multi-line block being collected.
#[derive(Clone, Copy)]
enum Open {
    Paragraph,
    Bullet,
    Numbered(u32),
    Quote,
}

/// The state of the parse between lines.
struct Parser {
    out: Vec<Block>,
    lines: Vec<String>,
    open: Open,
    code: Option<String>,
    table: Vec<String>,
}

/// The blocks of an article.
#[must_use]
pub fn parse(markdown: &str) -> Vec<Block> {
    let mut parser =
        Parser { out: Vec::new(), lines: Vec::new(), open: Open::Paragraph, code: None, table: Vec::new() };
    for line in markdown.lines() {
        parser.line(line);
    }
    parser.close();
    parser.close_table();
    if let Some(text) = parser.code.take() {
        parser.out.push(Block::Code { text });
    }
    parser.out
}

impl Parser {
    /// One line of the article.
    fn line(&mut self, line: &str) {
        if self.code_line(line) {
            return;
        }
        let text = line.trim();
        // A table is collected whole: its head is told from its data only by the separator on the next line.
        if text.starts_with('|') && text.len() > 1 {
            self.close();
            self.table.push(text.to_owned());
            return;
        }
        self.close_table();
        if text.is_empty() {
            self.close();
        } else if !self.single_line_block(text) {
            self.continued(text);
        }
    }

    /// A line inside or opening a code fence; true when the line belongs to code.
    fn code_line(&mut self, line: &str) -> bool {
        let fence = line.trim_start().starts_with("```");
        if let Some(text) = self.code.as_mut() {
            if fence {
                let text = std::mem::take(text);
                self.out.push(Block::Code { text });
                self.code = None;
            } else {
                text.push_str(line);
                text.push('\n');
            }
            return true;
        }
        if fence {
            self.close();
            self.close_table();
            self.code = Some(String::new());
        }
        fence
    }

    /// A picture, a rule or a heading: blocks of one line. True when the line was one.
    fn single_line_block(&mut self, text: &str) -> bool {
        if let Some(block) = image_line(text) {
            self.close();
            self.out.push(block);
            return true;
        }
        if text.starts_with("---") && text.chars().all(|c| c == '-') {
            self.close();
            self.out.push(Block::Rule);
            return true;
        }
        let hashes = text.chars().take_while(|c| *c == '#').count();
        if hashes > 0 && text.get(hashes..).is_some_and(|rest| rest.starts_with(' ')) {
            self.close();
            let level = match hashes.min(DEEPEST_HEADING) {
                1 => HeadingLevel::One,
                2 => HeadingLevel::Two,
                3 => HeadingLevel::Three,
                _ => HeadingLevel::Four,
            };
            let spans = spans(text.get(hashes + 1..).unwrap_or_default().trim());
            self.out.push(Block::Heading { level, spans });
            return true;
        }
        false
    }

    /// A line that opens a list item or a quote, or continues what is open.
    fn continued(&mut self, text: &str) {
        if let Some(rest) = text.strip_prefix("> ") {
            // Consecutive quote lines are one quote, where consecutive list markers are separate items.
            if !matches!(self.open, Open::Quote) {
                self.close();
                self.open = Open::Quote;
            }
            self.lines.push(rest.to_owned());
            return;
        }
        if let Some(rest) = text.strip_prefix("- ").or_else(|| text.strip_prefix("* ")) {
            self.close();
            self.open = Open::Bullet;
            self.lines.push(rest.to_owned());
            return;
        }
        if let Some((number, rest)) = text.split_once(". ")
            && let Ok(number) = number.parse::<u32>()
        {
            self.close();
            self.open = Open::Numbered(number);
            self.lines.push(rest.to_owned());
            return;
        }
        // The continuation of whatever is open: articles are wrapped by width, not by meaning.
        self.lines.push(text.to_owned());
    }

    /// Close the open multi-line block as the kind it began as.
    fn close(&mut self) {
        if !self.lines.is_empty() {
            let spans = spans(&self.lines.join(" "));
            self.lines.clear();
            self.out.push(match self.open {
                Open::Paragraph => Block::Paragraph { spans },
                Open::Bullet => Block::Bullet { spans },
                Open::Numbered(number) => Block::Numbered { number, spans },
                Open::Quote => Block::Quote { spans },
            });
        }
        self.open = Open::Paragraph;
    }

    /// Close the collected table.
    fn close_table(&mut self) {
        if self.table.is_empty() {
            return;
        }
        let mut head = None;
        let mut rows: Vec<TableRow> = Vec::new();
        for line in std::mem::take(&mut self.table) {
            if is_separator(&line) {
                // A separator makes the line above it the head; out of place it is skipped, since bars drawn as data
                // are worse than none.
                if head.is_none() && !rows.is_empty() {
                    head = Some(rows.remove(0));
                }
                continue;
            }
            let cells = line
                .trim_start_matches('|')
                .trim_end_matches('|')
                .split('|')
                .map(|cell| Cell { spans: spans(cell.trim()) })
                .collect();
            rows.push(TableRow { cells });
        }
        self.out.push(Block::Table { head, rows });
    }
}

/// A picture on a line of its own: `![caption](img/part-hole.png)`; none for anything else, a path that could leave
/// the help folder included.
fn image_line(text: &str) -> Option<Block> {
    let rest = text.strip_prefix("![")?;
    let (alt, rest) = rest.split_once("](")?;
    let path = ImagePath::new(rest.strip_suffix(')')?)?;
    Some(Block::Image { path, alt: spans(alt) })
}

/// The separator line of a table head: `|---|:--:|`.
fn is_separator(line: &str) -> bool {
    line.trim_matches('|').split('|').all(|cell| {
        let cell = cell.trim();
        !cell.is_empty() && cell.chars().all(|c| c == '-' || c == ':')
    })
}
