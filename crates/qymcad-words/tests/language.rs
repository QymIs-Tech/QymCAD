//! Which language the words speak and how the catalogue is read, by tables: tag -> code, choice x machine ->
//! language, folders -> problems.

use qymcad_phrase::{LanguageChoice, LanguageCode};
use qymcad_words::{Catalogue, CatalogueProblem, FtlFile, LanguageSource, ProblemKind, SystemLocale};

#[path = "language/language_rows.rs"]
mod language_rows;

/// A tag and the code it parses to.
struct Tag {
    text: &'static str,
    want: Option<&'static str>,
}

#[test]
fn every_tag_of_the_table_parses_to_its_canonical_code_or_none() {
    let rows = [
        Tag { text: "ru", want: Some("ru") },
        Tag { text: "ru_RU", want: Some("ru-RU") },
        Tag { text: "ru-ru", want: Some("ru-RU") },
        Tag { text: " en ", want: Some("en") },
        Tag { text: "zh-hans-cn", want: Some("zh-Hans-CN") },
        Tag { text: "", want: None },
        Tag { text: "C", want: None },
        Tag { text: "und", want: None },
        Tag { text: "not a tag", want: None },
    ];
    for row in &rows {
        let code = LanguageCode::parse(row.text);
        assert_eq!(code.as_ref().map(LanguageCode::as_str), row.want, "{:?}", row.text);
    }
}

/// A language folder of one file, written in the test.
#[derive(Clone, Copy)]
struct Ftl {
    tag: &'static str,
    text: &'static str,
}

/// The folder as a source.
fn folder(ftl: Ftl) -> LanguageSource {
    LanguageSource {
        folder: ftl.tag.to_owned(),
        files: vec![FtlFile { name: "main.ftl".to_owned(), bytes: ftl.text.as_bytes().to_vec() }],
    }
}

/// A catalogue of English, Russian and Brazilian Portuguese.
fn three() -> Catalogue {
    Catalogue::from_sources(vec![
        folder(Ftl { tag: "en", text: "language-name = English\n" }),
        folder(Ftl { tag: "ru", text: "language-name = Русский\n" }),
        folder(Ftl { tag: "pt-BR", text: "language-name = Português\n" }),
    ])
}

/// A choice, the machine, the language spoken.
struct Resolve {
    choice: Option<&'static str>,
    machine: &'static str,
    want: &'static str,
}

#[test]
fn every_choice_on_every_machine_of_the_table_speaks_its_language() {
    let rows = [
        Resolve { choice: None, machine: "ru-RU", want: "ru" },
        Resolve { choice: None, machine: "ru_RU", want: "ru" },
        Resolve { choice: None, machine: "ru", want: "ru" },
        Resolve { choice: None, machine: "pt-BR", want: "pt-BR" },
        Resolve { choice: None, machine: "pt-PT", want: "en" },
        Resolve { choice: None, machine: "de-DE", want: "en" },
        Resolve { choice: None, machine: "", want: "en" },
        Resolve { choice: None, machine: "C", want: "en" },
        Resolve { choice: Some("ru"), machine: "de-DE", want: "ru" },
        Resolve { choice: Some("de"), machine: "ru-RU", want: "en" },
        Resolve { choice: Some("pt-BR"), machine: "en", want: "pt-BR" },
    ];
    let catalogue = three();
    for row in &rows {
        let choice = match row.choice {
            Some(tag) => LanguageChoice::Chosen(LanguageCode::parse(tag).expect("a tag")),
            None => LanguageChoice::FollowSystem,
        };
        let spoken = catalogue.resolve(&choice, &SystemLocale::stand_in(row.machine));
        assert_eq!(spoken.as_str(), row.want, "{:?} on {:?}", row.choice, row.machine);
    }
}

#[test]
fn the_languages_come_from_the_folders_with_their_own_names() {
    let names: Vec<String> =
        three().languages().into_iter().map(|entry| format!("{}={}", entry.code.as_str(), entry.self_name)).collect();
    assert_eq!(names, ["en=English", "pt-BR=Português", "ru=Русский"]);
}

