//! The render of a phrase, by tables over a small catalogue built in the test: the language, else English, else the
//! key; plural forms by a count; numbers; nested phrases and their depth bound; keys in the platform's style; display
//! names; lists joined by the catalogue's own form; two languages side by side.

use std::sync::Arc;

use qymcad_phrase::{Arg, DisplayName, Key, MAX_PHRASE_DEPTH, Measure, Phrase, PluginId, PluginKey, Precision, key};
use qymcad_phrase::{LanguageChoice, LanguageCode};
use qymcad_words::{Catalogue, FtlFile, KeyStyle, LanguageSource, SystemLocale, Words};

/// A language folder of one file, written in the test.
struct Ftl {
    folder: &'static str,
    text: &'static str,
}

const EN: Ftl = Ftl {
    folder: "en",
    text: "language-name = English
greet = Hello, { $who }
only-english = Only in English
files = { $count ->
    [one] { $count } file
   *[other] { $count } files
}
length = Length { $l }
plain = { $n }
turn = Turned by { $a }°
unit-mm-suffix = { \" mm\" }
outer = Not done: { $inner }
inner = the cut
nest = [{ $p }]
copy = Copy (Ctrl+C)
about-ctrl = Ctrl combinations belong to the system
plus = C++ and 2+2
two-keys = Ctrl+Shift+S saves as, Alt+U from a field
glued = XCtrl+C stays
list-join = { $head }, { $tail }
grounded = Grounded: { $names }
",
};

const RU: Ftl = Ftl {
    folder: "ru",
    text: "language-name = Русский
greet = Привет, { $who }
files = { $count ->
    [one] { $count } файл
    [few] { $count } файла
    [many] { $count } файлов
   *[other] { $count } файла
}
copy = Копировать (Ctrl+C)
list-join = { $head }; { $tail }
",
};

/// The folder as a source.
fn source(ftl: &Ftl) -> LanguageSource {
    LanguageSource {
        folder: ftl.folder.to_owned(),
        files: vec![FtlFile { name: "main.ftl".to_owned(), bytes: ftl.text.as_bytes().to_vec() }],
    }
}

/// The test catalogue.
fn catalogue() -> Arc<Catalogue> {
    Arc::new(Catalogue::from_sources(vec![source(&EN), source(&RU)]))
}

/// Words in `tag` with `style`.
fn words(tag: &str, style: KeyStyle) -> Words {
    let choice = LanguageChoice::Chosen(LanguageCode::parse(tag).expect("a tag"));
    Words::new(catalogue(), &choice, &SystemLocale::stand_in("en"), style)
}

/// A count argument.
fn count(phrase: Phrase, n: i64) -> Phrase {
    phrase.with("count", Arg::Count(n))
}

/// One row: the language, the phrase, the text.
struct Row {
    language: &'static str,
    phrase: Phrase,
    want: &'static str,
}

#[test]
fn every_phrase_of_the_table_says_its_text() {
    let rows = vec![
        Row {
            language: "en",
            phrase: Phrase::new(key!("greet")).with("who", Arg::Text("Ann".into())),
            want: "Hello, Ann",
        },
        Row {
            language: "ru",
            phrase: Phrase::new(key!("greet")).with("who", Arg::Text("Ann".into())),
            want: "Привет, Ann",
        },
        Row { language: "ru", phrase: Phrase::new(key!("only-english")), want: "Only in English" },
        Row { language: "en", phrase: Phrase::new(key!("no-such-key")), want: "no-such-key" },
        Row { language: "ru", phrase: Phrase::new(key!("no-such-key")), want: "no-such-key" },
        Row { language: "en", phrase: count(Phrase::new(key!("files")), 1), want: "1 file" },
        Row { language: "en", phrase: count(Phrase::new(key!("files")), 5), want: "5 files" },
        Row { language: "en", phrase: count(Phrase::new(key!("files")), 0), want: "0 files" },
        Row { language: "ru", phrase: count(Phrase::new(key!("files")), 1), want: "1 файл" },
        Row { language: "ru", phrase: count(Phrase::new(key!("files")), 3), want: "3 файла" },
        Row { language: "ru", phrase: count(Phrase::new(key!("files")), 5), want: "5 файлов" },
        Row { language: "ru", phrase: count(Phrase::new(key!("files")), 21), want: "21 файл" },
        Row {
            language: "en",
            phrase: Phrase::new(key!("length")).with("l", Arg::length(2.456)),
            want: "Length 2.46 mm",
        },
        Row { language: "en", phrase: Phrase::new(key!("length")).with("l", Arg::length(-0.001)), want: "Length 0 mm" },
        Row {
            language: "en",
            phrase: Phrase::new(key!("outer")).with("inner", Arg::Phrase(Box::new(Phrase::new(key!("inner"))))),
            want: "Not done: the cut",
        },
        Row {
            language: "ru",
            phrase: Phrase::new(key!("outer")).with("inner", Arg::Phrase(Box::new(Phrase::new(key!("inner"))))),
            want: "Not done: the cut",
        },
        Row {
            language: "en",
            phrase: Phrase::new(key!("plain")).with("n", Arg::Clock(std::time::Duration::from_millis(83_900))),
            want: "1:23",
        },
    ];
    for row in rows {
        assert_eq!(
            words(row.language, KeyStyle::Plain).say(&row.phrase),
            row.want,
            "{}: {:?}",
            row.language,
            row.phrase
        );
    }
}

#[test]
fn a_phrase_nested_past_the_bound_renders_dots_at_the_bound() {
    let mut phrase = Phrase::new(key!("nest"));
    for _ in 0..12 {
        phrase = Phrase::new(key!("nest")).with("p", Arg::Phrase(Box::new(phrase)));
    }
    let said = words("en", KeyStyle::Plain).say(&phrase);
    assert_eq!(said, format!("{}...{}", "[".repeat(MAX_PHRASE_DEPTH), "]".repeat(MAX_PHRASE_DEPTH)));
}

/// How one level of a nesting holds the level inside it.
#[derive(Clone, Copy, Debug)]
enum Wrap {
    /// As a phrase argument.
    Phrase,
    /// As the one item of a list.
    Alone,
    /// As the item of a list inside a list, a text after it.
    Listed,
}

impl Wrap {
    /// The wrap of the level `level`, by turns.
    fn at(level: usize) -> Wrap {
        match level % 3 {
            0 => Wrap::Phrase,
            1 => Wrap::Alone,
            _ => Wrap::Listed,
        }
    }

    /// The argument holding `inner`.
    fn hold(self, inner: Phrase) -> Arg {
        let inner = Arg::Phrase(Box::new(inner));
        match self {
            Wrap::Phrase => inner,
            Wrap::Alone => Arg::List(vec![inner]),
            Wrap::Listed => Arg::List(vec![Arg::List(vec![inner]), Arg::Text("x".into())]),
        }
    }

    /// What the level says after what it holds.
    fn after(self) -> &'static str {
        match self {
            Wrap::Phrase | Wrap::Alone => "]",
            Wrap::Listed => ", x]",
        }
    }
}

