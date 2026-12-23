//! THE FEEDS AND THE SPEED OF AN OPERATION BY THE MATERIAL OF ITS SETUP: for every kind of operation and every mark of
//! who gave each rate, a rate typed stays and one offered is the one door's number; a material with no data, or a
//! machine of no known speed, is said and leaves what it cannot work out; a change of the material or of the cutter
//! works the offered ones out again, of the operations over it alone, in the same step.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{SetUp, of_every_kind, set_up};
use qymcad_cam::{
    Applied, CamOp, CamSection, CamTool, CutRatesBy, DrillRatesBy, GivenBy, KitAsk, LibraryRecord, Made, OpRates,
    OperationDraft, OperationId, OperationKind, RatesAsk, RecordOp, SetupChangeAsk, SetupId, StockMaterial, SurfaceWay,
    ToolChangeAsk, apply, offered_rates, read_section,
};
use qymcad_home::ResourceId;
use qymcad_toolpath::{
    ChipLoadPoint, CutterClass, CutterMaterial, CutterPreset, CuttingRefusal, CuttingRemark, MachineLimits,
    MaterialCutting, MaterialFamily, MaterialRecord, PresetChip, PresetFor, RecordName, SpindleIntent, SpindleLimits,
    ToolRecord,
};

/// The machine every step here is held by: a spindle of 8000 to 24 000 turns, feeds wide enough to hold nothing.
fn limits() -> MachineLimits {
    MachineLimits { spindle: SpindleLimits::Range { min: 1000.0, max: 24_000.0 }, ..MachineLimits::UNKNOWN }
}

/// A material asking `spindle` of an end mill and of a drill, `chip` mm at any diameter.
fn material(spindle: SpindleIntent, chip: f64) -> MaterialRecord {
    let data = |class, cutter| MaterialCutting {
        class,
        cutter,
        spindle,
        chip_load: vec![ChipLoadPoint { diameter: 1.0, low: chip, high: chip }],
        plunge_share: 0.5,
        source: "the check".to_owned(),
    };
    MaterialRecord {
        name: RecordName::Typed(format!("chip {chip}")),
        family: MaterialFamily::Softwood,
        also: Vec::new(),
        cutting: vec![
            data(CutterClass::EndMill, CutterMaterial::Carbide),
            data(CutterClass::Ball, CutterMaterial::Carbide),
            data(CutterClass::Drill, CutterMaterial::Hss),
            data(CutterClass::Cone, CutterMaterial::Carbide),
        ],
    }
}

/// A material asking 60 % of the highest speed, the chip `chip`.
fn wood(chip: f64) -> MaterialRecord {
    material(SpindleIntent::ShareOfMax { share: 0.6 }, chip)
}

/// The rates of an operation, a drilling's feed down read as the feed along too.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rates {
    cut: f64,
    plunge: f64,
    spindle: f64,
}

fn of_cut(rates: OpRates) -> Rates {
    Rates { cut: rates.cut, plunge: rates.plunge, spindle: rates.spindle }
}

fn rates(kind: &OperationKind) -> Rates {
    match kind {
        OperationKind::Contour(record) => of_cut(record.rates),
        OperationKind::Pocket(record) => of_cut(record.rates),
        OperationKind::Flats(record) => of_cut(record.rates),
        OperationKind::Face(record) => of_cut(record.rates),
        OperationKind::Slot(record) => of_cut(record.rates),
        OperationKind::Engrave(record) | OperationKind::VCarve(record) => of_cut(record.rates),
        OperationKind::Chamfer(record) => of_cut(record.rates),
        OperationKind::Bore(record) => of_cut(record.rates),
        OperationKind::Thread(record) => of_cut(record.rates),
        OperationKind::Surface(record) => of_cut(record.rates),
        OperationKind::Drill(record) => {
            Rates { cut: record.rates.feed, plunge: record.rates.feed, spindle: record.rates.spindle }
        }
    }
}

