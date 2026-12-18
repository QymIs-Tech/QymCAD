//! THE PRINTABLE PAGE: over seeded pages of every kind of block, every text holding `<`, `>`, `&`, `"` and `'`, the
//! file holds no sign of markup but the page's own - as many as the same page of empty texts holds - and every text,
//! read back once, stands in it in the order it was given; every row of a table stands as a row with as many cells as
//! given, numbers aligned apart; every picture stands inside the file as its own bytes.

use proptest::prelude::*;
use qymcad_io::data_uri::bytes_of_base64;
use qymcad_io::{CellAlign, Page, PageBlock, PageCell, PageFact, PagePicture, PageTable, PngBytes, write_page};

/// What every text drawn starts with: a mark that stands nowhere in the markup or the styles of a page, so a text is
/// found where it was written and not in a tag.
const MARK: char = '~';

/// The texts a seed draws: the mark, then words with every sign markup is made of.
fn text() -> impl Strategy<Value = String> {
    "[a-z0-9 <>&\"']{0,12}".prop_map(|words| format!("{MARK}{words}"))
}

/// The cells a seed draws: a text, aligned as words or as a number.
fn cell() -> impl Strategy<Value = PageCell> {
    (text(), any::<bool>())
        .prop_map(|drawn| PageCell { text: drawn.0, align: if drawn.1 { CellAlign::Number } else { CellAlign::Words } })
}

/// The blocks a seed draws: every kind of block a page holds.
fn block() -> impl Strategy<Value = PageBlock> {
    prop_oneof![
        text().prop_map(PageBlock::Heading),
        prop::collection::vec((text(), text()).prop_map(|drawn| PageFact { name: drawn.0, value: drawn.1 }), 0..4)
            .prop_map(PageBlock::Facts),
        (prop::collection::vec(text(), 1..5), prop::collection::vec(prop::collection::vec(cell(), 0..5), 0..6))
            .prop_map(|drawn| PageBlock::Table(PageTable { head: drawn.0, rows: drawn.1 })),
        prop::collection::vec(
            (prop::collection::vec(any::<u8>(), 0..64), text())
                .prop_map(|drawn| PagePicture { png: PngBytes { bytes: drawn.0 }, caption: drawn.1 }),
            0..3,
        )
        .prop_map(PageBlock::Pictures),
        text().prop_map(PageBlock::Note),
        text().prop_map(PageBlock::Signature),
    ]
}

/// The pages a seed draws.
fn page() -> impl Strategy<Value = Page> {
    (text(), prop::collection::vec(block(), 0..8)).prop_map(|drawn| Page {
        title: drawn.0,
        language: "en".to_owned(),
        blocks: drawn.1,
    })
}

/// Every text of `page` in the order it is written: the title (in the head and over the page), then the texts of
/// every block - a picture's caption twice, as the words read in its place and as the words under it.
fn texts_of(page: &Page) -> Vec<String> {
    let mut texts = vec![page.title.clone(), page.title.clone()];
    for block in &page.blocks {
        match block {
            PageBlock::Heading(words) | PageBlock::Note(words) | PageBlock::Signature(words) => {
                texts.push(words.clone());
            }
            PageBlock::Facts(facts) => {
                texts.extend(facts.iter().flat_map(|fact| [fact.name.clone(), fact.value.clone()]));
            }
            PageBlock::Table(table) => {
                texts.extend(table.head.iter().cloned());
                texts.extend(table.rows.iter().flatten().map(|cell| cell.text.clone()));
            }
            PageBlock::Pictures(pictures) => {
                texts.extend(pictures.iter().flat_map(|picture| [picture.caption.clone(), picture.caption.clone()]));
            }
        }
    }
    texts
}

