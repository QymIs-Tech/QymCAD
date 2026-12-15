//! Cyrillic letters written in Latin letters, for a controller that reads ASCII alone in a comment. The one job
//! owned here: the table of the letters of the Cyrillic alphabets and of the marks of print a name or a note of a
//! person holds, so a machinist reads `Kontur 1` at the machine where the letters would each be blanked.

/// `character` in Latin letters: a letter of the Russian, Ukrainian or Kazakh alphabet by its sound, its case kept
/// (a letter of several begins with a capital), a dash, a quote or a numero sign by its ASCII look; `None` for any
/// other character.
pub(crate) fn in_latin(character: char) -> Option<String> {
    let mut lower = character.to_lowercase();
    let written = written(lower.next()?)?;
    if character.is_lowercase() || !character.is_alphabetic() {
        return Some(written.to_owned());
    }
    let mut letters = written.chars();
    Some(letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect()))
}

/// The Latin letters of the small letter or the mark `character`. The soft and the hard sign stand for no sound and are
/// left out.
fn written(character: char) -> Option<&'static str> {
    Some(match character {
        '\u{430}' | '\u{4d9}' => "a",
        '\u{431}' => "b",
        '\u{432}' => "v",
        '\u{433}' | '\u{491}' | '\u{493}' => "g",
        '\u{434}' => "d",
        '\u{435}' | '\u{451}' | '\u{44d}' => "e",
        '\u{436}' => "zh",
        '\u{437}' => "z",
        '\u{438}' | '\u{456}' => "i",
        '\u{439}' | '\u{44b}' => "y",
        '\u{43a}' => "k",
        '\u{43b}' => "l",
        '\u{43c}' => "m",
        '\u{43d}' | '\u{4a3}' => "n",
        '\u{43e}' | '\u{4e9}' => "o",
        '\u{43f}' => "p",
        '\u{440}' => "r",
        '\u{441}' => "s",
        '\u{442}' => "t",
        '\u{443}' | '\u{4b1}' | '\u{4af}' => "u",
        '\u{444}' => "f",
        '\u{445}' => "kh",
        '\u{446}' => "ts",
        '\u{447}' => "ch",
        '\u{448}' => "sh",
        '\u{449}' => "shch",
        '\u{44a}' | '\u{44c}' => "",
        '\u{44e}' => "yu",
        '\u{44f}' => "ya",
        '\u{454}' => "ye",
        '\u{457}' => "yi",
        '\u{49b}' => "q",
        '\u{4bb}' => "h",
        '\u{2013}' | '\u{2014}' => "-",
        '\u{ab}' | '\u{bb}' | '\u{201c}' | '\u{201d}' | '\u{201e}' => "\"",
        '\u{2018}' | '\u{2019}' => "'",
        '\u{2116}' => "No.",
        _ => return None,
    })
}