#[test]
fn a_choice_survives_a_round_trip_and_an_unknown_tag_does_not_load() {
    for choice in [LanguageChoice::FollowSystem, LanguageChoice::Chosen(LanguageCode::parse("kk").expect("kk"))] {
        let text = serde_json::to_string(&choice).expect("written");
        assert_eq!(serde_json::from_str::<LanguageChoice>(&text).expect("read"), choice, "{text}");
    }
    assert!(serde_json::from_str::<LanguageCode>("\"not a tag\"").is_err());
}

/// A set of folders and the problems reading them meets.
struct Reading {
    why: &'static str,
    sources: Vec<LanguageSource>,
    want: Vec<ProblemKind>,
}

#[test]
fn every_fault_of_a_folder_is_a_problem_and_the_rest_is_kept() {
    let rows = vec![
        Reading {
            why: "a clean folder",
            sources: vec![folder(Ftl { tag: "en", text: "language-name = English\n" })],
            want: vec![],
        },
        Reading {
            why: "a folder that is not a language",
            sources: vec![folder(Ftl { tag: "not a tag", text: "language-name = X\n" })],
            want: vec![ProblemKind::NotALanguage],
        },
        Reading {
            why: "a language twice",
            sources: vec![
                folder(Ftl { tag: "en", text: "language-name = English\n" }),
                folder(Ftl { tag: "en", text: "language-name = Again\n" }),
            ],
            want: vec![ProblemKind::LanguageTwice],
        },
        Reading {
            why: "a file that is not text",
            sources: vec![
                LanguageSource {
                    folder: "en".into(),
                    files: vec![FtlFile { name: "bad.ftl".into(), bytes: vec![0xff, 0xfe, 0x00] }],
                },
                folder(Ftl { tag: "ru", text: "language-name = Русский\n" }),
            ],
            want: vec![ProblemKind::NotText, ProblemKind::NoWords],
        },
        Reading {
            why: "a broken entry",
            sources: vec![folder(Ftl { tag: "en", text: "language-name = English\nbroken = { $\nfine = Fine\n" })],
            want: vec![ProblemKind::Syntax { errors: 1 }],
        },
        Reading {
            why: "placeables nested past what a catalogue nests",
            sources: vec![folder(Ftl {
                tag: "en",
                text: "language-name = English\ndeep = { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { { \"x\" } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } }\n",
            })],
            want: vec![ProblemKind::TooDeep { limit: 64 }, ProblemKind::NoWords],
        },
        Reading {
            why: "a key twice",
            sources: vec![folder(Ftl { tag: "en", text: "language-name = English\nsave = Save\nsave = Store\n" })],
            want: vec![ProblemKind::DefinedTwice { key: "save".into() }],
        },
        Reading {
            why: "no name of its own",
            sources: vec![folder(Ftl { tag: "en", text: "save = Save\n" })],
            want: vec![ProblemKind::NoSelfName],
        },
        Reading {
            why: "comments only",
            sources: vec![folder(Ftl { tag: "en", text: "# nothing here\n" })],
            want: vec![ProblemKind::NoWords],
        },
    ];
    for row in rows {
        let catalogue = Catalogue::from_sources(row.sources);
        let kinds: Vec<ProblemKind> =
            catalogue.problems().iter().map(|problem: &CatalogueProblem| problem.kind.clone()).collect();
        assert_eq!(kinds, row.want, "{}", row.why);
    }
}

#[test]
fn a_broken_entry_keeps_the_rest_of_its_file_and_the_first_of_two_definitions_wins() {
    let catalogue = Catalogue::from_sources(vec![folder(Ftl {
        tag: "en",
        text: "language-name = English\nbroken = { $\nfine = Fine\nsave = Save\nsave = Store\n",
    })]);
    let values: Vec<String> = catalogue
        .entries(&LanguageCode::english())
        .iter()
        .map(|entry| format!("{}={}", entry.key, entry.value))
        .collect();
    assert_eq!(values, ["language-name=English", "fine=Fine", "save=Save"]);
}