#[test]
fn a_phrase_nested_through_phrases_and_lists_renders_dots_exactly_past_the_depth_it_counts() {
    let words = words("en", KeyStyle::Plain);
    for levels in 0..14_usize {
        let mut phrase = Phrase::new(key!("inner"));
        for level in (1..=levels).rev() {
            phrase = Phrase::new(key!("nest")).with("p", Wrap::at(level).hold(phrase));
        }
        let shown = levels.min(MAX_PHRASE_DEPTH);
        let middle = if phrase.depth() > MAX_PHRASE_DEPTH { "..." } else { "the cut" };
        let closes: String = (1..=shown).rev().map(|level| Wrap::at(level).after()).collect();
        assert_eq!(words.say(&phrase), format!("{}{middle}{closes}", "[".repeat(shown)), "{levels} levels");
    }
}

#[test]
fn say_in_answers_only_from_the_language_asked() {
    let ru = LanguageCode::parse("ru").expect("ru");
    let en = LanguageCode::english();
    let words = words("ru", KeyStyle::Plain);
    let greet = Phrase::new(key!("greet")).with("who", Arg::Text("Ann".into()));
    assert_eq!(words.say_in(&ru, &greet).as_deref(), Some("Привет, Ann"));
    assert_eq!(words.say_in(&ru, &Phrase::new(key!("only-english"))), None);
    assert_eq!(words.say_in(&en, &Phrase::new(key!("only-english"))).as_deref(), Some("Only in English"));
    let nested = Phrase::new(key!("greet")).with("who", Arg::Phrase(Box::new(Phrase::new(key!("inner")))));
    assert_eq!(words.say_in(&ru, &nested), None, "a nested phrase missing in the language is missing");
}

