//! THE PRESETS ON THE CARD OF A CUTTER. The one job owned here: the fields of the cutter's own rates - the stock each
//! is for, its speed, its chip and its plunge - read off the record and put back into it, a preset added and taken
//! away; the speed, the share and the chip take what those of a material take.

use qymcad_phrase::{Phrase, key};
use qymcad_toolpath::{CutterPreset, PresetChip, PresetFor, SpindleIntent, ToolRecord};

use crate::card_fields::{CardPart, Choosable, Given, Holds, Numeric, Offered, field};
use crate::material_card::{FAMILIES, SPEEDS, Speed, chip_spec, press, share_spec, speed_value};

/// What the code of every field of a preset starts with.
pub(crate) const PRESET: &str = "preset-";

/// The preset a cutter is first given: the 18000 turns a speed by turns starts from ([`Speed::first`]), the chip and
/// the plunge of a carbide end mill of 6.35 mm in softwood of the built-in materials (0.025 to 0.127 mm, 0.35 of the
/// feed along) - the middle of wood on a router.
const FIRST: CutterPreset = CutterPreset {
    for_stock: PresetFor::Any,
    spindle: SpindleIntent::Fixed { rpm: 18_000.0 },
    chip: PresetChip { low: 0.025, high: 0.127 },
    plunge_share: 0.35,
};

/// The stocks a preset is for: any, and every family of materials.
fn stocks() -> Vec<Offered<PresetFor>> {
    let any = Offered::new(PresetFor::Any, Choosable { code: "any", word: key!("cam-lib-preset-any") });
    let families = FAMILIES.iter().map(|family| Offered::new(PresetFor::Family(family.value), family.as_choice));
    std::iter::once(any).chain(families).collect()
}

/// The fields of the presets of `record`, under their title, and the button that adds one.
pub(crate) fn preset_parts(record: &ToolRecord) -> Vec<CardPart> {
    let stocks = stocks();
    let number = |value, spec| Holds::Number(Numeric::known(value, spec));
    let mut parts = vec![CardPart::Title(Phrase::new(key!("cam-lib-presets")))];
    for (at, preset) in record.presets.iter().enumerate() {
        let speed = Speed::of(preset.spindle);
        let code = |name: &str| format!("{PRESET}{name}-{at}");
        parts.extend([
            field(code("for"), key!("cam-lib-field-preset-for"), Offered::field(&stocks, preset.for_stock)),
            field(code("mode"), key!("cam-lib-field-mode"), Offered::field(&SPEEDS, speed)),
            field(code("speed"), key!("cam-lib-field-speed"), number(speed_value(preset.spindle), speed.spec())),
            field(code("low"), key!("cam-lib-field-chip-low"), number(preset.chip.low, chip_spec())),
            field(code("high"), key!("cam-lib-field-chip-high"), number(preset.chip.high, chip_spec())),
            field(code("plunge"), key!("cam-lib-field-plunge"), number(preset.plunge_share, share_spec())),
            press(code("remove"), key!("cam-lib-preset-remove")),
        ]);
    }
    if added(&record.presets).is_some() {
        parts.push(press(format!("{PRESET}add"), key!("cam-lib-preset-add")));
    }
    parts
}

/// The preset added to `presets`: a copy of its last (the first one's numbers for the first), for the first stock no
/// preset among them is for; `None` where every stock has one.
fn added(presets: &[CutterPreset]) -> Option<CutterPreset> {
    let taken = |stock: PresetFor| presets.iter().any(|preset| preset.for_stock == stock);
    let for_stock = stocks().into_iter().map(|offered| offered.value).find(|stock| !taken(*stock))?;
    let like = presets.last().copied().unwrap_or(FIRST);
    Some(CutterPreset { for_stock, ..like })
}

/// The presets of a cutter with `given` in the field of a preset `field` (`preset-<name>-<at>`, `preset-add`); `None`
/// for a field of no preset, or a value its field does not take.
pub(crate) fn presets_changed(presets: &[CutterPreset], field: &str, given: &Given) -> Option<Vec<CutterPreset>> {
    let rest = field.strip_prefix(PRESET)?;
    let mut presets = presets.to_vec();
    if rest == "add" {
        let preset = added(&presets)?;
        presets.push(preset);
        return Some(presets);
    }
    let mut pieces = rest.rsplitn(2, '-');
    let at = pieces.next()?.parse::<usize>().ok().filter(|at| *at < presets.len())?;
    let name = pieces.next()?;
    if name == "remove" {
        let _gone = presets.remove(at);
        return Some(presets);
    }
    let preset = presets.get_mut(at)?;
    match name {
        "for" => preset.for_stock = Offered::given(&stocks(), given)?,
        "mode" => {
            let speed = Offered::given(&SPEEDS, given)?;
            preset.spindle = speed.intent(speed.first());
        }
        "speed" => preset.spindle = Speed::of(preset.spindle).intent(given.number()?),
        "low" => preset.chip.low = given.number()?,
        "high" => preset.chip.high = given.number()?,
        "plunge" => preset.plunge_share = given.number()?,
        _ => return None,
    }
    Some(presets)
}
