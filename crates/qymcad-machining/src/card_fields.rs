//! THE CARD OF A RECORD OF A LIBRARY: the fields a record is read and changed by, each with its caption and what it
//! holds. The one job owned here: the fields of a card turned into rows - fields edited in place for a record of the
//! person's, the same words read only for a built-in one - and an event of a row turned back into the field and what
//! was given in it.

use qymcad_phrase::{Arg, DisplayName, Key, MessageKey, Phrase, ShownWords, key};
use qymcad_tool::kit::builtin;
use qymcad_tool::{
    ButtonCan, ButtonDoes, ButtonRow, ChoiceKey, ChoiceLook, ChoiceRow, ItemCell, ModeChoice, NameEmpty, NameRow,
    NumberEmpty, NumberRow, ReadoutRow, RowCode, ShelfFrom, UiEvent, UiRow,
};
use qymcad_tooling::Shelvable;
use qymcad_toolpath::RecordName;
use qymcad_value::{NumberStyle, ValueSpec, format_value};

/// A record a library window shows a card of.
pub(crate) trait CardRecord: Shelvable {
    /// The first library of the person's that keeps records of this kind.
    const FIRST: FirstLibrary;

    /// The parts of the card, top to bottom.
    fn parts(&self) -> Vec<CardPart>;

    /// The record with what `given` gives in the field `field`; `None` for a field it has not, or a thing given that
    /// is none.
    fn changed(&self, field: &str, given: &Given) -> Option<Self>;

    /// Its name as it keeps it.
    fn name(&self) -> &RecordName;

    /// The record named `name`.
    fn named(&self, name: RecordName) -> Self;

    /// The heads of the columns of the table after the name, left to right ([`CardRecord::cells`]).
    const HEADS: &'static [Key];

    /// The short values of its row of the table under [`CardRecord::HEADS`], left to right, each with the number its
    /// column sorts by.
    fn cells(&self) -> Vec<ItemCell>;

    /// What else a search finds it by, shown after its name.
    fn also(&self) -> Option<Phrase>;

    /// The group of the bar of the tool `tool` this record may be chosen in.
    fn taken_by(&self, tool: &str) -> Option<&'static str>;
}

/// The library a first record of the person's is put into when they have none.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FirstLibrary {
    /// Its id.
    pub(crate) id: &'static str,
    /// Its name, written in the language of the person.
    pub(crate) name: Key,
}

/// A part of a card.
#[derive(Clone, Debug)]
pub(crate) enum CardPart {
    /// A heading over the fields under it.
    Title(Phrase),
    /// Words read and not changed: a step of a template.
    Note(Phrase),
    /// A field.
    Field(CardField),
    /// A button of a record of the person's: a row or a part added or taken away. A built-in record has none.
    Press(CardPress),
    /// A drawing of the record: a cutter in its holder.
    Drawing(qymcad_tool::ProfileRow),
}

/// A button of a card: its code among the fields of the record, and its words.
#[derive(Clone, Debug)]
pub(crate) struct CardPress {
    /// Its code among the fields of the record: a press of it is given to the record as [`Given::Pressed`].
    pub(crate) code: String,
    /// Its words.
    pub(crate) word: Key,
}

/// A field of a card.
#[derive(Clone, Debug)]
pub(crate) struct CardField {
    /// Its code among the fields of the record.
    pub(crate) code: String,
    /// Its caption.
    pub(crate) caption: Key,
    /// What it holds.
    pub(crate) holds: Holds,
}

/// A FIELD OF A CARD of the code `code` under `caption` that holds `holds`: the one way a card says a field.
pub(crate) fn field(code: impl Into<String>, caption: Key, holds: Holds) -> CardPart {
    CardPart::Field(CardField { code: code.into(), caption, holds })
}

/// What a field of a card holds.
#[derive(Clone, Debug)]
pub(crate) enum Holds {
    /// A number.
    Number(Numeric),
    /// A text.
    Text(Worded),
    /// One of some.
    Choice(Chosen),
}

/// A number of a card and what it takes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Numeric {
    /// The number; `None` for one not known.
    pub(crate) value: Option<f64>,
    pub(crate) spec: ValueSpec,
    /// What the field left empty means.
    pub(crate) empty: NumberEmpty,
}

impl Numeric {
    /// A number that is always known: its field left empty changes nothing.
    pub(crate) fn known(value: f64, spec: ValueSpec) -> Numeric {
        Numeric { value: Some(value), spec, empty: NumberEmpty::Refused }
    }
}

/// A text of a card and whether it may be left empty.
#[derive(Clone, Debug)]
pub(crate) struct Worded {
    pub(crate) text: String,
    pub(crate) empty: NameEmpty,
}

/// The choices of a field and the one standing.
#[derive(Clone, Debug)]
pub(crate) struct Chosen {
    pub(crate) codes: Vec<Choosable>,
    pub(crate) standing: &'static str,
}

/// A choice of a field.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Choosable {
    pub(crate) code: &'static str,
    pub(crate) word: Key,
}