/// A sentence holding keys, and what each style makes of it.
struct Sentence {
    key: Key,
    plain: &'static str,
    mac_words: &'static str,
    mac_symbols: &'static str,
}

#[test]
fn every_key_inside_a_sentence_is_written_in_the_style_of_the_platform() {
    let sentences = [
        Sentence {
            key: key!("copy"),
            plain: "Copy (Ctrl+C)",
            mac_words: "Copy (Cmd+C)",
            mac_symbols: "Copy (\u{2318}C)",
        },
        Sentence {
            key: key!("about-ctrl"),
            plain: "Ctrl combinations belong to the system",
            mac_words: "Ctrl combinations belong to the system",
            mac_symbols: "Ctrl combinations belong to the system",
        },
        Sentence { key: key!("plus"), plain: "C++ and 2+2", mac_words: "C++ and 2+2", mac_symbols: "C++ and 2+2" },
        Sentence {
            key: key!("two-keys"),
            plain: "Ctrl+Shift+S saves as, Alt+U from a field",
            mac_words: "Shift+Cmd+S saves as, Option+U from a field",
            mac_symbols: "\u{21E7}\u{2318}S saves as, \u{2325}U from a field",
        },
        Sentence {
            key: key!("glued"),
            plain: "XCtrl+C stays",
            mac_words: "XCtrl+C stays",
            mac_symbols: "XCtrl+C stays",
        },
    ];
    for sentence in &sentences {
        let phrase = Phrase::new(sentence.key);
        assert_eq!(words("en", KeyStyle::Plain).say(&phrase), sentence.plain);
        assert_eq!(words("en", KeyStyle::MacWords).say(&phrase), sentence.mac_words);
        assert_eq!(words("en", KeyStyle::MacSymbols).say(&phrase), sentence.mac_symbols);
    }
    let ru = words("ru", KeyStyle::MacSymbols).say_key(key!("copy"));
    assert_eq!(ru, "Копировать (\u{2318}C)", "a key after a word of another script");
}

/// A stored key, a style, the label.
struct Label {
    stored: &'static str,
    style: KeyStyle,
    want: &'static str,
}

#[test]
fn every_stored_key_of_the_table_gets_its_label() {
    let rows = [
        Label { stored: "Ctrl+Shift+W", style: KeyStyle::Plain, want: "Ctrl+Shift+W" },
        Label { stored: "Ctrl+Shift+W", style: KeyStyle::MacWords, want: "Shift+Cmd+W" },
        Label { stored: "Ctrl+Shift+W", style: KeyStyle::MacSymbols, want: "\u{21E7}\u{2318}W" },
        Label { stored: "Control+J", style: KeyStyle::MacSymbols, want: "\u{2303}J" },
        Label { stored: "Control+J", style: KeyStyle::MacWords, want: "Control+J" },
        Label { stored: "Control+Ctrl+Shift+J", style: KeyStyle::MacSymbols, want: "\u{2303}\u{21E7}\u{2318}J" },
        Label { stored: "Alt+U", style: KeyStyle::MacWords, want: "Option+U" },
        Label { stored: "Ctrl+Z / Ctrl+Y", style: KeyStyle::MacWords, want: "Cmd+Z / Cmd+Y" },
        Label { stored: "F5", style: KeyStyle::MacSymbols, want: "F5" },
    ];
    for row in &rows {
        assert_eq!(words("en", row.style).key_label(row.stored), row.want, "{} in {:?}", row.stored, row.style);
    }
}

/// A number, a precision, the caption.
struct Number {
    value: f64,
    precision: Precision,
    want: &'static str,
}

