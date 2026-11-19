//! The index over a small help built in the test: the language picked, the one fallback rule for contents, article
//! and search, the registered sections as the only ones shown, pictures and animations, and the site address.

use std::borrow::Cow;

use qymcad_help::{
    ArticleEntry, ArticleId, HelpFile, HelpIndex, HelpLanguage, Image, ImagePath, Presence, SearchForms, SectionId,
    WorkbenchHelp,
};
use qymcad_phrase::{LanguageCode, MessageKey, key};

/// A file of the test help.
struct File {
    path: &'static str,
    text: &'static str,
}

const FILES: &[File] = &[
    File { path: "en/index.md", text: "# Help\nWelcome" },
    File { path: "en/part/index.md", text: "# Part\nAbout parts: extrude and hole" },
    File { path: "en/part/01-extrude.md", text: "# Extrude\nPull a profile" },
    File { path: "en/part/02-hole.md", text: "# Hole\nA round cut" },
    File { path: "en/cam/index.md", text: "# Machining\nToolpaths" },
    File { path: "en/Bad Name.md", text: "# Bad" },
    File { path: "ru/index.md", text: "# Справка\nДобро пожаловать" },
    File { path: "ru/part/01-extrude.md", text: "# Выдавливание\nПрофиль тянется" },
    File { path: "de/part/01-extrude.md", text: "# Extrusion\nkein Index" },
];

/// A picture of the test help: one byte stands for the image.
struct Picture {
    path: &'static str,
    byte: u8,
}

const PICTURES: &[Picture] = &[
    Picture { path: "img/a.png", byte: 1 },
    Picture { path: "img/anim/00.png", byte: 2 },
    Picture { path: "img/anim/01.png", byte: 3 },
];

/// The test help, with a picture and an animation of two frames.
fn help() -> HelpIndex {
    let mut files: Vec<HelpFile> = FILES
        .iter()
        .map(|file| HelpFile { path: file.path.to_owned(), bytes: Cow::Owned(file.text.as_bytes().to_vec()) })
        .collect();
    for picture in PICTURES {
        files.push(HelpFile { path: picture.path.to_owned(), bytes: Cow::Owned(vec![picture.byte]) });
    }
    HelpIndex::from_files(files)
}

/// The part section, registered.
fn part() -> WorkbenchHelp {
    WorkbenchHelp {
        section: SectionId::new("part").expect("a section"),
        title: MessageKey::Builtin(key!("help-section-part")),
        order: 3,
    }
}

/// The machining section, registered.
fn cam() -> WorkbenchHelp {
    WorkbenchHelp {
        section: SectionId::new("cam").expect("a section"),
        title: MessageKey::Builtin(key!("help-section-cam")),
        order: 4,
    }
}

/// An article id.
fn id(text: &str) -> ArticleId {
    ArticleId::new(text).expect("an id")
}

/// The code of a tag.
fn code(tag: &str) -> LanguageCode {
    LanguageCode::parse(tag).expect("a language tag")
}

/// The help language of a wish.
fn language(help: &HelpIndex, wish: &str) -> HelpLanguage {
    help.language(&[code(wish)])
}

/// An entry as `id=title presence`.
fn shown(entries: &[ArticleEntry]) -> Vec<String> {
    entries.iter().map(|entry| format!("{}={} {:?}", entry.id.as_str(), entry.title, entry.presence)).collect()
}

#[test]
fn a_language_is_a_folder_with_an_overview_and_the_wishes_pick_one_or_english() {
    let help = help();
    let codes: Vec<String> = help.languages().iter().map(|code| code.as_str().to_owned()).collect();
    assert_eq!(codes, ["en", "ru"]);
    assert_eq!(help.language(&[code("ru-RU")]).as_str(), "ru");
    assert_eq!(help.language(&[code("de"), code("ru_RU")]).as_str(), "ru");
    assert_eq!(help.language(&[code("kk")]).as_str(), "en");
    assert_eq!(help.language(&[]).as_str(), "en");
    assert_eq!(help.unread(), ["en/Bad Name.md"]);
}

