//! THE CARD OF A CONTROLLER: how its files are named and ended, how its blocks are numbered and parted, the numbers of
//! its words, its arcs, its first move after a tool change, its coolant and its comments, as fields over the text of
//! its file. The one job owned here: the fields of a controller ([`ControllerShown`]) laid as a card, and a field
//! changed turned into the field of the file it puts ([`ControllerPut`]); the text is written again by the one writer
//! of the file ([`qymcad_post::Controller::rewritten`]).

use qymcad_phrase::{Phrase, key};
use qymcad_post::{
    ArcCentre, CommentStyle, ControllerPut, ControllerShown, DecimalPoint, FirstMove, LineEnd, LinesNumbered,
    MAX_DECIMALS, Spacing,
};
use qymcad_tool::{NameEmpty, NumberEmpty};
use qymcad_value::{CountRange, NumberKind, Quantity, ValueSpec, ZeroRule, count_of};

use crate::card_fields::{CardPart, Choosable, Given, Holds, NAME, Numeric, Offered, Worded, field};
use crate::tool_parts::{count_spec, field_range};

/// The highest number of a block, and the longest line, a field takes.
const MOST_COUNT: u32 = 99_999;

// The codes of the fields of the card: the one spelling the parts and what a field given puts both read.
/// The code of a field of the card.
const EXTENSION: &str = "extension";
/// The code of a field of the card.
const LINE_END: &str = "line-end";
/// The code of a field of the card.
const NUMBERED: &str = "numbered";
/// The code of a field of the card.
const FIRST_NUMBER: &str = "first-number";
/// The code of a field of the card.
const NUMBER_STEP: &str = "number-step";
/// The code of a field of the card.
const MAX_LINE: &str = "max-line";
/// The code of a field of the card.
const SPACING: &str = "spacing";
/// The code of a field of the card.
const DECIMALS: &str = "decimals";
/// The code of a field of the card.
const POINT: &str = "point";
/// The code of a field of the card.
const FEED_DECIMALS: &str = "feed-decimals";
/// The code of a field of the card.
const CENTRE: &str = "centre";
/// The code of a field of the card.
const FIRST_MOVE: &str = "first-move";
/// The code of a field of the card.
const FLOOD: &str = "flood";
/// The code of a field of the card.
const MIST: &str = "mist";
/// The code of a field of the card.
const COMMENTS: &str = "comments";

/// The ends of a line.
const LINE_ENDS: [Offered<LineEnd>; 2] = [
    Offered::new(LineEnd::Lf, Choosable { code: "lf", word: key!("cam-controller-line-end-lf") }),
    Offered::new(LineEnd::CrLf, Choosable { code: "cr-lf", word: key!("cam-controller-line-end-cr-lf") }),
];

/// Whether blocks are numbered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Numbered {
    No,
    Yes,
}

/// The two ways of the numbers of blocks.
const NUMBERINGS: [Offered<Numbered>; 2] = [
    Offered::new(Numbered::No, Choosable { code: "off", word: key!("cam-controller-numbered-no") }),
    Offered::new(Numbered::Yes, Choosable { code: "on", word: key!("cam-controller-numbered-yes") }),
];

/// What parts the words of a block.
const SPACINGS: [Offered<Spacing>; 2] = [
    Offered::new(Spacing::Spaced, Choosable { code: "spaced", word: key!("cam-controller-spacing-spaced") }),
    Offered::new(Spacing::Packed, Choosable { code: "packed", word: key!("cam-controller-spacing-packed") }),
];

/// The point of a whole number.
const POINTS: [Offered<DecimalPoint>; 2] = [
    Offered::new(DecimalPoint::Always, Choosable { code: "always", word: key!("cam-controller-point-always") }),
    Offered::new(
        DecimalPoint::WhenFraction,
        Choosable { code: "when-fraction", word: key!("cam-controller-point-when-fraction") },
    ),
];

