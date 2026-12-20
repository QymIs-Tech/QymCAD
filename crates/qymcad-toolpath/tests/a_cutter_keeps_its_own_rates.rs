//! THE CUTTER'S OWN RATES: a preset is offered the stock of its family before one for any, and none of another family;
//! the cutting data made of it are the cutter's class and material at its diameter; every way a list of presets is
//! no list - two for one stock, a chip, a speed or a plunge a material's data could not hold - is refused by its cause
//! in its own words, and a sound one is not.

use qymcad_math::Length;
use qymcad_phrase::Said;
use qymcad_toolpath::{
    CutterClass, CutterMaterial, CutterPreset, CutterShape, FlatEndMillSize, InputRefusal, MaterialFamily,
    MaterialProblem, PresetChip, PresetFor, SpindleIntent, ToolRecord,
};

/// A flat end mill of 6 mm, two flutes 20 long, carbide, with `presets`.
fn mill(presets: Vec<CutterPreset>) -> ToolRecord {
    let size = FlatEndMillSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(20.0) };
    ToolRecord { presets, ..ToolRecord::of(CutterShape::FlatEnd(size), CutterMaterial::Carbide) }
}

/// A sound preset for `for_stock`.
fn sound(for_stock: PresetFor) -> CutterPreset {
    CutterPreset {
        for_stock,
        spindle: SpindleIntent::Fixed { rpm: 18_000.0 },
        chip: PresetChip { low: 0.02, high: 0.06 },
        plunge_share: 0.3,
    }
}

/// One list of presets, the refusal it must be given and the key it says itself by.
struct Checked {
    presets: Vec<CutterPreset>,
    refusal: Option<InputRefusal>,
    key: &'static str,
}

#[test]
fn every_way_a_list_of_presets_is_no_list_is_refused_by_its_cause_and_a_sound_one_is_not() {
    let any = sound(PresetFor::Any);
    let soft = sound(PresetFor::Family(MaterialFamily::Softwood));
    let class = CutterClass::EndMill;
    let problem = |problem| Some(InputRefusal::Preset { problem });
    let cases = [
        Checked { presets: Vec::new(), refusal: None, key: "" },
        Checked { presets: vec![any], refusal: None, key: "" },
        Checked { presets: vec![any, soft], refusal: None, key: "" },
        Checked {
            presets: vec![any, soft, any],
            refusal: Some(InputRefusal::PresetTwice),
            key: "toolpath-preset-twice",
        },
        Checked { presets: vec![soft, soft], refusal: Some(InputRefusal::PresetTwice), key: "toolpath-preset-twice" },
        Checked {
            presets: vec![CutterPreset { chip: PresetChip { low: 0.08, high: 0.04 }, ..any }],
            refusal: problem(MaterialProblem::Table { class }),
            key: "toolpath-preset-chip",
        },
        Checked {
            presets: vec![soft, CutterPreset { chip: PresetChip { low: 0.0, high: 0.04 }, ..any }],
            refusal: problem(MaterialProblem::Table { class }),
            key: "toolpath-preset-chip",
        },
        Checked {
            presets: vec![CutterPreset { spindle: SpindleIntent::Fixed { rpm: 0.0 }, ..any }],
            refusal: problem(MaterialProblem::Spindle { class }),
            key: "toolpath-preset-spindle",
        },
        Checked {
            presets: vec![CutterPreset { spindle: SpindleIntent::ShareOfMax { share: 1.2 }, ..any }],
            refusal: problem(MaterialProblem::Spindle { class }),
            key: "toolpath-preset-spindle",
        },
        Checked {
            presets: vec![CutterPreset { plunge_share: 0.0, ..any }],
            refusal: problem(MaterialProblem::Plunge { class }),
            key: "toolpath-preset-plunge",
        },
        Checked {
            presets: vec![CutterPreset { plunge_share: 1.5, ..soft }],
            refusal: problem(MaterialProblem::Plunge { class }),
            key: "toolpath-preset-plunge",
        },
    ];
    for case in cases {
        let record = mill(case.presets.clone());
        assert_eq!(record.refused(), case.refusal, "{:?}", case.presets);
        if let Some(refusal) = record.refused() {
            assert_eq!(refusal.phrase().key.text(), case.key, "the words of {refusal:?}");
        }
    }
}

#[test]
fn a_preset_of_the_family_of_the_stock_is_offered_before_one_for_any_and_none_of_another_family() {
    let any = CutterPreset { spindle: SpindleIntent::Fixed { rpm: 12_000.0 }, ..sound(PresetFor::Any) };
    let soft = sound(PresetFor::Family(MaterialFamily::Softwood));
    let families = [MaterialFamily::Softwood, MaterialFamily::Hardwood, MaterialFamily::Aluminium];
    for presets in [vec![any, soft], vec![soft, any], vec![soft], vec![any], Vec::new()] {
        let record = mill(presets.clone());
        let has = |preset: &CutterPreset| presets.contains(preset);
        for family in families.into_iter().map(Some).chain([None]) {
            let own = (family == Some(MaterialFamily::Softwood)).then_some(soft).filter(has);
            let expected = own.or_else(|| Some(any).filter(has));
            assert_eq!(record.preset_for(family).copied(), expected, "{family:?} of {presets:?}");
        }
    }
    let data = mill(Vec::new()).preset_cutting(&soft);
    assert_eq!(data.class, CutterClass::EndMill);
    assert_eq!(data.cutter, CutterMaterial::Carbide);
    assert_eq!(data.chip_load.len(), 1);
    assert!((data.chip_load[0].diameter - 6.0).abs() < 1e-9 && (data.chip_load[0].high - 0.06).abs() < 1e-9);
    assert_eq!(data.problem(), None, "the data of a sound preset do not read");
}