/// `page` with every text empty and every picture of no bytes: its markup alone.
fn markup_of(page: &Page) -> Page {
    let blocks = page
        .blocks
        .iter()
        .map(|block| match block {
            PageBlock::Heading(_) => PageBlock::Heading(String::new()),
            PageBlock::Note(_) => PageBlock::Note(String::new()),
            PageBlock::Signature(_) => PageBlock::Signature(String::new()),
            PageBlock::Facts(facts) => {
                PageBlock::Facts(facts.iter().map(|_| PageFact { name: String::new(), value: String::new() }).collect())
            }
            PageBlock::Table(table) => PageBlock::Table(PageTable {
                head: table.head.iter().map(|_| String::new()).collect(),
                rows: table
                    .rows
                    .iter()
                    .map(|row| row.iter().map(|cell| PageCell { text: String::new(), align: cell.align }).collect())
                    .collect(),
            }),
            PageBlock::Pictures(pictures) => PageBlock::Pictures(
                pictures
                    .iter()
                    .map(|_| PagePicture { png: PngBytes { bytes: Vec::new() }, caption: String::new() })
                    .collect(),
            ),
        })
        .collect();
    Page { title: String::new(), language: page.language.clone(), blocks }
}

/// The signs markup is made of.
const SIGNS: &[char] = &['<', '>', '"', '\''];

/// How many of `sign` stand in `html`.
fn count_of(html: &str, sign: char) -> usize {
    html.chars().filter(|letter| *letter == sign).count()
}

/// `html` READ AS A BROWSER READS ITS TEXT: the five entities of XML turned back into their signs, the ampersand last,
/// so a text escaped once reads back as given and one escaped twice does not.
fn read_back(html: &str) -> String {
    html.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, ..ProptestConfig::default() })]

    /// EVERY TEXT OF A PAGE IS ESCAPED ONCE AND STANDS WHERE IT WAS GIVEN: no sign of markup comes from a text, every
    /// text read back stands in the file in its order, every row of every table stands with its cells, every picture
    /// stands inside the file as its own bytes.
    #[test]
    fn every_text_of_a_page_is_escaped_once_and_every_row_and_picture_given_stands_in_the_file(page in page()) {
        let html = String::from_utf8(write_page(&page)).expect("UTF-8");
        let bare = String::from_utf8(write_page(&markup_of(&page))).expect("UTF-8");
        prop_assert!(html.starts_with("<!DOCTYPE html>"), "an HTML file");
        prop_assert!(!bare.contains(MARK), "the mark stands in the markup of a page");
        // no sign of markup comes from a text: the file holds as many as its markup alone
        for sign in SIGNS {
            prop_assert_eq!(count_of(&html, *sign), count_of(&bare, *sign), "the signs {:?}", sign);
        }
        // every text, read back once, in the order given; each text found once its mark is passed
        let read = read_back(&html);
        let mut from = 0;
        for text in texts_of(&page) {
            let found = read.get(from..).and_then(|rest| rest.find(&text));
            prop_assert!(found.is_some(), "{:?} does not stand after {} in\n{}", text, from, read);
            from += found.unwrap_or_default() + text.len();
        }
        prop_assert_eq!(count_of(&read, MARK), texts_of(&page).len(), "a text written once each");
        // every row of every table, every cell, every number aligned apart
        let rows: usize = page.blocks.iter().map(|block| match block {
            PageBlock::Table(table) => 1 + table.rows.len(),
            PageBlock::Facts(facts) => facts.len(),
            PageBlock::Heading(_) | PageBlock::Pictures(_) | PageBlock::Note(_) | PageBlock::Signature(_) => 0,
        }).sum();
        prop_assert_eq!(html.matches("<tr>").count(), rows, "a row each, and the head of each table");
        let cells = page.blocks.iter().filter_map(|block| match block {
            PageBlock::Table(table) => Some(table.rows.iter().flatten()),
            PageBlock::Heading(_)
            | PageBlock::Facts(_)
            | PageBlock::Pictures(_)
            | PageBlock::Note(_)
            | PageBlock::Signature(_) => None,
        }).flatten();
        let numbers = cells.clone().filter(|cell| cell.align == CellAlign::Number).count();
        let facts: usize = page.blocks.iter().map(|block| match block {
            PageBlock::Facts(facts) => facts.len(),
            PageBlock::Heading(_)
            | PageBlock::Table(_)
            | PageBlock::Pictures(_)
            | PageBlock::Note(_)
            | PageBlock::Signature(_) => 0,
        }).sum();
        prop_assert_eq!(html.matches("<td").count(), cells.count() + facts, "a cell each, and a value of each fact");
        prop_assert_eq!(html.matches("<td class=\"n\">").count(), numbers, "the numbers aligned apart");
        // every picture inside the file as its own bytes, in order
        let mut pictures = html.split("src=\"data:image/png;base64,").skip(1);
        for block in &page.blocks {
            let PageBlock::Pictures(given) = block else { continue };
            for picture in given {
                let held = pictures.next().and_then(|rest| rest.split('"').next());
                prop_assert_eq!(held.and_then(bytes_of_base64), Some(picture.png.bytes.clone()), "a picture's bytes");
            }
        }
        prop_assert!(pictures.next().is_none(), "a picture not given");
    }
}