#[test]
fn every_number_of_the_table_is_written_with_a_dot_and_never_minus_zero() {
    let rows = [
        Number { value: 12.0, precision: Precision::Whole, want: "12" },
        Number { value: 1.26, precision: Precision::Tenths, want: "1.3" },
        Number { value: 1.0 / 3.0, precision: Precision::Thousandths, want: "0.333" },
        Number { value: -2.5, precision: Precision::Hundredths, want: "-2.5" },
        Number { value: -0.0004, precision: Precision::Thousandths, want: "0" },
        Number { value: -0.4, precision: Precision::Whole, want: "0" },
        Number { value: f64::NAN, precision: Precision::Tenths, want: "NaN" },
    ];
    let ru = words("ru", KeyStyle::Plain);
    for row in &rows {
        let measure = Measure { value: row.value, precision: row.precision };
        assert_eq!(ru.say(&Phrase::new(key!("plain")).with("n", Arg::Number(measure))), row.want, "{}", row.value);
    }
}

#[test]
fn a_typed_name_is_shown_as_typed_even_when_it_reads_like_a_key() {
    let ru = words("ru", KeyStyle::Plain);
    assert_eq!(ru.name(&DisplayName::Given("greet".into())), "greet");
    assert_eq!(ru.name(&DisplayName::Given("Ctrl+C".into())), "Ctrl+C");
    let made = DisplayName::Made(Phrase::new(key!("greet")).with("who", Arg::Text("Ann".into())));
    assert_eq!(ru.name(&made), "Привет, Ann");
}

#[test]
fn two_words_in_one_process_speak_their_own_languages() {
    let catalogue = catalogue();
    let system = SystemLocale::stand_in("en");
    let ru = Words::new(
        Arc::clone(&catalogue),
        &LanguageChoice::Chosen(LanguageCode::parse("ru").expect("ru")),
        &system,
        KeyStyle::Plain,
    );
    let en = Words::new(catalogue, &LanguageChoice::FollowSystem, &system, KeyStyle::Plain);
    let phrase = Phrase::new(key!("greet")).with("who", Arg::Text("Ann".into()));
    assert_eq!(ru.say(&phrase), "Привет, Ann");
    assert_eq!(en.say(&phrase), "Hello, Ann");
    assert_eq!(ru.say(&phrase), "Привет, Ann", "the English words changed nothing for the Russian ones");
}

#[test]
fn a_plugin_phrase_is_said_from_the_plugin_catalogue_with_the_same_fallback() {
    let plugin = PluginId("acme.gears".into());
    let gears = Ftl { folder: "en", text: "language-name = English\ngear-made = Gear { $count } made\n" };
    let catalogue =
        Catalogue::from_sources(vec![source(&EN), source(&RU)]).with_plugin(plugin.clone(), vec![source(&gears)]);
    let ru = Words::new(
        Arc::new(catalogue),
        &LanguageChoice::Chosen(LanguageCode::parse("ru").expect("ru")),
        &SystemLocale::stand_in("en"),
        KeyStyle::Plain,
    );
    let made =
        Phrase::of_plugin(PluginKey { plugin: plugin.clone(), key: "gear-made".into() }).with("count", Arg::Count(3));
    assert_eq!(ru.say(&made), "Gear 3 made");
    let missing = Phrase::of_plugin(PluginKey { plugin, key: "greet".into() });
    assert_eq!(ru.say(&missing), "greet", "a plugin key is never looked up in the program's catalogue");
}

/// An item of a list and the text it says alone.
struct Item {
    arg: Arg,
    said: String,
}

/// The `n`-th item of a generated list: a typed name, a made name, a count or a length, by turns, so every kind of
/// argument stands in a list somewhere.
fn item(n: usize) -> Item {
    match n % 4 {
        0 => Item { arg: Arg::from(DisplayName::Given(format!("Part {n}"))), said: format!("Part {n}") },
        1 => Item { arg: Arg::from(DisplayName::Made(Phrase::new(key!("inner")))), said: "the cut".to_owned() },
        2 => Item { arg: Arg::Count(i64::try_from(n).expect("small")), said: n.to_string() },
        _ => Item { arg: Arg::length(2.5), said: "2.5 mm".to_owned() },
    }
}

/// A language and the separator its catalogue joins a list with.
struct Joins {
    language: &'static str,
    separator: &'static str,
}

