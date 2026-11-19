# qymcad-words

Layer: 4 resources

## Owns
The words of the program: the Fluent catalogue of every language baked from `i18n/<code>/*.ftl`, and the one door that
turns a `Phrase` into text. The catalogue is parsed once, here and nowhere else; a plugin adds its own languages at run
time; every fault met while reading (a folder that is not a language, a syntax error, a key defined twice, nesting too
deep, a language without its own name) is kept as a typed problem for the checks. The crate picks the language the
words speak from the person's choice and the locale the machine reports, and lists the languages for a menu, each by
its own name; a language is added by adding a folder, so a menu cannot forget one. `Words` is the catalogue in one
language with one key style and one number style; it is a value passed down, never a global, so two languages live
side by side in one process. It renders a phrase (the person's language, else English, else the key itself), the name
of something in the document, a number with its unit in the person's style, the sides of a box as one size, and a
key written the way the platform writes it (`Ctrl+Shift+W`, or Mac symbols or words). It also owns the one search rule
of every search box: the query is looked for in the name as shown, then in its English form.

## Doors
Rendering words:
- `Words`, `Words::new` - the catalogue in the language a choice resolves to on a machine, writing keys in a style
- `Words::say` - the only render of a `Phrase`: the person's language, else English, else the key itself
- `Words::say_key` - the words of a key of the catalogue with nothing to fill in: a caption, a title, a hint
- `Words::say_in` - the text of a phrase in one language only, or none when that language lacks a key of it
- `Words::name` - the text of a `DisplayName`: a typed name exactly as typed, a made one in the person's language
- `Words::with_numbers`, `Words::numbers` - the same words showing numbers with the decimals the person's settings say, a length in millimetres
- `Words::value`, `Words::digits`, `Words::unit` - a number of a quantity with its unit (`12.5 mm`), its digits alone, or the unit alone, in the person's number style
- `Words::sides` - the sides of a box as one size (`40 x 30 x 10 mm`)
- `Words::key_label` - a portable key such as `Ctrl+Shift+W` written in the key style of the platform
- `Words::language`, `Words::style`, `Words::catalogue` - the language the words speak, the key style, the catalogue behind them

Search:
- `Query`, `Query::new`, `Query::as_str` - what a person typed into a search box, trimmed and in lower case; none for spaces only
- `Words::matches` - where a query stands in a phrase as shown, else in its English form
- `Words::matches_name` - where a query stands in a display name
- `Words::matches_given` - where a query stands in a text of the person's own or of their machine (a name typed, a font family, a row of a list), which has no English form
- `Words::matches_text`, `Forms` - where a query stands in a name given as its forms, for names that are not phrases (a help title)
- `Match`, `Found` - where the query stands in a name and in which form it was found

Catalogue:
- `Catalogue::embedded` - the catalogue baked into the binary; the program works without any file beside it
- `Catalogue::from_sources`, `LanguageSource`, `FtlFile` - a catalogue built from given language folders and their Fluent files
- `Catalogue::with_plugin` - the catalogue with a plugin's own languages added, looked up only for its phrases
- `Catalogue::languages`, `LanguageEntry` - the languages of the catalogue as a menu lists them, each by its own name
- `Catalogue::has` - whether the catalogue holds a language
- `Catalogue::resolve` - the language the words speak for a choice on a machine: the chosen one, else the machine's tag or base language, else English
- `Catalogue::entries`, `CatalogueEntry` - every message of a language in file order, as the checks read it
- `Catalogue::problems`, `CatalogueProblem`, `ProblemKind` - every fault met while reading the catalogue, plugins included

Language and keys of the machine:
- `SystemLocale`, `SystemLocale::of_this_machine`, `SystemLocale::language` - the locale the machine reports and the language it names
- `SystemLocale::stand_in` - a machine set to a given tag, for runs that must not depend on the machine
- `KeyStyle`, `KeyStyle::native` - how keys are written on screen (the stored spelling, Mac symbols, Mac words), and the style of the platform

## Must not
- be depended on by a crate of layers 0-8: they return a `Phrase`, the app and the UI render it
- depend on egui, eframe or wgpu
- hold a second parser of the catalogue: `Catalogue` is the only one
- keep a global language: the language is a field of `Words`
- hard-code a string for the person outside the catalogue files
