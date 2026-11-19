//! A message takes several values, each in its own place, in the embedded catalogue: three values fill the PLY
//! refusal in order, one value fills the STL refusal as before, and a person's own name holding a `#` is shown as
//! typed.

use std::sync::Arc;

use qymcad_phrase::{Arg, DisplayName, LanguageChoice, Phrase, key};
use qymcad_words::{Catalogue, KeyStyle, SystemLocale, Words};

/// The words of the embedded catalogue in English.
fn english() -> Words {
    let catalogue = Arc::new(Catalogue::embedded());
    Words::new(catalogue, &LanguageChoice::FollowSystem, &SystemLocale::stand_in("en"), KeyStyle::Plain)
}

/// One message and its text.
struct Row {
    why: &'static str,
    said: String,
    want: &'static str,
}

#[test]
fn several_values_fill_the_message_in_order_and_an_own_name_stays_as_typed() {
    let words = english();
    // the reader of the file hands the numbers as text (`qymcad-io` released words), so they arrive as typed
    let three = Phrase::new(key!("io-ply-not-finite-vertex"))
        .with("v", Arg::Text("12".into()))
        .with("w", Arg::Text("684".into()))
        .with("x", Arg::Text("NaN".into()));
    let one = Phrase::new(key!("io-stl-read-failed")).with("v", Arg::Text("gone".into()));
    let bolt = Phrase::new(key!("io-stl-read-failed")).with("v", Arg::from(DisplayName::Given("bolt #3".into())));
    let rows = [
        Row {
            why: "three values",
            said: words.say(&three),
            want: "PLY: a coordinate of vertex 12 (byte 684) is not a finite number (NaN)",
        },
        Row { why: "one value", said: words.say(&one), want: "STL: the file cannot be read (gone)" },
        Row { why: "an own name with a #", said: words.name(&DisplayName::Given("bolt #3".into())), want: "bolt #3" },
        Row {
            why: "an own name with a # inside a message",
            said: words.say(&bolt),
            want: "STL: the file cannot be read (bolt #3)",
        },
    ];
    let wrong: Vec<String> = rows
        .iter()
        .filter(|row| row.said != row.want)
        .map(|row| format!("{}: {:?}, want {:?}", row.why, row.said, row.want))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
