//! The contract over the help the program ships: every file is read, every article of every language has a title,
//! every picture and article link points at something that exists and every picture is shown somewhere, and the
//! text speaks to the person at the part.

use std::collections::BTreeSet;

use qymcad_help::{ArticleId, Block, HelpIndex, HelpLanguage, Link, Presence, SectionId, Span, WorkbenchHelp};
use qymcad_phrase::{Key, LanguageCode, MessageKey, key};

#[path = "common/spans.rs"]
mod spans;

#[path = "embedded/help_complete.rs"]
mod help_complete;

#[path = "embedded/help_general.rs"]
mod help_general;

#[path = "embedded/help_language.rs"]
mod help_language;

#[path = "embedded/help_markup.rs"]
mod help_markup;

#[path = "embedded/help_search.rs"]
mod help_search;

/// A section of the shipped help as the program registers it.
struct Registered {
    folder: &'static str,
    title: Key,
}

/// The shipped sections in reading order.
const SECTIONS: &[Registered] = &[
    Registered { folder: "start", title: key!("help-section-start") },
    Registered { folder: "general", title: key!("help-section-general") },
    Registered { folder: "sketch", title: key!("help-section-sketch") },
    Registered { folder: "part", title: key!("help-section-part") },
    Registered { folder: "assembly", title: key!("help-section-assembly") },
    Registered { folder: "machining", title: key!("help-section-machining") },
];

/// The shipped sections, registered.
fn sections() -> Vec<WorkbenchHelp> {
    SECTIONS
        .iter()
        .zip(1_u16..)
        .map(|(registered, order)| WorkbenchHelp {
            section: SectionId::new(registered.folder).expect("a section"),
            title: MessageKey::Builtin(registered.title),
            order,
        })
        .collect()
}

/// The developer's words, each from an article that once carried it: the person at the part needs what to press,
/// what happens and what to do if it did not work, not how the program is made or why a decision was right.
const DEVELOPER_WORDS: &[&str] = &[
    "ядра",
    "ядро ",
    "персистент",
    "якобиан",
    "ранг я",
    " сторож",
    "это не лень",
    "честнее, чем",
    "не поломка, а",
    "не побочный эффект",
    "собран из того же",
    "это была та самая",
    "kernel",
    "persistent name",
    "jacobian",
    "that is not laziness",
    "more honest than",
    "not a fault but",
    "not a side effect",
    "built from the same place",
    "that was exactly the stumble",
];

/// The characters besides ASCII and letters an article may show outside code: the same set as the catalogue's.
const ALLOWED_SYMBOLS: &[char] = &[
    '\u{2014}', '\u{2013}', '\u{AB}', '\u{BB}', '\u{201C}', '\u{201D}', '\u{201E}', '\u{2018}', '\u{2019}', '\u{2026}',
    '\u{B7}', '\u{B0}', '\u{D7}', '\u{B2}', '\u{B3}', '\u{2116}', '\u{A0}',
];

/// Every language with its articles' text, the articles of every shipped section.
fn every_article(help: &HelpIndex) -> Vec<Text> {
    let sections = sections();
    let mut out = Vec::new();
    for language in help.languages() {
        for entry in help.every_article(&language) {
            let article = help.article(&language, &entry.id, &sections);
            if entry.presence == Presence::Own
                && let Some(article) = article
            {
                out.push(Text { language: language.clone(), id: entry.id, markdown: article.markdown.to_owned() });
            }
        }
    }
    out
}

/// An article's own text in one language.
struct Text {
    language: HelpLanguage,
    id: ArticleId,
    markdown: String,
}

impl Text {
    /// Where the text is, for a message.
    fn place(&self) -> String {
        format!("{}/{}", self.language.as_str(), self.id.as_str())
    }
}

/// Every span of a block list.
fn spans_of(blocks: &[Block]) -> Vec<&Span> {
    let mut out = Vec::new();
    for block in blocks {
        match block {
            Block::Heading { spans, .. }
            | Block::Paragraph { spans }
            | Block::Bullet { spans }
            | Block::Numbered { spans, .. }
            | Block::Quote { spans }
            | Block::Image { alt: spans, .. } => out.extend(spans),
            Block::Table { head, rows } => {
                for row in head.iter().chain(rows) {
                    for cell in &row.cells {
                        out.extend(&cell.spans);
                    }
                }
            }
            Block::Code { .. } | Block::Rule => {}
        }
    }
    out
}