/// The share of its cutter a fresh cut over a surface steps aside by `way`: rows as near as a ridge of 0.01 mm of a
/// ball of 6 mm lie `2 sqrt(2 * 3 * 0.01 - 0.01^2)` = 0.4895 mm apart.
fn aside(way: &SurfaceWay) -> f64 {
    match way {
        SurfaceWay::Rough(_) => 0.4,
        SurfaceWay::Parallel(_) => 2.0 * 0.0599_f64.sqrt() / 6.0,
        SurfaceWay::Pencil(_) => 0.1,
        SurfaceWay::Waterline(_) | SurfaceWay::Project(_) => 1.0,
    }
}

/// `kind` with the marks `by`.
fn marked(kind: &OperationKind, by: CutRatesBy) -> OperationKind {
    let mut kind = kind.clone();
    match &mut kind {
        OperationKind::Contour(record) => record.rates.by = by,
        OperationKind::Pocket(record) => record.rates.by = by,
        OperationKind::Flats(record) => record.rates.by = by,
        OperationKind::Face(record) => record.rates.by = by,
        OperationKind::Slot(record) => record.rates.by = by,
        OperationKind::Engrave(record) | OperationKind::VCarve(record) => record.rates.by = by,
        OperationKind::Chamfer(record) => record.rates.by = by,
        OperationKind::Bore(record) => record.rates.by = by,
        OperationKind::Thread(record) => record.rates.by = by,
        OperationKind::Surface(record) => record.rates.by = by,
        OperationKind::Drill(record) => record.rates.by = DrillRatesBy { feed: by.cut, spindle: by.spindle },
    }
    kind
}

/// Every way three rates are marked.
fn every_mark() -> Vec<CutRatesBy> {
    let by = [GivenBy::Typed, GivenBy::Offered];
    let mut all = Vec::new();
    for cut in by {
        for plunge in by {
            for spindle in by {
                all.push(CutRatesBy { cut, plunge, spindle });
            }
        }
    }
    all
}

#[test]
fn a_rate_typed_stays_and_one_offered_is_worked_out_for_every_kind_of_operation() {
    let SetUp { parts, setups, .. } = set_up(1);
    let limits = limits();
    for (chip, share) in [0.02, 0.05].into_iter().zip([0.5, 1.0]) {
        let material = material(SpindleIntent::ShareOfMax { share }, chip);
        for draft in of_every_kind(parts[0], setups[0]) {
            // a drill feeds by the turn; every other cutter by its own teeth
            let teeth = f64::from(draft.tool.record.shape.flutes());
            let flutes = if matches!(draft.kind, OperationKind::Drill(_)) { 1.0 } else { teeth };
            let was = rates(&draft.kind);
            for by in every_mark() {
                let kind = marked(&draft.kind, by);
                let cutter = &draft.tool.record;
                let out = offered_rates(RatesAsk { kind: &kind, cutter, material: Some(&material), limits: &limits });
                let now = rates(&out.kind);
                let what = format!("{by:?} of {:?}", draft.kind);
                assert_eq!(out.refusal, None, "{what}");
                let spindle = if by.spindle == GivenBy::Offered { share * 24_000.0 } else { was.spindle };
                assert!((now.spindle - spindle).abs() < 1e-9, "{what}: {now:?}");
                // a cut narrower than half the cutter thins the chip: 1 / (2 sqrt(s (1 - s))) at a share s of it - a
                // pocket and flat areas stepping over 0.4 of it, a thread mill taking its pitch
                let share = if matches!(draft.kind, OperationKind::Pocket(_) | OperationKind::Flats(_)) {
                    0.4
                } else if let OperationKind::Thread(record) = &draft.kind {
                    record.thread.pitch.mm / draft.tool.diameter().mm
                } else if let OperationKind::Surface(record) = &draft.kind {
                    aside(&record.way)
                } else {
                    1.0
                };
                let thinned = if share < 0.5 { 1.0 / (2.0 * (share * (1.0 - share)).sqrt()) } else { 1.0 };
                let feed = spindle * flutes * chip * thinned;
                let cut = if by.cut == GivenBy::Offered { feed } else { was.cut };
                assert!((now.cut - cut).abs() < 1.0, "{what}: the feed {} is not {cut}", now.cut);
                if !matches!(draft.kind, OperationKind::Drill(_)) {
                    let plunge = if by.plunge == GivenBy::Offered { feed * 0.5 } else { was.plunge };
                    assert!((now.plunge - plunge).abs() < 1.0, "{what}: the plunge {} is not {plunge}", now.plunge);
                }
                // asked again over its own answer it answers the same
                let again =
                    offered_rates(RatesAsk { kind: &out.kind, cutter, material: Some(&material), limits: &limits });
                assert_eq!(again.kind, out.kind, "{what}: worked out twice");
            }
        }
    }
}

