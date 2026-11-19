//! The parser reads exactly the markup the articles are written in: a table between paragraphs, a list item and a
//! quote wrapped by width, brackets and stars inside code; and no article of the shipped help uses markup the parser
//! would draw raw.

use qymcad_help::{ArticleId, Block, HeadingLevel, HelpIndex, Link, Span, SpanLook, TableRow, parse};

use crate::every_article;
use crate::spans::{BOLD, CODE, ITALIC, Row, cell, looks, plain};

/// A span of plain text linking to an article.
fn linked(text: &str, article: ArticleId) -> Span {
    Span { text: text.to_owned(), look: SpanLook::default(), link: Some(Link::Article(article)) }
}

/// Every case of the release's parser checks, text -> blocks.
#[test]
fn every_text_of_the_release_parses_into_its_blocks() {
    let rows = vec![
        Row {
            why: "every construct an article is written with",
            markdown: "# A heading\n\nA paragraph with **bold**, *italics* and `code`.\n\n- an item\n1. the first\n\n\
                       > a quote\n\n```\ncode\n```\n\n---\n",
            want: vec![
                Block::Heading { level: HeadingLevel::One, spans: vec![plain("A heading")] },
                Block::Paragraph {
                    spans: vec![
                        plain("A paragraph with "),
                        looks("bold", BOLD),
                        plain(", "),
                        looks("italics", ITALIC),
                        plain(" and "),
                        looks("code", CODE),
                        plain("."),
                    ],
                },
                Block::Bullet { spans: vec![plain("an item")] },
                Block::Numbered { number: 1, spans: vec![plain("the first")] },
                Block::Quote { spans: vec![plain("a quote")] },
                Block::Code { text: "code\n".into() },
                Block::Rule,
            ],
        },
        Row {
            why: "a table between two paragraphs: its head apart, its rows, and both paragraphs kept",
            markdown: "Before.\n\n| Kind | Freedom |\n|---|---|\n| Rigid | nothing |\n\
                       | Slider | along the axis |\n\nAfter.\n",
            want: vec![
                Block::Paragraph { spans: vec![plain("Before.")] },
                Block::Table {
                    head: Some(TableRow { cells: vec![cell("Kind"), cell("Freedom")] }),
                    rows: vec![
                        TableRow { cells: vec![cell("Rigid"), cell("nothing")] },
                        TableRow { cells: vec![cell("Slider"), cell("along the axis")] },
                    ],
                },
                Block::Paragraph { spans: vec![plain("After.")] },
            ],
        },
        Row {
            why: "an item, a numbered item and a quote wrapped by width stay whole, and no tail becomes a paragraph",
            markdown: "- **The viewport** \u{2014} the engine, the projection,\n  the shading.\n- the second item\n\n\
                       1. the first,\n  with a wrap\n\n> a quote,\n> continued\n",
            want: vec![
                Block::Bullet {
                    spans: vec![
                        looks("The viewport", BOLD),
                        plain(" \u{2014} the engine, the projection, the shading."),
                    ],
                },
                Block::Bullet { spans: vec![plain("the second item")] },
                Block::Numbered { number: 1, spans: vec![plain("the first, with a wrap")] },
                Block::Quote { spans: vec![plain("a quote, continued")] },
            ],
        },
        Row {
            why: "a link keeps its text and target, brackets inside code stay brackets",
            markdown: "see [holes](part/08-hole) and `a[0]`",
            want: vec![Block::Paragraph {
                spans: vec![
                    plain("see "),
                    linked("holes", ArticleId::new("part/08-hole").expect("an id")),
                    plain(" and "),
                    looks("a[0]", CODE),
                ],
            }],
        },
        Row {
            why: "stars inside code are stars, not emphasis",
            markdown: "the formula `len*2` and `a**b`",
            want: vec![Block::Paragraph {
                spans: vec![plain("the formula "), looks("len*2", CODE), plain(" and "), looks("a**b", CODE)],
            }],
        },
    ];
    let mut wrong: Vec<String> = Vec::new();
    for row in rows {
        let got = parse(row.markdown);
        if got != row.want {
            wrong.push(format!("{}:\n  got  {got:?}\n  want {:?}", row.why, row.want));
        }
    }
    assert!(wrong.is_empty(), "{} texts:\n{}", wrong.len(), wrong.join("\n"));
}

/// Markup the parser does not read, outside code: it reaches the window as raw text, where the site, with a full
/// Markdown, draws it, and the two drift apart unseen.
struct Unread {
    mark: &'static str,
    what: &'static str,
}

const UNREAD: [Unread; 2] = [Unread { mark: "~~", what: "struck-through text" }, Unread { mark: "<br", what: "HTML" }];

/// No article of any language leaks a table line into a paragraph, writes markup the parser does not read, or nests a
/// list the parser draws flat.
#[test]
fn every_article_uses_only_the_markup_the_parser_reads() {
    let help = HelpIndex::embedded();
    let mut wrong: Vec<String> = Vec::new();
    for text in every_article(&help) {
        for block in parse(&text.markdown) {
            if let Block::Paragraph { spans } = block
                && joined(&spans).contains('|')
            {
                wrong.push(format!("{}: a table line read as a paragraph: {:?}", text.place(), joined(&spans)));
            }
        }
        let mut in_code = false;
        for (number, line) in text.markdown.lines().enumerate() {
            if line.trim_start().starts_with("```") {
                in_code = !in_code;
                continue;
            }
            if in_code {
                continue;
            }
            for unread in UNREAD.iter().filter(|unread| line.contains(unread.mark)) {
                wrong.push(format!("{}:{}: {} ({})", text.place(), number + 1, unread.what, unread.mark));
            }
            let body = line.trim_start();
            if body.len() < line.len() && (body.starts_with("- ") || body.starts_with("* ")) {
                wrong.push(format!("{}:{}: a nested list, drawn flat", text.place(), number + 1));
            }
        }
    }
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}

/// The text of a run of spans, joined as the window draws them in one line.
fn joined(spans: &[Span]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}
