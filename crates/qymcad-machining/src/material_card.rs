//! THE CARD OF A MATERIAL. The one job owned here: the fields of a material - its family, what else it is called, and
//! for each class of cutter the speed it asks, the plunge, the chip by diameter and where the numbers come from - read
//! off its record and put back into it.

use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_tool::{ItemCell, NameEmpty};
use qymcad_tooling::made_of;
use qymcad_toolpath::{
    ChipLoadPoint, CutterClass, CutterMaterial, MaterialCutting, MaterialFamily, MaterialRecord, RecordName,
    SpindleIntent, class_key, class_word,
};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::card_fields::{
    CardField, CardPart, CardPress, CardRecord, Choosable, FirstLibrary, Given, Holds, Numeric, Offered, Worded,
    word_cell,
};
use crate::cutter_card::MADE_OF;
use crate::setups::MATERIAL;
use crate::tool_parts::{bounded_spec, field_range};

/// `family` offered by the code `code` under `word`.
const fn family(family: MaterialFamily, code: &'static str, word: Key) -> Offered<MaterialFamily> {
    Offered::new(family, Choosable { code, word })
}

/// The families of materials.
const FAMILIES: [Offered<MaterialFamily>; 15] = [
    family(MaterialFamily::Softwood, "softwood", key!("cam-family-softwood")),
    family(MaterialFamily::Hardwood, "hardwood", key!("cam-family-hardwood")),
    family(MaterialFamily::SheetWood, "sheet-wood", key!("cam-family-sheet-wood")),
    family(MaterialFamily::Fibreboard, "fibreboard", key!("cam-family-fibreboard")),
    family(MaterialFamily::SoftPlastic, "soft-plastic", key!("cam-family-soft-plastic")),
    family(MaterialFamily::HardPlastic, "hard-plastic", key!("cam-family-hard-plastic")),
    family(MaterialFamily::Acetal, "acetal", key!("cam-family-acetal")),
    family(MaterialFamily::Foam, "foam", key!("cam-family-foam")),
    family(MaterialFamily::Aluminium, "aluminium", key!("cam-family-aluminium")),
    family(MaterialFamily::CopperAlloy, "copper-alloy", key!("cam-family-copper-alloy")),
    family(MaterialFamily::Composite, "composite", key!("cam-family-composite")),
    family(MaterialFamily::CastIron, "cast-iron", key!("cam-family-cast-iron")),
    family(MaterialFamily::Steel, "steel", key!("cam-family-steel")),
    family(MaterialFamily::Stainless, "stainless", key!("cam-family-stainless")),
    family(MaterialFamily::Titanium, "titanium", key!("cam-family-titanium")),
];

/// `class` offered by the code `code`, under its one word.
const fn class(class: CutterClass, code: &'static str) -> Offered<CutterClass> {
    Offered::new(class, Choosable { code, word: class_key(class) })
}

/// The classes of cutters a material gives its numbers for.
const CLASSES: [Offered<CutterClass>; 9] = [
    class(CutterClass::EndMill, "end-mill"),
    class(CutterClass::SingleFlute, "single-flute"),
    class(CutterClass::Compression, "compression"),
    class(CutterClass::Ball, "ball"),
    class(CutterClass::Cone, "cone"),
    class(CutterClass::Drill, "drill"),
    class(CutterClass::Tap, "tap"),
    class(CutterClass::Reamer, "reamer"),
    class(CutterClass::ThreadMill, "thread-mill"),
];

/// How much larger the diameter of a row of the chip added is than the last row's.
const NEXT_DIAMETER: f64 = 2.0;

/// How the speed of a class is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Speed {
    Surface,
    Share,
    Turns,
}

const SPEEDS: [Offered<Speed>; 3] = [
    Offered::new(Speed::Surface, Choosable { code: "surface", word: key!("cam-lib-speed-surface") }),
    Offered::new(Speed::Share, Choosable { code: "share", word: key!("cam-lib-speed-share") }),
    Offered::new(Speed::Turns, Choosable { code: "turns", word: key!("cam-lib-speed-turns") }),
];

impl Speed {
    /// How `intent` is given.
    fn of(intent: SpindleIntent) -> Speed {
        match intent {
            SpindleIntent::Surface { .. } => Speed::Surface,
            SpindleIntent::ShareOfMax { .. } => Speed::Share,
            SpindleIntent::Fixed { .. } => Speed::Turns,
        }
    }

    /// The speed `value` given so.
    fn intent(self, value: f64) -> SpindleIntent {
        match self {
            Speed::Surface => SpindleIntent::Surface { metres_per_minute: value },
            Speed::Share => SpindleIntent::ShareOfMax { share: value },
            Speed::Turns => SpindleIntent::Fixed { rpm: value },
        }
    }

    /// What a speed is given by when the way it is given is changed: the middle of wood on a router.
    fn first(self) -> f64 {
        match self {
            Speed::Surface => 300.0,
            Speed::Share => 0.75,
            Speed::Turns => 18_000.0,
        }
    }