/// The ways the centre of an arc is given.
const CENTRES: [Offered<ArcCentre>; 4] = [
    Offered::new(
        ArcCentre::Incremental,
        Choosable { code: "incremental", word: key!("cam-controller-centre-incremental") },
    ),
    Offered::new(ArcCentre::Absolute, Choosable { code: "absolute", word: key!("cam-controller-centre-absolute") }),
    Offered::new(ArcCentre::Radius, Choosable { code: "radius", word: key!("cam-controller-centre-radius") }),
    Offered::new(ArcCentre::NotWritten, Choosable { code: "none", word: key!("cam-controller-centre-none") }),
];

/// The orders of the first move after a tool change.
const FIRST_MOVES: [Offered<FirstMove>; 3] = [
    Offered::new(FirstMove::XyThenZ, Choosable { code: "xy-z", word: key!("cam-controller-first-xy-z") }),
    Offered::new(FirstMove::ZThenXy, Choosable { code: "z-xy", word: key!("cam-controller-first-z-xy") }),
    Offered::new(FirstMove::AsWritten, Choosable { code: "straight", word: key!("cam-controller-first-straight") }),
];

/// The marks of a comment.
const COMMENT_STYLES: [Offered<CommentStyle>; 3] = [
    Offered::new(CommentStyle::Parens, Choosable { code: "parens", word: key!("cam-controller-comments-parens") }),
    Offered::new(
        CommentStyle::Semicolon,
        Choosable { code: "semicolon", word: key!("cam-controller-comments-semicolon") },
    ),
    Offered::new(CommentStyle::Omitted, Choosable { code: "omitted", word: key!("cam-controller-comments-omitted") }),
];

/// THE PARTS OF THE CARD OF `shown`, top to bottom, under its name.
pub(crate) fn controller_parts(shown: &ControllerShown) -> Vec<CardPart> {
    let title = |key| CardPart::Title(Phrase::new(key));
    let count = |value: u32| Holds::Number(Numeric::known(f64::from(value), count_spec(MOST_COUNT)));
    let mut parts = vec![
        title(key!("cam-controller-card-file")),
        field(EXTENSION, key!("cam-controller-field-extension"), word(Some(&shown.extension), NameEmpty::Refused)),
        field(LINE_END, key!("cam-controller-field-line-end"), Offered::field(&LINE_ENDS, shown.line_end)),
        title(key!("cam-controller-card-blocks")),
    ];
    let numbered = |is| field(NUMBERED, key!("cam-controller-field-numbered"), Offered::field(&NUMBERINGS, is));
    match shown.lines {
        LinesNumbered::Off => parts.push(numbered(Numbered::No)),
        LinesNumbered::On { first, step } => parts.extend([
            numbered(Numbered::Yes),
            field(FIRST_NUMBER, key!("cam-controller-field-first-number"), count(first)),
            field(NUMBER_STEP, key!("cam-controller-field-number-step"), count(step)),
        ]),
    }
    let max_line =
        Numeric { value: shown.max_line.map(f64::from), spec: count_spec(MOST_COUNT), empty: NumberEmpty::Unknown };
    parts.extend([
        field(SPACING, key!("cam-controller-field-spacing"), Offered::field(&SPACINGS, shown.spacing)),
        field(MAX_LINE, key!("cam-controller-field-max-line"), Holds::Number(max_line)),
        title(key!("cam-controller-card-numbers")),
        field(DECIMALS, key!("cam-controller-field-decimals"), decimals(shown.decimals)),
        field(POINT, key!("cam-controller-field-point"), Offered::field(&POINTS, shown.point)),
        field(FEED_DECIMALS, key!("cam-controller-field-feed-decimals"), decimals(shown.feed_decimals)),
        title(key!("cam-controller-card-moves")),
        field(CENTRE, key!("cam-controller-field-centre"), Offered::field(&CENTRES, shown.centre)),
        field(FIRST_MOVE, key!("cam-controller-field-first-move"), Offered::field(&FIRST_MOVES, shown.first_move)),
        title(key!("cam-controller-card-words")),
        field(FLOOD, key!("cam-controller-field-flood"), word(shown.flood.as_deref(), NameEmpty::Given)),
        field(MIST, key!("cam-controller-field-mist"), word(shown.mist.as_deref(), NameEmpty::Given)),
        field(COMMENTS, key!("cam-controller-field-comments"), Offered::field(&COMMENT_STYLES, shown.comments)),
    ]);
    parts
}