/// A value a field of a card offers, with its choice.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Offered<T> {
    /// The value.
    pub(crate) value: T,
    /// Its choice.
    pub(crate) as_choice: Choosable,
}

impl<T: Copy + PartialEq> Offered<T> {
    /// `value` offered by the code `code` under the word `word`.
    pub(crate) const fn new(value: T, as_choice: Choosable) -> Offered<T> {
        Offered { value, as_choice }
    }

    /// The offer of `all` of `value`; `None` for a value not offered.
    pub(crate) fn of(all: &[Offered<T>], value: T) -> Option<&Offered<T>> {
        all.iter().find(|one| one.value == value)
    }

    /// The word `value` is offered by among `all`; `None` for a value not offered.
    pub(crate) fn word_of(all: &[Offered<T>], value: T) -> Option<Key> {
        Self::of(all, value).map(|one| one.as_choice.word)
    }

    /// The field of `all` with `standing` chosen.
    pub(crate) fn field(all: &[Offered<T>], standing: T) -> Holds {
        let chosen = Self::of(all, standing).map_or("", |one| one.as_choice.code);
        Holds::Choice(Chosen { codes: all.iter().map(|one| one.as_choice).collect(), standing: chosen })
    }

    /// The value of `all` `given` chooses.
    pub(crate) fn given(all: &[Offered<T>], given: &Given) -> Option<T> {
        let Given::Choice(key) = given else { return None };
        all.iter().find(|one| one.as_choice.code == key.as_str()).map(|one| one.value)
    }
}

/// A cell of the table of the records that says `word`; an empty one for none, so a row has a cell under every head.
pub(crate) fn word_cell(word: Option<Key>) -> ItemCell {
    let words =
        word.map_or_else(|| Phrase::new(key!("choice-named")).with("name", Arg::Text(String::new())), Phrase::new);
    ItemCell { words, hint: None, order: None }
}

/// What was given in a field of a card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Given {
    /// A number.
    Number(f64),
    /// No number: the field left empty where that is a number not known.
    Unknown,
    /// A button of the card pressed.
    Pressed,
    /// A text.
    Text(String),
    /// A choice.
    Choice(ChoiceKey),
}

impl Given {
    /// The number given.
    pub(crate) fn number(&self) -> Option<f64> {
        if let Given::Number(value) = self { Some(*value) } else { None }
    }

    /// The text given.
    pub(crate) fn text(&self) -> Option<&str> {
        if let Given::Text(text) = self { Some(text) } else { None }
    }
}

/// The code of the name of a record, a field of every card.
pub(crate) const NAME: &str = "name";

/// WHOSE A CARD IS: a record of a library, or a file of a machine or a controller - the codes of their rows begin
/// apart, so a field of one is never taken for a field of the other of the same number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CardOf {
    /// A record of a library of the shelf.
    Record,
    /// The file of a machine.
    Machine,
    /// The file of a controller.
    Controller,
}

impl CardOf {
    /// The beginning of the code of a row of its card: the field and the number of the record follow.
    fn prefix(self) -> &'static str {
        match self {
            CardOf::Record => "lib-card-",
            CardOf::Machine => "machine-card-",
            CardOf::Controller => "controller-card-",
        }
    }
}

/// A field of a record an event names.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FieldGiven {
    /// The number of the record.
    pub(crate) record: u64,
    /// The field.
    pub(crate) field: String,
    /// What was given.
    pub(crate) given: Given,
}

impl FieldGiven {
    /// What `event` gives in a field of a card of `card`; `None` for an event of another row.
    pub(crate) fn of(event: &UiEvent, card: CardOf) -> Option<FieldGiven> {
        let of = |row: &RowCode, given| {
            let (field, record) = row.as_str().strip_prefix(card.prefix())?.rsplit_once('-')?;
            Some(FieldGiven { record: record.parse().ok()?, field: field.to_owned(), given })
        };
        match event {
            UiEvent::Numbered(numbered) => of(&numbered.row, numbered.value.map_or(Given::Unknown, Given::Number)),
            UiEvent::Renamed(renamed) => of(&renamed.row, Given::Text(renamed.text.clone())),
            UiEvent::ChoiceMade(made) => of(&made.row, Given::Choice(made.choice.clone())),
            UiEvent::Button(code) => of(code, Given::Pressed),
            UiEvent::Toggled(_)
            | UiEvent::ListPicked(_)
            | UiEvent::ListOpened(_)
            | UiEvent::ListDeleted(_)
            | UiEvent::ListPressed(_)
            | UiEvent::ListChosen(_)
            | UiEvent::TextGiven(_)
            | UiEvent::FolderChosen(_)
            | UiEvent::ListCarried(_)
            | UiEvent::ListCarriedOut(_)
            | UiEvent::ListTicked(_) => None,
        }
    }

    /// `record` WITH WHAT WAS GIVEN in its field: its name, or a field of its kind.
    pub(crate) fn put_in<R: CardRecord>(&self, record: &R) -> Option<R> {
        if self.field != NAME {
            return record.changed(&self.field, &self.given);
        }
        let text = self.given.text()?;
        let name = if text.is_empty() { RecordName::Described } else { RecordName::Typed(text.to_owned()) };
        Some(record.named(name))
    }
}