/// A page and words its file must hold.
struct Holds {
    /// What is checked.
    what: &'static str,
    /// The page.
    page: Page,
    /// The words its file holds.
    words: &'static [&'static str],
}

/// A TABLE OF EVERY BLOCK ONE BY ONE: each written as its own markup, its text escaped, the language and the rule for
/// print in the head.
#[test]
fn every_kind_of_block_is_written_as_its_own_markup_with_its_text_escaped() {
    let page = |blocks: Vec<PageBlock>| Page { title: "Setup <1>".to_owned(), language: "ru".to_owned(), blocks };
    let cell = |text: &str, align: CellAlign| PageCell { text: text.to_owned(), align };
    let table = vec![
        Holds {
            what: "the head",
            page: page(Vec::new()),
            words: &[
                "<html lang=\"ru\">",
                "<title>Setup &lt;1&gt;</title>",
                "<h1>Setup &lt;1&gt;</h1>",
                "@media print",
            ],
        },
        Holds {
            what: "a heading",
            page: page(vec![PageBlock::Heading("A & B".to_owned())]),
            words: &["<h2>A &amp; B</h2>"],
        },
        Holds {
            what: "facts",
            page: page(vec![PageBlock::Facts(vec![PageFact { name: "Stock".to_owned(), value: "\"20\"".to_owned() }])]),
            words: &["<tr><th>Stock</th><td>&quot;20&quot;</td></tr>"],
        },
        Holds {
            what: "a table",
            page: page(vec![PageBlock::Table(PageTable {
                head: vec!["Tool".to_owned(), "Time".to_owned()],
                rows: vec![vec![cell("T1 <6>", CellAlign::Words), cell("1:05", CellAlign::Number)]],
            })]),
            words: &[
                "<thead><tr><th>Tool</th><th>Time</th></tr></thead>",
                "<tr><td>T1 &lt;6&gt;</td><td class=\"n\">1:05</td></tr>",
            ],
        },
        Holds {
            what: "a picture",
            page: page(vec![PageBlock::Pictures(vec![PagePicture {
                png: PngBytes { bytes: b"foobar".to_vec() },
                caption: "Top 'iso'".to_owned(),
            }])]),
            words: &[
                "alt=\"Top &apos;iso&apos;\"",
                "src=\"data:image/png;base64,Zm9vYmFy\"",
                "<figcaption>Top &apos;iso&apos;</figcaption>",
            ],
        },
        Holds {
            what: "a note",
            page: page(vec![PageBlock::Note("Turn <over>".to_owned())]),
            words: &["<p class=\"note\">Turn &lt;over&gt;</p>"],
        },
        Holds {
            what: "a signature",
            page: page(vec![PageBlock::Signature("Checked".to_owned())]),
            words: &["<p>Checked: "],
        },
    ];
    for row in table {
        let html = String::from_utf8(write_page(&row.page)).expect("UTF-8");
        for words in row.words {
            assert!(html.contains(words), "{}: {words:?} not in\n{html}", row.what);
        }
    }
}
