//! The Markdown subset, by one table: article text -> blocks.

use qymcad_help::{
    ArticleId, Block, Face, HeadingLevel, ImagePath, Link, SectionId, Slant, Span, SpanLook, TableRow, Weight, parse,
};

const BOLD_ITALIC: SpanLook = SpanLook { weight: Weight::Bold, slant: Slant::Italic, face: Face::Prose };

#[path = "common/spans.rs"]
mod spans;

use spans::{BOLD, CODE, ITALIC, Row, cell, looks, plain};

#[test]
#[expect(clippy::too_many_lines, reason = "one table: a row per construct of the Markdown subset")]
fn every_text_of_the_table_parses_into_its_blocks() {
    let rows = vec![
        Row {
            why: "headings, deeper ones at the fourth level",
            markdown: "# Title\n## Part\n##### Deep\n#nospace",
            want: vec![
                Block::Heading { level: HeadingLevel::One, spans: vec![plain("Title")] },
                Block::Heading { level: HeadingLevel::Two, spans: vec![plain("Part")] },
                Block::Heading { level: HeadingLevel::Four, spans: vec![plain("Deep")] },
                Block::Paragraph { spans: vec![plain("#nospace")] },
            ],
        },
        Row {
            why: "a paragraph wrapped by width is one paragraph",
            markdown: "one\ntwo\n\nthree",
            want: vec![
                Block::Paragraph { spans: vec![plain("one two")] },
                Block::Paragraph { spans: vec![plain("three")] },
            ],
        },
        Row {
            why: "a wrapped list item stays one item; each marker starts another",
            markdown: "- first\n  goes on\n* second\n3. third\nstill third",
            want: vec![
                Block::Bullet { spans: vec![plain("first goes on")] },
                Block::Bullet { spans: vec![plain("second")] },
                Block::Numbered { number: 3, spans: vec![plain("third still third")] },
            ],
        },
        Row {
            why: "consecutive quote lines are one quote",
            markdown: "> a\n> b\ntext",
            want: vec![Block::Quote { spans: vec![plain("a b text")] }],
        },
        Row {
            why: "a code fence keeps its lines; an unclosed one is kept too",
            markdown: "```\nx = **1**\n```\n```\nopen",
            want: vec![Block::Code { text: "x = **1**\n".into() }, Block::Code { text: "open\n".into() }],
        },
        Row { why: "a rule", markdown: "---\n-----", want: vec![Block::Rule, Block::Rule] },
        Row {
            why: "a table with a head, and one at the end of the text",
            markdown: "| a | b |\n|---|:-:|\n| 1 | 2 |",
            want: vec![Block::Table {
                head: Some(TableRow { cells: vec![cell("a"), cell("b")] }),
                rows: vec![TableRow { cells: vec![cell("1"), cell("2")] }],
            }],
        },
        Row {
            why: "a table without a head",
            markdown: "| a |\n\nafter",
            want: vec![
                Block::Table { head: None, rows: vec![TableRow { cells: vec![cell("a")] }] },
                Block::Paragraph { spans: vec![plain("after")] },
            ],
        },
        Row {
            why: "a picture and an animation on lines of their own",
            markdown: "![A hole](img/part-hole.png)\n![Growing](img/part-fillet/)",
            want: vec![
                Block::Image { path: ImagePath::new("img/part-hole.png").expect("a path"), alt: vec![plain("A hole")] },
                Block::Image { path: ImagePath::new("img/part-fillet").expect("a path"), alt: vec![plain("Growing")] },
            ],
        },
        Row {
            why: "a picture path that leaves the folder is not a picture",
            markdown: "![x](../secret.png)",
            want: vec![Block::Paragraph {
                spans: vec![
                    plain("!"),
                    Span {
                        text: "x".into(),
                        look: SpanLook::default(),
                        link: Some(Link::Unknown("../secret.png".into())),
                    },
                ],
            }],
        },
        Row {
            why: "emphasis, code and links",
            markdown: "a **b** *c* ***d*** `*[e](f)*` [g](part/08-hole) [h](https://x.org) [i](what?)",
            want: vec![Block::Paragraph {
                spans: vec![
                    plain("a "),
                    looks("b", BOLD),
                    plain(" "),
                    looks("c", ITALIC),
                    plain(" "),
                    looks("d", BOLD_ITALIC),
                    plain(" "),
                    looks("*[e](f)*", CODE),
                    plain(" "),
                    Span {
                        text: "g".into(),
                        look: SpanLook::default(),
                        link: Some(Link::Article(ArticleId::new("part/08-hole").expect("an id"))),
                    },
                    plain(" "),
                    Span { text: "h".into(), look: SpanLook::default(), link: Some(Link::Web("https://x.org".into())) },
                    plain(" "),
                    Span { text: "i".into(), look: SpanLook::default(), link: Some(Link::Unknown("what?".into())) },
                ],
            }],
        },
        Row {
            why: "a bracket that is not a link is text",
            markdown: "[a [b](c) and [d]",
            want: vec![Block::Paragraph {
                spans: vec![
                    plain("[a "),
                    Span {
                        text: "b".into(),
                        look: SpanLook::default(),
                        link: Some(Link::Article(ArticleId::new("c").expect("an id"))),
                    },
                    plain(" and [d]"),
                ],
            }],
        },
    ];
    for row in rows {
        assert_eq!(parse(row.markdown), row.want, "{}", row.why);
    }
}

/// A rule a name may pass.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Rule {
    /// An article id.
    Article,
    /// A section id.
    Section,
    /// A picture path.
    Image,
}

/// A name, and the rules that take it.
struct Name {
    text: &'static str,
    takes: &'static [Rule],
}

#[test]
fn every_name_of_the_table_is_taken_or_refused_by_each_rule() {
    let rows = [
        Name { text: "index", takes: &[Rule::Article, Rule::Section, Rule::Image] },
        Name { text: "part/08-hole", takes: &[Rule::Article, Rule::Image] },
        Name { text: "Part/08", takes: &[Rule::Image] },
        Name { text: "part/", takes: &[Rule::Image] },
        Name { text: "img/a b.png", takes: &[Rule::Image] },
        Name { text: "../x", takes: &[] },
        Name { text: "/etc/x", takes: &[] },
        Name { text: "img\\x.png", takes: &[] },
        Name { text: "c:/x.png", takes: &[] },
        Name { text: "", takes: &[] },
    ];
    for row in &rows {
        assert_eq!(ArticleId::new(row.text).is_some(), row.takes.contains(&Rule::Article), "article {:?}", row.text);
        assert_eq!(SectionId::new(row.text).is_some(), row.takes.contains(&Rule::Section), "section {:?}", row.text);
        assert_eq!(ImagePath::new(row.text).is_some(), row.takes.contains(&Rule::Image), "image {:?}", row.text);
    }
    let hole = ArticleId::new("part/08-hole").expect("an id");
    assert_eq!(hole.section().as_ref().map(SectionId::as_str), Some("part"));
    assert!(!hole.is_overview());
    assert!(ArticleId::new("part/index").expect("an id").is_overview());
    assert_eq!(ArticleId::new("index").expect("an id").section(), None);
}
