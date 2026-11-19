//! The blocks the program writes into an article follow its text, in the order given, and never land in another
//! article: checked for every article of a small help, each given blocks of its own and blocks meant for another.

use std::borrow::Cow;

use qymcad_help::{ArticleId, Block, Generated, HelpFile, HelpIndex, SectionId, Span, WorkbenchHelp};
use qymcad_phrase::{LanguageCode, MessageKey, key};

/// The articles of the test help, each with a text of its own.
const ARTICLES: [&str; 3] = ["index", "part/01-extrude", "part/02-hole"];

/// The test help.
fn help() -> HelpIndex {
    let files = ARTICLES
        .iter()
        .map(|id| HelpFile {
            path: format!("en/{id}.md"),
            bytes: Cow::Owned(format!("# {id}\nThe written text of {id}").into_bytes()),
        })
        .chain([HelpFile { path: "en/part/index.md".to_owned(), bytes: Cow::Owned(b"# Part".to_vec()) }])
        .collect();
    HelpIndex::from_files(files)
}

/// A paragraph saying `text`.
fn said(text: &str) -> Block {
    Block::Paragraph { spans: vec![Span::plain(text)] }
}

#[test]
fn every_article_gets_its_own_generated_blocks_after_its_text_in_order_and_no_other() {
    let help = help();
    let english = help.language(&[LanguageCode::english()]);
    let sections = [WorkbenchHelp {
        section: SectionId::new("part").expect("a section"),
        title: MessageKey::Builtin(key!("help-section-part")),
        order: 1,
    }];
    let generated: Vec<Generated> = ARTICLES
        .iter()
        .flat_map(|id| {
            let article = ArticleId::new(id).expect("an id");
            [
                Generated { article: article.clone(), blocks: vec![said(&format!("first of {id}"))] },
                Generated { article, blocks: vec![said(&format!("second of {id}")), Block::Rule] },
            ]
        })
        .collect();
    for id in ARTICLES {
        let article = help.article(&english, &ArticleId::new(id).expect("an id"), &sections).expect("the article");
        let mut wanted = article.blocks();
        wanted.extend([said(&format!("first of {id}")), said(&format!("second of {id}")), Block::Rule]);
        assert_eq!(article.blocks_with(&generated), wanted, "{id}");
        assert_eq!(article.blocks_with(&[]), article.blocks(), "{id}: nothing generated, the text alone");
    }
}

#[test]
fn a_span_of_plain_text_and_a_span_of_code_differ_only_by_their_face() {
    for text in ["", "Ctrl+Z", "a longer text, with a comma"] {
        let plain = Span::plain(text);
        let code = Span::code(text);
        assert_eq!(plain.text, text);
        assert_eq!(code.text, text);
        assert_eq!(plain.look.face, qymcad_help::Face::Prose);
        assert_eq!(code.look.face, qymcad_help::Face::Code);
        assert_eq!(plain.look.weight, code.look.weight);
        assert_eq!(plain.link, None);
        assert_eq!(code.link, None);
    }
}