#[test]
fn a_list_of_every_length_says_each_item_in_order_joined_by_the_form_of_its_language() {
    for joins in [Joins { language: "en", separator: ", " }, Joins { language: "ru", separator: "; " }] {
        let words = words(joins.language, KeyStyle::Plain);
        for length in 0..12 {
            let items: Vec<Item> = (0..length).map(item).collect();
            let want = items.iter().map(|i| i.said.as_str()).collect::<Vec<_>>().join(joins.separator);
            let list = Arg::List(items.into_iter().map(|i| i.arg).collect());
            let phrase = Phrase::new(key!("grounded")).with("names", list);
            assert_eq!(words.say(&phrase), format!("Grounded: {want}"), "{}: a list of {length}", joins.language);
        }
    }
}

/// A list and what the phrase holding it says.
struct ListRow {
    names: Arg,
    want: &'static str,
}

#[test]
fn a_list_of_names_is_said_as_its_names_and_a_list_inside_a_list_as_more_items() {
    let words = words("en", KeyStyle::Plain);
    let names = Arg::names([DisplayName::Given("Base".into()), DisplayName::Made(Phrase::new(key!("inner")))]);
    let inner = Arg::List(vec![Arg::Text("a".into()), Arg::Text("b".into())]);
    let rows = [
        ListRow { names: names.clone(), want: "Grounded: Base, the cut" },
        ListRow { names: Arg::List(vec![names, inner]), want: "Grounded: Base, the cut, a, b" },
        ListRow { names: Arg::List(Vec::new()), want: "Grounded: " },
    ];
    for row in rows {
        assert_eq!(words.say(&Phrase::new(key!("grounded")).with("names", row.names)), row.want);
    }
    let ru = LanguageCode::parse("ru").expect("ru");
    let two = Phrase::new(key!("greet")).with("who", Arg::List(vec![Arg::Text("a".into()), Arg::Text("b".into())]));
    assert_eq!(words.say_in(&ru, &two).as_deref(), Some("Привет, a; b"), "the join of the language asked");
}

/// A style, and what a length and an angle of the same phrases say in it.
struct Styled {
    style: qymcad_value::NumberStyle,
    length: &'static str,
    angle: &'static str,
}

/// `count` decimals.
fn decimals(count: u8) -> qymcad_value::Decimals {
    qymcad_value::Decimals::new(count).expect("decimals")
}

/// A LENGTH AND AN ANGLE OF A PHRASE FOLLOW THE DECIMALS OF THE WORDS, a length in millimetres and an angle in degrees
/// in every style, as the released program wrote them.
#[test]
fn a_length_and_an_angle_of_a_phrase_follow_the_decimals_of_the_words_in_mm_and_degrees() {
    let rows = [
        Styled {
            style: qymcad_value::NumberStyle { length_decimals: decimals(2), angle_decimals: decimals(2) },
            length: "Length 12.7 mm",
            angle: "Turned by 22.56°",
        },
        Styled {
            style: qymcad_value::NumberStyle { length_decimals: decimals(0), angle_decimals: decimals(0) },
            length: "Length 13 mm",
            angle: "Turned by 23°",
        },
        Styled {
            style: qymcad_value::NumberStyle { length_decimals: decimals(3), angle_decimals: decimals(1) },
            length: "Length 12.7 mm",
            angle: "Turned by 22.6°",
        },
    ];
    for row in rows {
        let words = words("en", KeyStyle::Plain).with_numbers(row.style);
        assert_eq!(words.say(&Phrase::new(key!("length")).with("l", Arg::length(12.7))), row.length, "{:?}", row.style);
        assert_eq!(words.say(&Phrase::new(key!("turn")).with("a", Arg::Angle(22.56))), row.angle, "{:?}", row.style);
        let digits = words.digits(qymcad_value::Quantity::Length, 12.7);
        assert_eq!(words.value(qymcad_value::Quantity::Length, 12.7), row.length.replace("Length ", ""), "{digits}");
        let bare = words.say(&Phrase::new(key!("length")).with("l", Arg::length_digits(12.7)));
        assert_eq!(format!("Length {digits}"), bare);
        assert!(row.length.starts_with(&bare), "{bare} is not the digits of {}", row.length);
    }
}
