# qymcad-phrase

Layer: 0 base

## Owns
What the program says to the person before it becomes words. A module never forms text for the person: it returns a `Phrase`, a catalogue key (`Key` made by `key!`, or a plugin's own `PluginKey`, both under `MessageKey`) with typed arguments (`Arg`: a count, a length with or without its unit, an angle, a plain number with its `Precision`, a person's own text, a nested phrase, a list of names), and the interface renders it in the person's language. Every refusal, note and error type says itself through `Said`, with a `Tone` (information, done, warning, refusal, error), and `Notice` carries a phrase with its tone to the board. The crate also owns `DisplayName`, the shown name of a record (typed by the person, or made by the program from a phrase), and the language names (`LanguageCode`, a checked BCP-47 tag in canonical spelling, and `LanguageChoice`) that the words, the help and the settings all share. A function that tells the person something, or names a language, starts here.

## Doors
- `ShownWords`, `ShownWords::say`, `ShownWords::name`, `ShownWords::owned`, `NoWords` - THE door of the words a phrase and a shown name are
  read as: the program reads them out of its catalogue, a check as the key; a tool comparing names and a post writing a
  name into a program read them through it; owned for a job off the window's thread
- `Phrase::of_key`, `Phrase::new`, `Phrase::of_plugin`, `Phrase::with` - a phrase of a key of either catalogue, of the built-in or of a plugin's catalogue, and one more named argument
- `key!`, `Key::as_str` - a key of the built-in catalogue made from a literal, so every key is greppable
- `key_written` - the key among known keys a resource file names a built-in title by, turned back into the key of the catalogue
- `MessageKey`, `MessageKey::text`, `PluginKey`, `PluginId` - where a phrase's words are looked up: the program's catalogue or a plugin's, and the key as its catalogue spells it
- `Arg::count` - the one conversion of a count into an argument, held at `i64::MAX`
- `Arg::place` - a place of a list as a person counts it, from 1: the one conversion of an index into an argument
- `Arg::path` - a path of the person's system as the system writes it: the one conversion of a file or folder into an argument
- `Arg::Clock` - a length of time, shown as a clock reads it
- `Arg::length`, `Arg::length_digits`, `LengthArg`, `UnitWritten` - a length in millimetres, shown with its unit after it or as digits alone
- `Arg::names` - a list of display names (`Arg::List`), joined by the catalogue's own form of a list
- `Arg`, `Measure`, `Precision` - every other argument: a person's own text shown as typed (`Arg::Text`), an angle, a plain number and the digits it shows
- `Said`, `Tone` - the trait every refusal, note and error implements, exhaustively, giving a phrase and its weight
- `Notice`, `Notice::of` - a message to the person: what is said and how it weighs
- `Phrase::depth`, `MAX_PHRASE_DEPTH` - how deep phrases nest inside phrases, and the deepest that is rendered
- `DisplayName` - the shown name of a record, usable as a phrase argument
- `LanguageCode::parse`, `LanguageCode::english`, `LanguageCode::base`, `LanguageCode::is_english`, `LanguageCode::as_str` - a language tag in canonical spelling (`ru_RU.UTF-8` -> `ru-RU`), English, the language without its region
- `LanguageChoice` - the language the person chose for the interface or the help, or the one of the machine

## Must not
- form text for the person: no `format!` of a sentence, only keys and arguments
- look up the catalogue: that is `qymcad-words`, which this crate must not depend on
- depend on egui, eframe, wgpu, or any crate of a higher layer
- look up or translate a person's own text (`Arg::Text` is shown as typed)