#[test]
fn what_the_material_or_the_machine_does_not_tell_is_said_and_leaves_the_rates_it_would_give() {
    let SetUp { parts, setups, .. } = set_up(1);
    let unknown = MachineLimits::UNKNOWN;
    for draft in of_every_kind(parts[0], setups[0]) {
        let cutter = &draft.tool.record;
        let was = rates(&draft.kind);
        let wood = wood(0.07);
        let out = offered_rates(RatesAsk { kind: &draft.kind, cutter, material: Some(&wood), limits: &unknown });
        assert_eq!(out.refusal, Some(CuttingRefusal::NoSpindleMax), "{:?}", draft.kind);
        let now = rates(&out.kind);
        assert!((now.spindle - was.spindle).abs() < 1e-9, "the speed held is gone: {now:?}");
        assert!((now.cut - was.cut).abs() > 1.0, "the feed does not follow the speed held: {now:?}");

        let other = ToolRecord {
            made_of: match cutter.made_of {
                CutterMaterial::Hss => CutterMaterial::Carbide,
                CutterMaterial::Carbide => CutterMaterial::Hss,
            },
            ..cutter.clone()
        };
        let out =
            offered_rates(RatesAsk { kind: &draft.kind, cutter: &other, material: Some(&wood), limits: &limits() });
        assert!(matches!(out.refusal, Some(CuttingRefusal::NoCuttingData { .. })), "{:?}", out.refusal);
        assert_eq!(out.kind, draft.kind, "rates out of no data");
    }
}

/// The section `section` with `op` applied and the rates that follow it worked out, its bytes those of the section.
fn step(section: &CamSection, op: RecordOp) -> Applied {
    let applied = apply(section, &CamOp::Record(op)).expect("a step");
    let applied = applied.rated(section, &|_| limits()).expect("written");
    assert_eq!(read_section(&applied.change.main).expect("read back"), applied.section, "the bytes of another section");
    applied
}

/// The setup `id` of `section` asked with the material `record`.
fn with_material(section: &CamSection, id: SetupId, record: Option<MaterialRecord>) -> RecordOp {
    let from = LibraryRecord { library: ResourceId::declared("my-materials"), key: "wood".to_owned() };
    let material = record.map(|record| StockMaterial { from, record });
    let setup = section.setup(id).expect("the setup").clone();
    RecordOp::ChangeSetup(Box::new(SetupChangeAsk { id, setup: qymcad_cam::Setup { material, ..setup } }))
}

/// The rates of the operation `id` of `section`.
fn held(section: &CamSection, id: OperationId) -> Rates {
    rates(&section.operation(id).expect("the operation").kind)
}