/// How the fields of a card are drawn.
#[derive(Clone, Copy)]
pub(crate) struct CardLook<'a> {
    /// Whose card it is.
    pub(crate) of: CardOf,
    /// The number of the record: an event of a field left for another record still names this one.
    pub(crate) record: u64,
    /// The name of the record as shown.
    pub(crate) name: &'a DisplayName,
    /// Whose it is: a record of the person's is edited, a built-in one is read.
    pub(crate) from: ShelfFrom,
    /// The words the person reads.
    pub(crate) words: &'a dyn ShownWords,
    /// How the person reads numbers.
    pub(crate) numbers: NumberStyle,
}

/// THE ROWS OF THE FIELDS OF `record`: its name first, then the parts of its kind.
pub(crate) fn card_rows<R: CardRecord>(record: &R, look: CardLook<'_>) -> Vec<UiRow> {
    let mut rows = Vec::new();
    if look.from == ShelfFrom::Own {
        rows.extend(row_code(NAME, look).map(|id| {
            UiRow::Name(NameRow {
                id,
                caption: builtin(key!("cam-lib-field-name")),
                name: look.name.clone(),
                empty: NameEmpty::Given,
            })
        }));
    }
    rows.extend(part_rows(record.parts(), look));
    rows
}

/// THE ROWS OF THE PARTS `parts` OF A CARD, edited where the card is the person's, read where it is built in.
pub(crate) fn part_rows(parts: Vec<CardPart>, look: CardLook<'_>) -> Vec<UiRow> {
    parts
        .into_iter()
        .filter_map(|part| match part {
            CardPart::Title(words) => Some(UiRow::Heading(words)),
            CardPart::Note(words) => Some(UiRow::Note(words)),
            CardPart::Field(field) => match look.from {
                ShelfFrom::Own => edited(field, look),
                ShelfFrom::BuiltIn => read(&field, look),
            },
            CardPart::Press(press) => match look.from {
                ShelfFrom::Own => pressed_row(&press, look),
                ShelfFrom::BuiltIn => None,
            },
            CardPart::Drawing(row) => Some(UiRow::Profile(row)),
        })
        .collect()
}

/// The button `press` of the card `look` draws.
fn pressed_row(press: &CardPress, look: CardLook<'_>) -> Option<UiRow> {
    let code = row_code(&press.code, look)?;
    Some(UiRow::Button(ButtonRow {
        word: builtin(press.word),
        icon: None,
        does: ButtonDoes::Event(code),
        hint: None,
        can: ButtonCan::Pressable,
    }))
}

/// The code of the row of the field `field` of the card `look` draws.
fn row_code(field: &str, look: CardLook<'_>) -> Option<RowCode> {
    RowCode::numbered(&format!("{}{field}-", look.of.prefix()), look.record)
}

/// The field edited in place.
fn edited(field: CardField, look: CardLook<'_>) -> Option<UiRow> {
    let id = row_code(&field.code, look)?;
    let caption = builtin(field.caption);
    Some(match field.holds {
        Holds::Number(Numeric { value, spec, empty }) => UiRow::Number(NumberRow { id, caption, value, spec, empty }),
        Holds::Text(Worded { text, empty }) => {
            UiRow::Name(NameRow { id, caption, name: DisplayName::Given(text), empty })
        }
        Holds::Choice(Chosen { codes, standing }) => {
            let choice = |one: Choosable| {
                let key = ChoiceKey::new(one.code).ok()?;
                Some(ModeChoice { key, word: builtin(one.word), icon: None, hint: None })
            };
            UiRow::Choice(ChoiceRow {
                id,
                caption,
                choices: codes.into_iter().filter_map(choice).collect(),
                chosen: ChoiceKey::new(standing).ok()?,
                look: ChoiceLook::List,
            })
        }
    })
}

/// The field read only; nothing for a text left empty, or a size not known.
fn read(field: &CardField, look: CardLook<'_>) -> Option<UiRow> {
    let reads = match &field.holds {
        Holds::Number(number) => number_words(*number, look)?,
        Holds::Text(Worded { text, .. }) => {
            (!text.is_empty()).then(|| Phrase::new(key!("choice-named")).with("name", Arg::Text(text.clone())))?
        }
        Holds::Choice(chosen) => {
            Phrase::new(chosen.codes.iter().find(|one| one.code == chosen.standing).map(|one| one.word)?)
        }
    };
    Some(UiRow::Readout(ReadoutRow { caption: MessageKey::Builtin(field.caption), reads }))
}

/// A number with its unit, as the person reads numbers.
fn number_words(number: Numeric, look: CardLook<'_>) -> Option<Phrase> {
    let shown = format_value(&look.numbers, number.spec.quantity, number.value?);
    let text = shown.map_or_else(String::new, |shown| {
        let unit = shown.unit_key.map_or_else(String::new, |unit| look.words.say(&Phrase::new(unit)));
        format!("{}{unit}", shown.digits)
    });
    Some(Phrase::new(key!("choice-named")).with("name", Arg::Text(text)))
}