#[test]
fn every_file_of_the_shipped_help_is_read_and_english_and_russian_are_there() {
    let help = HelpIndex::embedded();
    assert!(help.unread().is_empty(), "{:?}", help.unread());
    let codes: Vec<String> = help.languages().iter().map(|code| code.as_str().to_owned()).collect();
    assert!(codes.contains(&"en".to_owned()) && codes.contains(&"ru".to_owned()), "{codes:?}");
    assert!(help.every_article(&help.language(&[LanguageCode::english()])).len() > 50, "suspiciously few articles");
}

#[test]
fn every_article_of_every_language_has_a_title_and_is_in_the_contents() {
    let help = HelpIndex::embedded();
    let sections = sections();
    let mut wrong: Vec<String> = Vec::new();
    for language in help.languages() {
        let contents = help.contents(&language, &sections);
        let listed: BTreeSet<ArticleId> = contents
            .root
            .iter()
            .chain(contents.sections.iter().flat_map(|section| &section.articles))
            .map(|entry| entry.id.clone())
            .collect();
        for entry in help.every_article(&language) {
            if entry.title == entry.id.as_str() {
                wrong.push(format!("{}/{}: no `# ` title", language.as_str(), entry.id.as_str()));
            }
            if !listed.contains(&entry.id) {
                wrong.push(format!("{}/{}: in no registered section", language.as_str(), entry.id.as_str()));
            }
        }
    }
    assert!(wrong.is_empty(), "{} articles:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_link_and_picture_points_at_something_and_every_picture_is_shown() {
    let help = HelpIndex::embedded();
    let mut wrong: Vec<String> = Vec::new();
    let mut shown = BTreeSet::new();
    let english = help.language(&[LanguageCode::english()]);
    let articles: BTreeSet<ArticleId> = help.every_article(&english).into_iter().map(|entry| entry.id).collect();
    for text in every_article(&help) {
        let blocks = qymcad_help::parse(&text.markdown);
        for block in &blocks {
            if let Block::Image { path, .. } = block {
                if help.image(path).is_none() {
                    wrong.push(format!("{}: no picture {}", text.place(), path.as_str()));
                }
                shown.insert(path.clone());
            }
        }
        for span in spans_of(&blocks) {
            match &span.link {
                Some(Link::Article(id)) if !articles.contains(id) => {
                    wrong.push(format!("{}: no article {}", text.place(), id.as_str()));
                }
                Some(Link::Unknown(target)) => wrong.push(format!("{}: a link to {target}", text.place())),
                Some(Link::Article(_) | Link::Web(_)) | None => {}
            }
        }
    }
    for image in help.images() {
        if !shown.contains(&image) {
            wrong.push(format!("the picture {} is shown by no article", image.as_str()));
        }
    }
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_article_speaks_to_the_person_at_the_part() {
    let help = HelpIndex::embedded();
    let mut wrong: Vec<String> = Vec::new();
    for text in every_article(&help) {
        let low = text.markdown.to_lowercase();
        for word in DEVELOPER_WORDS.iter().filter(|word| low.contains(**word)) {
            wrong.push(format!("{}: the developer's `{word}`", text.place()));
        }
        let heads: Vec<&str> = text.markdown.lines().filter(|line| line.starts_with("## ")).collect();
        let unique: BTreeSet<&&str> = heads.iter().collect();
        if unique.len() != heads.len() {
            wrong.push(format!("{}: a section is written twice", text.place()));
        }
        let mut in_code = false;
        for line in text.markdown.lines() {
            if line.trim_start().starts_with("```") {
                in_code = !in_code;
                continue;
            }
            let odd = line.chars().filter(|c| !(c.is_ascii() || c.is_alphabetic() || ALLOWED_SYMBOLS.contains(c)));
            for c in odd.filter(|_| !in_code) {
                wrong.push(format!("{}: the symbol U+{:04X} in {:?}", text.place(), u32::from(c), line.trim()));
            }
        }
    }
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_translated_article_tells_as_many_sections_as_the_english_one() {
    let help = HelpIndex::embedded();
    let english = help.language(&[LanguageCode::english()]);
    let count = |markdown: &str| markdown.lines().filter(|line| line.starts_with("## ")).count();
    let mut wrong: Vec<String> = Vec::new();
    for text in every_article(&help).into_iter().filter(|text| text.language != english) {
        let Some(reference) = help.article(&english, &text.id, &sections()) else { continue };
        if reference.entry.presence == Presence::Own && count(&text.markdown) != count(reference.markdown) {
            wrong.push(format!(
                "{}: {} sections, English has {}",
                text.place(),
                count(&text.markdown),
                count(reference.markdown)
            ));
        }
    }
    assert!(wrong.is_empty(), "{} articles drifted from English:\n{}", wrong.len(), wrong.join("\n"));
}

/// The frames of the picture of `path`: one for a still, every frame of an animation.
fn frames_of<'h>(help: &'h HelpIndex, path: &qymcad_help::ImagePath) -> Vec<&'h [u8]> {
    match help.image(path) {
        Some(qymcad_help::Image::Still { bytes }) => vec![bytes],
        Some(qymcad_help::Image::Frames { frames }) => frames,
        None => Vec::new(),
    }
}

/// What is wrong with a frame of a picture: fewer than 3 colours, more than 998 per mille of it one colour, or more
/// than 15 % pure white - the scheme of the pictures is dark, and white is a lost texture filling a body.
fn empty_or_washed(bytes: &[u8]) -> Option<String> {
    let picture = match qymcad_raster::Picture::from_png(bytes) {
        Ok(picture) => picture,
        Err(refused) => return Some(format!("it does not decode: {refused:?}")),
    };
    let total = picture.pixels().len().max(1);
    let mut seen: std::collections::HashMap<[u8; 3], usize> = std::collections::HashMap::new();
    for pixel in picture.pixels() {
        *seen.entry([pixel.r, pixel.g, pixel.b]).or_default() += 1;
    }
    let top = seen.values().copied().max().unwrap_or(total);
    let white = seen.get(&[255, 255, 255]).copied().unwrap_or(0);
    if seen.len() < 3 {
        Some(format!("only {} colours", seen.len()))
    } else if top * 1000 / total > 998 {
        Some(format!("{} per mille of it one colour", top * 1000 / total))
    } else if white * 100 / total > 15 {
        Some(format!("{} % of it pure white", white * 100 / total))
    } else {
        None
    }
}

/// EVERY PICTURE OF THE HELP SHOWS SOMETHING: each frame of each picture decodes, holds three colours or more, is not
/// all one colour and not washed white. The thresholds are weak on purpose: a frame of two lines on a sketch holds six
/// colours over 99 % of background.
#[test]
fn every_picture_of_the_help_shows_something() {
    let help = HelpIndex::embedded();
    let mut wrong = Vec::new();
    for path in help.images() {
        for (at, bytes) in frames_of(&help, &path).into_iter().enumerate() {
            if let Some(why) = empty_or_washed(bytes) {
                wrong.push(format!("{} frame {at}: {why}", path.as_str()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// EVERY ARTICLE OF A TOOL SHOWS A PICTURE: each article of a workbench's section, its overview aside, written in its
/// own language, holds a picture of the tool at work - the articles of the whole help (its start, the report, the
/// updates) stand in no section and are not asked.
#[test]
fn every_article_of_a_tool_shows_a_picture() {
    let help = HelpIndex::embedded();
    let wrong: Vec<String> = every_article(&help)
        .into_iter()
        .filter(|text| {
            text.id.as_str().contains('/') && !text.id.as_str().starts_with("general/") && !text.id.is_overview()
        })
        .filter(|text| !qymcad_help::parse(&text.markdown).iter().any(|b| matches!(b, Block::Image { .. })))
        .map(|text| text.place())
        .collect();
    assert!(wrong.is_empty(), "{} articles of tools show no picture:\n{}", wrong.len(), wrong.join("\n"));
}