    /// What its number takes.
    fn spec(self) -> ValueSpec {
        match self {
            Speed::Surface => bounded_spec(Quantity::Plain, 5000.0),
            Speed::Share => share_spec(),
            Speed::Turns => bounded_spec(Quantity::Turns, 100_000.0),
        }
    }
}

/// The number of the speed `intent`.
fn speed_value(intent: SpindleIntent) -> f64 {
    match intent {
        SpindleIntent::Surface { metres_per_minute } => metres_per_minute,
        SpindleIntent::ShareOfMax { share } => share,
        SpindleIntent::Fixed { rpm } => rpm,
    }
}

/// What a share takes: above nothing up to the whole.
fn share_spec() -> ValueSpec {
    let range = field_range(0.01..=1.0);
    ValueSpec { quantity: Quantity::Share, range, number: NumberKind::Real, zero: ZeroRule::Refused }
}

/// What a chip takes, mm: a micron to five millimetres.
fn chip_spec() -> ValueSpec {
    ValueSpec { range: field_range(0.001..=5.0), ..bounded_spec(Quantity::Plain, 5.0) }
}

/// The words joined in the field of what else a material is called.
const BETWEEN: &str = ", ";

/// A field of the card.
fn field(code: String, caption: Key, holds: Holds) -> CardPart {
    CardPart::Field(CardField { code, caption, holds })
}

/// The fields of the data `data` of the class at `at`.
fn class_parts(at: usize, data: &MaterialCutting) -> Vec<CardPart> {
    let speed = Speed::of(data.spindle);
    let title = Phrase::new(key!("cam-lib-class"))
        .with("class", Arg::Phrase(Box::new(class_word(data.class))))
        .with("made", Arg::Phrase(Box::new(made_of(data.cutter))));
    let number = |value, spec| Holds::Number(Numeric::known(value, spec));
    let source = Worded { text: data.source.clone(), empty: NameEmpty::Refused };
    let mut parts = vec![
        CardPart::Title(title),
        field(format!("class-{at}"), key!("cam-lib-field-class"), Offered::field(&CLASSES, data.class)),
        field(format!("made-{at}"), key!("cam-tool-card-made-of"), Offered::field(&MADE_OF, data.cutter)),
        field(format!("mode-{at}"), key!("cam-lib-field-mode"), Offered::field(&SPEEDS, speed)),
        field(format!("speed-{at}"), key!("cam-lib-field-speed"), number(speed_value(data.spindle), speed.spec())),
        field(format!("plunge-{at}"), key!("cam-lib-field-plunge"), number(data.plunge_share, share_spec())),
        field(format!("source-{at}"), key!("cam-lib-field-source"), Holds::Text(source)),
    ];
    let many = data.chip_load.len() > 1;
    for (row, point) in data.chip_load.iter().enumerate() {
        let diameter = number(point.diameter, bounded_spec(Quantity::Length, MOST_DIAMETER));
        parts.extend([
            field(format!("diameter-{at}-{row}"), key!("cam-lib-field-diameter"), diameter),
            field(format!("low-{at}-{row}"), key!("cam-lib-field-chip-low"), number(point.low, chip_spec())),
            field(format!("high-{at}-{row}"), key!("cam-lib-field-chip-high"), number(point.high, chip_spec())),
        ]);
        if many {
            parts.push(press(format!("drop-{at}-{row}"), key!("cam-lib-chip-remove")));
        }
    }
    if next_row(data).is_some() {
        parts.push(press(format!("chip-{at}"), key!("cam-lib-chip-add")));
    }
    parts
}

/// The row of the chip added after the last of `data`: its chip at twice its diameter; `None` past the largest
/// diameter a row holds, where the field of the row could not show it.
fn next_row(data: &MaterialCutting) -> Option<ChipLoadPoint> {
    let last = data.chip_load.last().copied()?;
    let diameter = last.diameter * NEXT_DIAMETER;
    (diameter <= MOST_DIAMETER).then_some(ChipLoadPoint { diameter, ..last })
}

/// The number of the row of the chip the code of a field ends with.
fn row_of(row: Option<&str>) -> Option<usize> {
    row?.parse::<usize>().ok()
}

/// The largest diameter of a row of the chip, mm: a face mill of a mill.
const MOST_DIAMETER: f64 = 200.0;

/// A button of the card.
fn press(code: String, word: Key) -> CardPart {
    CardPart::Press(CardPress { code, word })
}

/// A class of cutter and what the cutter is made of: what the data of a material are given for, once each.
struct ClassMade {
    class: CutterClass,
    cutter: CutterMaterial,
}