#[test]
fn a_material_changed_works_out_again_what_is_offered_of_its_setup_alone_and_a_cutter_changed_of_its_operations() {
    let SetUp { mut section, parts, setups } = set_up(2);
    let mut ids = Vec::new();
    for at in 0..2 {
        for draft in of_every_kind(parts[at], setups[at]) {
            for by in [CutRatesBy::OFFERED, CutRatesBy { cut: GivenBy::Typed, ..CutRatesBy::OFFERED }] {
                let draft = OperationDraft { kind: marked(&draft.kind, by), ..draft.clone() };
                let applied = step(&section, RecordOp::AddOperation(Box::new(draft)));
                let Made::Operation(id) = applied.made else { panic!("an operation made") };
                ids.push(id);
                section = applied.section;
            }
        }
    }
    let per_setup = ids.len() / 2;
    let before = section.clone();
    let first = step(&section, with_material(&section, setups[0], Some(wood(0.05)))).section;
    for (place, id) in ids.iter().enumerate() {
        let was = held(&before, *id);
        let now = held(&first, *id);
        let typed_feed = place % 2 == 1;
        if place >= per_setup {
            assert_eq!(was, now, "an operation of the other setup changed");
            continue;
        }
        assert!((now.spindle - 14_400.0).abs() < 1e-9, "{place}: 60 % of 24 000: {now:?}");
        assert_eq!((now.cut - was.cut).abs() < 1e-9, typed_feed, "{place}: {was:?} -> {now:?}");
    }
    // a chip twice as thick is fed twice as fast, the speed the same
    let second = step(&first, with_material(&first, setups[0], Some(wood(0.1)))).section;
    let fed = held(&second, ids[0]).cut / held(&first, ids[0]).cut;
    assert!((fed - 2.0).abs() < 0.01, "fed {fed} times as fast");
    // the first material back gives the first rates back, and none leaves them standing
    let back = step(&second, with_material(&second, setups[0], Some(wood(0.05)))).section;
    let none = step(&back, with_material(&back, setups[0], None)).section;
    for id in &ids {
        assert_eq!(held(&back, *id), held(&first, *id), "the same material gives other rates");
        assert_eq!(held(&none, *id), held(&back, *id), "no material took the rates away");
    }

    // the cutter of the contours of three flutes in place of two: the operations that cut with it in the first setup
    let tool = first.operation(ids[0]).expect("the contour").tool;
    let held_tool = first.tool(tool).expect("its tool").clone();
    let mut record = held_tool.record.clone();
    let qymcad_toolpath::CutterShape::FlatEnd(size) = &mut record.shape else { panic!("a flat end mill") };
    size.flutes = 3;
    let changed = CamTool { record, ..held_tool };
    let again = step(&first, RecordOp::ChangeTool(Box::new(ToolChangeAsk { id: tool, tool: changed }))).section;
    let fed = held(&again, ids[0]).cut / held(&first, ids[0]).cut;
    assert!((fed - 1.5).abs() < 0.01, "three flutes are fed {fed} times as fast as two");
    let typed = ids[1];
    assert!((held(&again, typed).cut - held(&first, typed).cut).abs() < 1e-9, "the feed typed changed");

    // a machine half as fast chosen for the project: every offered rate of a setup of a material by its spindle
    let chosen = CamOp::Record(RecordOp::ChooseKit(KitAsk::Machine(common::kit_of(1))));
    let slow = MachineLimits { spindle: SpindleLimits::Range { min: 1000.0, max: 12_000.0 }, ..limits() };
    let slower = apply(&first, &chosen).expect("chosen").rated(&first, &|_| slow.clone()).expect("written").section;
    let (was, now) = (held(&first, ids[0]), held(&slower, ids[0]));
    assert!((now.spindle / was.spindle - 0.5).abs() < 1e-9, "the machine chosen changed no speed: {now:?}");
    assert!((now.cut / was.cut - 0.5).abs() < 0.01, "the feed does not follow the speed: {was:?} -> {now:?}");
    assert!((held(&slower, typed).cut - held(&first, typed).cut).abs() < 1e-9, "the feed typed changed");
    let other = ids[per_setup];
    assert_eq!(held(&slower, other), held(&first, other), "a setup of no material took rates");
}

