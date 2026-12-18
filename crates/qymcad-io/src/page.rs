//! A PRINTABLE PAGE: a document for a person to read and print, written as one HTML file with its pictures inside (PNG
//! as `data:` addresses) and its own styles, a rule for print among them - opened by any browser, printed or saved as
//! PDF from there. No words of its own: every text comes in as it is to be read. The one job owned here: a [`Page`]
//! made the bytes of its file, every text escaped once here.

use std::fmt::Write as _;

use crate::PngBytes;
use crate::data_uri::base64_of;
use crate::xml::escape;

/// The styles of every page: a sans font, tables with lines, a picture no wider than the page, and for print a page of
/// A4 with margins of 12 mm whose tables repeat their heads and are never cut through a row. Plain CSS, no file beside.
const STYLE: &str = "body{font-family:sans-serif;font-size:10.5pt;margin:16px;color:#111}\
h1{font-size:15pt;margin:0 0 6px}h2{font-size:12pt;margin:14px 0 4px}\
table{border-collapse:collapse;width:100%;margin:4px 0}th,td{border:1px solid #999;padding:2px 5px;text-align:left;\
vertical-align:top}th{background:#eee}td.n{text-align:right;font-variant-numeric:tabular-nums}\
figure{margin:6px 0;display:inline-block}figure img{max-width:100%;display:block}figcaption{font-size:9pt;color:#444}\
.pics{display:flex;gap:8px;flex-wrap:wrap}.note{border:1px solid #c60;padding:3px 6px;margin:3px 0}\
@media print{@page{size:A4;margin:12mm}body{margin:0}thead{display:table-header-group}tr{break-inside:avoid}\
h2{break-after:avoid}}";

/// A PAGE: its title, the language of its words and what stands on it, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// The title, also the name of the browser's tab.
    pub title: String,
    /// The language of its words (`en`, `ru`): what the browser hyphenates and reads aloud by.
    pub language: String,
    /// What stands on it.
    pub blocks: Vec<PageBlock>,
}

/// One thing standing on a page.
#[derive(Clone, Debug, PartialEq)]
pub enum PageBlock {
    /// A heading of a part of the page.
    Heading(String),
    /// Names and their values, two columns.
    Facts(Vec<PageFact>),
    /// A table: its head and its rows.
    Table(PageTable),
    /// Pictures side by side.
    Pictures(Vec<PagePicture>),
    /// Words set apart: a warning, a step done by hand.
    Note(String),
    /// Room for a person to write by hand: a line with words before it.
    Signature(String),
}

/// A name and its value.
#[derive(Clone, Debug, PartialEq)]
pub struct PageFact {
    /// The name.
    pub name: String,
    /// The value.
    pub value: String,
}

/// A table of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct PageTable {
    /// The words over its columns.
    pub head: Vec<String>,
    /// Its rows, each as many cells as the head, or fewer.
    pub rows: Vec<Vec<PageCell>>,
}

/// One cell of a table.
#[derive(Clone, Debug, PartialEq)]
pub struct PageCell {
    /// Its words.
    pub text: String,
    /// How they are aligned.
    pub align: CellAlign,
}

/// How the words of a cell are aligned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellAlign {
    /// To the left: words.
    Words,
    /// To the right, figures of one width: numbers.
    Number,
}

/// A picture of a page and the words under it.
#[derive(Clone, Debug, PartialEq)]
pub struct PagePicture {
    /// The picture.
    pub png: PngBytes,
    /// The words under it, also read in its place where it cannot be shown.
    pub caption: String,
}

/// THE BYTES OF THE FILE OF `page`: UTF-8 HTML, every text escaped, every picture inside it.
#[must_use]
pub fn write_page(page: &Page) -> Vec<u8> {
    let mut html = String::new();
    let _ = write!(
        html,
        "<!DOCTYPE html>\n<html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{}</title><style>{STYLE}</style>\
         </head><body>\n<h1>{}</h1>\n",
        escape(&page.language),
        escape(&page.title),
        escape(&page.title),
    );
    for block in &page.blocks {
        block_into(&mut html, block);
    }
    html.push_str("</body></html>\n");
    html.into_bytes()
}

/// `block` written into `html`.
fn block_into(html: &mut String, block: &PageBlock) {
    match block {
        PageBlock::Heading(words) => {
            let _ = writeln!(html, "<h2>{}</h2>", escape(words));
        }
        PageBlock::Facts(facts) => {
            html.push_str("<table class=\"facts\">");
            for fact in facts {
                let _ = write!(html, "<tr><th>{}</th><td>{}</td></tr>", escape(&fact.name), escape(&fact.value));
            }
            html.push_str("</table>\n");
        }
        PageBlock::Table(table) => table_into(html, table),
        PageBlock::Pictures(pictures) => {
            html.push_str("<div class=\"pics\">");
            for picture in pictures {
                let caption = escape(&picture.caption);
                let _ = write!(
                    html,
                    "<figure><img alt=\"{caption}\" src=\"data:image/png;base64,{}\"><figcaption>{caption}</figcaption>\
                     </figure>",
                    base64_of(&picture.png.bytes),
                );
            }
            html.push_str("</div>\n");
        }
        PageBlock::Note(words) => {
            let _ = writeln!(html, "<p class=\"note\">{}</p>", escape(words));
        }
        PageBlock::Signature(words) => {
            let _ = writeln!(html, "<p>{}: ________________________</p>", escape(words));
        }
    }
}

/// `table` written into `html`: its head repeated on every printed page.
fn table_into(html: &mut String, table: &PageTable) {
    html.push_str("<table><thead><tr>");
    for head in &table.head {
        let _ = write!(html, "<th>{}</th>", escape(head));
    }
    html.push_str("</tr></thead><tbody>");
    for row in &table.rows {
        html.push_str("<tr>");
        for cell in row {
            let class = match cell.align {
                CellAlign::Words => "",
                CellAlign::Number => " class=\"n\"",
            };
            let _ = write!(html, "<td{class}>{}</td>", escape(&cell.text));
        }
        html.push_str("</tr>");
    }
    html.push_str("</tbody></table>\n");
}