/// A field of the word `text`, empty for none.
fn word(text: Option<&str>, empty: NameEmpty) -> Holds {
    Holds::Text(Worded { text: text.unwrap_or_default().to_owned(), empty })
}

/// A field of `value` decimals, none among them.
fn decimals(value: u8) -> Holds {
    let range = field_range(0.0..=f64::from(MAX_DECIMALS));
    let spec = ValueSpec { quantity: Quantity::Count, range, number: NumberKind::Whole, zero: ZeroRule::Takes };
    Holds::Number(Numeric::known(f64::from(value), spec))
}

/// The decimals `given`.
fn decimals_given(given: &Given) -> Option<u8> {
    let count = count_of(given.number()?, CountRange { min: 0, max: u32::from(MAX_DECIMALS) })?;
    u8::try_from(count).ok()
}

/// The count from 1 `given`.
fn count_given(given: &Given) -> Option<u32> {
    count_of(given.number()?, CountRange { min: 1, max: MOST_COUNT })
}

/// The word typed as `text`; `None` for a field left empty.
fn word_typed(text: &str) -> Option<String> {
    let word = text.trim();
    (!word.is_empty()).then(|| word.to_owned())
}

/// THE FIELD OF THE FILE `given` IN THE FIELD `field` OF THE CARD PUTS; `None` for a field the card has not, or a thing
/// given that is none. Numbers are asked for only where they are not written yet, so the choice made again keeps them.
pub(crate) fn controller_put(shown: &ControllerShown, field: &str, given: &Given) -> Option<ControllerPut> {
    Some(match field {
        NAME => ControllerPut::Name(given.text()?.to_owned()),
        EXTENSION => ControllerPut::Extension(given.text()?.trim().trim_start_matches('.').to_owned()),
        LINE_END => ControllerPut::LineEnd(Offered::given(&LINE_ENDS, given)?),
        NUMBERED => match Offered::given(&NUMBERINGS, given)? {
            Numbered::No => ControllerPut::Unnumbered,
            Numbered::Yes if shown.lines == LinesNumbered::Off => ControllerPut::Numbered,
            Numbered::Yes => return None,
        },
        FIRST_NUMBER => ControllerPut::FirstNumber(count_given(given)?),
        NUMBER_STEP => ControllerPut::NumberStep(count_given(given)?),
        MAX_LINE if *given == Given::Unknown => ControllerPut::MaxLine(None),
        MAX_LINE => ControllerPut::MaxLine(Some(count_given(given)?)),
        SPACING => ControllerPut::Spacing(Offered::given(&SPACINGS, given)?),
        DECIMALS => ControllerPut::Decimals(decimals_given(given)?),
        POINT => ControllerPut::Point(Offered::given(&POINTS, given)?),
        FEED_DECIMALS => ControllerPut::FeedDecimals(decimals_given(given)?),
        CENTRE => ControllerPut::Centre(Offered::given(&CENTRES, given)?),
        FIRST_MOVE => ControllerPut::FirstMove(Offered::given(&FIRST_MOVES, given)?),
        FLOOD => ControllerPut::Flood(word_typed(given.text()?)),
        MIST => ControllerPut::Mist(word_typed(given.text()?)),
        COMMENTS => ControllerPut::Comments(Offered::given(&COMMENT_STYLES, given)?),
        _ => return None,
    })
}