#[test]
fn an_offered_rate_made_whole_never_passes_what_the_machine_feeds() {
    let SetUp { parts, setups, .. } = set_up(1);
    let limits = MachineLimits { feed_xy: Some(1270.5), feed_z: Some(333.7), ..limits() };
    let material = wood(0.07);
    for draft in of_every_kind(parts[0], setups[0]) {
        let ask =
            RatesAsk { kind: &draft.kind, cutter: &draft.tool.record, material: Some(&material), limits: &limits };
        let given = rates(&offered_rates(ask).kind);
        assert!(given.cut <= 1270.5 && given.plunge <= 333.7, "{given:?} of {:?}", draft.kind);
    }
}

/// A preset for `for_stock` asking `spindle`, the chip `chip`.
fn preset(for_stock: PresetFor, spindle: SpindleIntent, chip: f64) -> CutterPreset {
    CutterPreset { for_stock, spindle, chip: PresetChip { low: chip, high: chip }, plunge_share: 0.4 }
}

/// One stock a cutter's presets are asked for, and the preset that must give its rates.
struct PresetCase {
    /// The presets of the cutter.
    presets: Vec<CutterPreset>,
    /// The material of the setup.
    material: Option<MaterialRecord>,
    /// The preset that gives the rates; `None` where the material's table does, or nothing.
    expected: Option<CutterPreset>,
}

#[test]
fn a_preset_of_the_cutter_for_the_stock_comes_before_the_material_and_one_for_any_before_none() {
    let SetUp { parts, setups, .. } = set_up(1);
    let hard = preset(PresetFor::Family(MaterialFamily::Hardwood), SpindleIntent::Fixed { rpm: 10_000.0 }, 0.03);
    let any = preset(PresetFor::Any, SpindleIntent::Fixed { rpm: 12_000.0 }, 0.05);
    let oak = MaterialRecord { family: MaterialFamily::Hardwood, ..wood(0.07) };
    let cases = [
        PresetCase { presets: vec![hard, any], material: Some(oak.clone()), expected: Some(hard) },
        PresetCase { presets: vec![any, hard], material: Some(oak.clone()), expected: Some(hard) },
        PresetCase { presets: vec![hard, any], material: Some(wood(0.07)), expected: Some(any) },
        PresetCase { presets: vec![hard, any], material: None, expected: Some(any) },
        PresetCase { presets: vec![hard], material: Some(wood(0.07)), expected: None },
        PresetCase { presets: vec![hard], material: None, expected: None },
        PresetCase { presets: Vec::new(), material: Some(oak), expected: None },
        PresetCase { presets: Vec::new(), material: None, expected: None },
    ];
    for draft in of_every_kind(parts[0], setups[0]).into_iter().filter(|draft| draft.kind.offers_rates()) {
        for case in &cases {
            let cutter = ToolRecord { presets: case.presets.clone(), ..draft.tool.record.clone() };
            let ask =
                RatesAsk { kind: &draft.kind, cutter: &cutter, material: case.material.as_ref(), limits: &limits() };
            let out = offered_rates(ask);
            let told = out.remarks.contains(&CuttingRemark::FromPreset);
            // the rates a preset gives are those of a material holding its data alone: the one door's numbers
            let by_door = |data: Vec<MaterialCutting>| {
                let alone = MaterialRecord { cutting: data, ..wood(0.07) };
                let ask = RatesAsk {
                    kind: &draft.kind,
                    cutter: &draft.tool.record,
                    material: Some(&alone),
                    limits: &limits(),
                };
                rates(&offered_rates(ask).kind)
            };
            let expected = if let Some(preset) = case.expected {
                by_door(vec![cutter.preset_cutting(&preset)])
            } else if let Some(material) = &case.material {
                by_door(material.cutting.clone())
            } else {
                rates(&draft.kind)
            };
            let given = rates(&out.kind);
            let same = (given.cut - expected.cut).abs() < 1e-6
                && (given.plunge - expected.plunge).abs() < 1e-6
                && (given.spindle - expected.spindle).abs() < 1e-6;
            assert!(same, "{:?} with {:?}: {given:?}, not {expected:?}", draft.kind, case.presets);
            assert_eq!(told, case.expected.is_some(), "the preset taken is not said, or one not taken is");
        }
    }
}