/// The data of the first class of cutter and material of the cutter `record` gives none for: a copy of its last data,
/// as a step added to a holder copies the top one; `None` where every pair is given.
fn class_added(record: &MaterialRecord) -> Option<MaterialCutting> {
    let given =
        |pair: &ClassMade| record.cutting.iter().any(|data| data.class == pair.class && data.cutter == pair.cutter);
    let pairs = CLASSES
        .iter()
        .flat_map(|class| MADE_OF.iter().map(|made| ClassMade { class: class.value, cutter: made.value }));
    let pair = pairs.into_iter().find(|pair| !given(pair))?;
    // a material holds one class at least, so there is always a last to copy
    let like = record.cutting.last().cloned()?;
    Some(MaterialCutting { class: pair.class, cutter: pair.cutter, ..like })
}

/// `data` with `given` in its field `name`, of the row `row` of its chips for a chip.
fn class_changed(data: &mut MaterialCutting, name: &str, row: Option<&str>, given: &Given) -> Option<()> {
    let mut chip = |put: &dyn Fn(&mut ChipLoadPoint, f64)| {
        let point = data.chip_load.get_mut(row_of(row)?)?;
        given.number().map(|value| put(point, value))
    };
    match name {
        "low" => chip(&|point, value| point.low = value)?,
        "high" => chip(&|point, value| point.high = value)?,
        "diameter" => {
            chip(&|point, value| point.diameter = value)?;
            // the rows stand by rising diameter, as the table is read
            data.chip_load.sort_by(|one, other| one.diameter.total_cmp(&other.diameter));
        }
        "drop" if data.chip_load.len() > 1 => {
            let _gone = data.chip_load.remove(row_of(row).filter(|row| *row < data.chip_load.len())?);
        }
        "chip" => data.chip_load.push(next_row(data)?),
        "class" => data.class = Offered::given(&CLASSES, given)?,
        "made" => data.cutter = Offered::given(&MADE_OF, given)?,
        "mode" => {
            let speed = Offered::given(&SPEEDS, given)?;
            data.spindle = speed.intent(speed.first());
        }
        "speed" => data.spindle = Speed::of(data.spindle).intent(given.number()?),
        "plunge" => data.plunge_share = given.number()?,
        "source" => given.text()?.clone_into(&mut data.source),
        _ => return None,
    }
    Some(())
}

/// `record` with `given` in the field `of_class` of one of its classes (`<name>-<class>[-<row>]`), or that class taken
/// away.
fn class_field_changed(record: &mut MaterialRecord, of_class: &str, given: &Given) -> Option<()> {
    let mut pieces = of_class.split('-');
    let name = pieces.next()?;
    let at = pieces.next()?.parse::<usize>().ok()?;
    if name == "remove" {
        // a material keeps one class at least: its numbers are what it is for
        let kept = record.cutting.len() > 1 && at < record.cutting.len();
        let _gone = kept.then(|| record.cutting.remove(at))?;
        return Some(());
    }
    class_changed(record.cutting.get_mut(at)?, name, pieces.next(), given)
}

impl CardRecord for MaterialRecord {
    const FIRST: FirstLibrary = FirstLibrary { id: "my-materials", name: key!("cam-lib-my-materials") };

    fn parts(&self) -> Vec<CardPart> {
        let also = Worded { text: self.also.join(BETWEEN), empty: NameEmpty::Given };
        let mut parts = vec![
            field("family".to_owned(), key!("cam-lib-field-family"), Offered::field(&FAMILIES, self.family)),
            field("also".to_owned(), key!("cam-lib-field-also"), Holds::Text(also)),
        ];
        let many = self.cutting.len() > 1;
        for (at, data) in self.cutting.iter().enumerate() {
            parts.extend(class_parts(at, data));
            if many {
                parts.push(press(format!("remove-{at}"), key!("cam-lib-class-remove")));
            }
        }
        parts.push(press("add-class".to_owned(), key!("cam-lib-class-add")));
        parts
    }

    fn changed(&self, field: &str, given: &Given) -> Option<MaterialRecord> {
        let mut record = self.clone();
        match field {
            "family" => record.family = Offered::given(&FAMILIES, given)?,
            "also" => {
                let names = given.text()?.split(',').map(str::trim).filter(|name| !name.is_empty());
                record.also = names.map(str::to_owned).collect();
            }
            "add-class" => record.cutting.push(class_added(self)?),
            of_class => class_field_changed(&mut record, of_class, given)?,
        }
        Some(record)
    }

    fn name(&self) -> &RecordName {
        &self.name
    }

    fn named(&self, name: RecordName) -> MaterialRecord {
        MaterialRecord { name, ..self.clone() }
    }

    const HEADS: &'static [Key] = &[key!("cam-lib-head-family")];

    fn cells(&self) -> Vec<ItemCell> {
        vec![word_cell(Offered::word_of(&FAMILIES, self.family))]
    }

    fn also(&self) -> Option<Phrase> {
        let names: Vec<Arg> = self.also.iter().cloned().map(Arg::Text).collect();
        (!names.is_empty()).then(|| Phrase::new(key!("choice-named")).with("name", Arg::List(names)))
    }

    fn taken_by(&self, tool: &str) -> Option<&'static str> {
        (tool == crate::setup_tool::TOOL).then_some(MATERIAL)
    }
}