#[test]
fn the_contents_show_the_registered_sections_with_english_where_the_language_lacks_an_article() {
    let help = help();
    let contents = help.contents(&language(&help, "ru"), &[part()]);
    assert_eq!(shown(&contents.root), ["index=Справка Own"]);
    let sections: Vec<String> = contents.sections.iter().map(|section| section.id.as_str().to_owned()).collect();
    assert_eq!(sections, ["part"], "the unregistered machining section is absent");
    assert_eq!(
        shown(&contents.sections[0].articles),
        ["part/index=Part FromEnglish", "part/01-extrude=Выдавливание Own", "part/02-hole=Hole FromEnglish"]
    );
}

#[test]
fn an_article_of_an_unregistered_section_is_absent_and_present_once_registered() {
    let help = help();
    let en = language(&help, "en");
    assert_eq!(help.article(&en, &id("cam/index"), &[part()]), None);
    let article = help.article(&en, &id("cam/index"), &[part(), cam()]).expect("registered");
    assert_eq!(article.entry.title, "Machining");
    let ru = language(&help, "ru");
    let hole = help.article(&ru, &id("part/02-hole"), &[part()]).expect("from English");
    assert_eq!(hole.entry.presence, Presence::FromEnglish);
    assert_eq!(hole.markdown, "# Hole\nA round cut");
    assert_eq!(help.article(&ru, &id("part/99-none"), &[part()]), None);
    let every: Vec<String> = help.every_article(&ru).iter().map(|entry| entry.id.as_str().to_owned()).collect();
    assert_eq!(every, ["cam/index", "index", "part/01-extrude", "part/02-hole", "part/index"]);
}

/// A query and the articles a search over the Russian help with the part section finds, titles first.
struct Search {
    query: &'static str,
    want: &'static [&'static str],
}

#[test]
fn every_search_of_the_table_finds_titles_first_in_both_forms_and_only_registered_sections() {
    let help = help();
    let ru = language(&help, "ru");
    let rows = [
        Search { query: "extrude", want: &["part/01-extrude", "part/index"] },
        Search { query: "выдав", want: &["part/01-extrude"] },
        Search { query: "профиль", want: &["part/01-extrude"] },
        Search { query: "round", want: &["part/02-hole"] },
        Search { query: "toolpaths", want: &[] },
        Search { query: "nothing at all", want: &[] },
    ];
    for row in &rows {
        let hit = |forms: &SearchForms<'_>| {
            let holds = |text: &str| text.to_lowercase().contains(row.query);
            holds(forms.shown) || forms.english.is_some_and(holds)
        };
        let found: Vec<String> =
            help.search(&ru, &[part()], &hit).iter().map(|entry| entry.id.as_str().to_owned()).collect();
        assert_eq!(found, row.want, "{:?}", row.query);
    }
}

#[test]
fn a_picture_is_a_file_and_an_animation_a_folder_of_frames() {
    let help = help();
    let path = |text: &str| ImagePath::new(text).expect("a path");
    assert_eq!(help.image(&path("img/a.png")), Some(Image::Still { bytes: &[1] }));
    assert_eq!(help.image(&path("img/anim/")), Some(Image::Frames { frames: vec![&[2_u8][..], &[3_u8][..]] }));
    assert_eq!(help.image(&path("img/none.png")), None);
    let all: Vec<String> = help.images().iter().map(|image| image.as_str().to_owned()).collect();
    assert_eq!(all, ["img/a.png", "img/anim"]);
}

#[test]
fn the_site_address_names_the_language_that_has_the_article() {
    let help = help();
    let ru = language(&help, "ru");
    assert_eq!(help.site_url(&ru, &id("part/01-extrude")).as_str(), "https://cad.qymis.tech/help/ru/part/01-extrude");
    assert_eq!(help.site_url(&ru, &id("part/02-hole")).as_str(), "https://cad.qymis.tech/help/en/part/02-hole");
}
