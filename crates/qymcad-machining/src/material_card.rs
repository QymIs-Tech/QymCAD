//! THE CARD OF A MATERIAL. The one job owned here: the fields of a material - its family, what else it is called, and
//! for each class of cutter the speed it asks, the plunge, the chip by diameter and where the numbers come from - read
//! off its record and put back into it.

use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_tool::NameEmpty;
use qymcad_tooling::made_of;
use qymcad_toolpath::{
    ChipLoadPoint, MaterialCutting, MaterialFamily, MaterialRecord, RecordName, SpindleIntent, class_word,
};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::card_fields::{
    CardField, CardPart, CardRecord, Choosable, FirstLibrary, Given, Holds, Numeric, Offered, Worded,
};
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
    let number = |value, spec| Holds::Number(Numeric { value, spec });
    let source = Worded { text: data.source.clone(), empty: NameEmpty::Refused };
    let mut parts = vec![
        CardPart::Title(title),
        field(format!("mode-{at}"), key!("cam-lib-field-mode"), Offered::field(&SPEEDS, speed)),
        field(format!("speed-{at}"), key!("cam-lib-field-speed"), number(speed_value(data.spindle), speed.spec())),
        field(format!("plunge-{at}"), key!("cam-lib-field-plunge"), number(data.plunge_share, share_spec())),
        field(format!("source-{at}"), key!("cam-lib-field-source"), Holds::Text(source)),
    ];
    for (row, point) in data.chip_load.iter().enumerate() {
        let note = Phrase::new(key!("cam-lib-chip-at")).with("diameter", Arg::length(point.diameter));
        parts.extend([
            CardPart::Note(note),
            field(format!("low-{at}-{row}"), key!("cam-lib-field-chip-low"), number(point.low, chip_spec())),
            field(format!("high-{at}-{row}"), key!("cam-lib-field-chip-high"), number(point.high, chip_spec())),
        ]);
    }
    parts
}

/// `data` with `given` in its field `name`, of the row `row` of its chips for a chip.
fn class_changed(data: &mut MaterialCutting, name: &str, row: Option<&str>, given: &Given) -> Option<()> {
    let mut chip = |put: &dyn Fn(&mut ChipLoadPoint, f64)| {
        let point = data.chip_load.get_mut(row?.parse::<usize>().ok()?)?;
        given.number().map(|value| put(point, value))
    };
    match name {
        "low" => chip(&|point, value| point.low = value)?,
        "high" => chip(&|point, value| point.high = value)?,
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

impl CardRecord for MaterialRecord {
    const FIRST: FirstLibrary = FirstLibrary { id: "my-materials", name: key!("cam-lib-my-materials") };

    fn parts(&self) -> Vec<CardPart> {
        let also = Worded { text: self.also.join(BETWEEN), empty: NameEmpty::Given };
        let mut parts = vec![
            field("family".to_owned(), key!("cam-lib-field-family"), Offered::field(&FAMILIES, self.family)),
            field("also".to_owned(), key!("cam-lib-field-also"), Holds::Text(also)),
        ];
        parts.extend(self.cutting.iter().enumerate().flat_map(|(at, data)| class_parts(at, data)));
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
            of_class => {
                let mut pieces = of_class.split('-');
                let name = pieces.next()?;
                let data = record.cutting.get_mut(pieces.next()?.parse::<usize>().ok()?)?;
                class_changed(data, name, pieces.next(), given)?;
            }
        }
        Some(record)
    }

    fn name(&self) -> &RecordName {
        &self.name
    }

    fn named(&self, name: RecordName) -> MaterialRecord {
        MaterialRecord { name, ..self.clone() }
    }

    fn cells(&self) -> Vec<Phrase> {
        let named = FAMILIES.iter().find(|one| one.value == self.family);
        named.map(|one| Phrase::new(one.as_choice.word)).into_iter().collect()
    }

    fn also(&self) -> Option<Phrase> {
        let names: Vec<Arg> = self.also.iter().cloned().map(Arg::Text).collect();
        (!names.is_empty()).then(|| Phrase::new(key!("choice-named")).with("name", Arg::List(names)))
    }

    fn taken_by(&self, tool: &str) -> Option<&'static str> {
        (tool == crate::setup_tool::TOOL).then_some(MATERIAL)
    }
}
