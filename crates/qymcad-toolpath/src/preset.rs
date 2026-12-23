//! THE CUTTER'S OWN RATES, taken before those of the material of the stock: a preset of a cutter for one family of
//! materials or for any, its speed, its chip and its plunge. The one job owned here: which preset a cutter offers a
//! stock and the cutting data it makes of it, so the rates are worked out by the one door of the material's
//! ([`crate::cutting_rates`]) with its thinning, its machine and its remarks alike.

use serde::{Deserialize, Serialize};

use crate::{ChipLoadPoint, InputRefusal, MaterialCutting, MaterialFamily, SpindleIntent, ToolRecord};

/// What the cutting data made of a preset name as their source: the cutter's own numbers, not a maker's table.
const SOURCE: &str = "the cutter's own preset";

/// The stock a preset of a cutter is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresetFor {
    /// Any stock: taken where no preset of the stock's family is.
    Any,
    /// The stock of one family of materials.
    Family(MaterialFamily),
}

/// The chip a tooth of the cutter takes, mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PresetChip {
    /// The thinnest chip that cuts and does not rub, mm.
    pub low: f64,
    /// The chip for a stiff machine, mm.
    pub high: f64,
}

/// A preset of a cutter: its own rates for a stock, taken before the material's.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CutterPreset {
    /// The stock it is for.
    pub for_stock: PresetFor,
    /// How the spindle is asked.
    pub spindle: SpindleIntent,
    /// The chip a tooth takes.
    pub chip: PresetChip,
    /// The plunge as a share of the feed along.
    pub plunge_share: f64,
}

impl ToolRecord {
    /// THE PRESET OFFERED A STOCK of `family` (`None` where the stock has no material): the one of its family, else the
    /// one for any.
    #[must_use]
    pub fn preset_for(&self, family: Option<MaterialFamily>) -> Option<&CutterPreset> {
        let of = |wanted: PresetFor| self.presets.iter().find(|preset| preset.for_stock == wanted);
        family.and_then(|family| of(PresetFor::Family(family))).or_else(|| of(PresetFor::Any))
    }

    /// The cutting data the preset `preset` makes for this cutter: its class and material, one row of the chip at its
    /// diameter.
    #[must_use]
    pub fn preset_cutting(&self, preset: &CutterPreset) -> MaterialCutting {
        let PresetChip { low, high } = preset.chip;
        MaterialCutting {
            class: self.class(),
            cutter: self.made_of,
            spindle: preset.spindle,
            chip_load: vec![ChipLoadPoint { diameter: self.shape.rated_diameter().mm, low, high }],
            plunge_share: preset.plunge_share,
            source: SOURCE.to_owned(),
        }
    }

    /// WHY A PRESET OF THE CUTTER IS NONE, or `None`: two for one stock, or the cutting data of one refused as a
    /// material's are ([`MaterialCutting::problem`]).
    #[must_use]
    pub fn presets_refused(&self) -> Option<InputRefusal> {
        let alike =
            |preset: &CutterPreset| self.presets.iter().filter(|other| other.for_stock == preset.for_stock).count();
        if self.presets.iter().any(|preset| alike(preset) > 1) {
            return Some(InputRefusal::PresetTwice);
        }
        self.presets
            .iter()
            .find_map(|preset| self.preset_cutting(preset).problem().map(|problem| InputRefusal::Preset { problem }))
    }
}
