//! THE LIBRARIES OF CUTTERS, HOLDERS AND MATERIALS, from their bytes: the built-in ones read (thirty-six cutters, six
//! holders, twenty-two materials), every cutter rated in every material on every kind of machine or refused for no
//! data, every name of the catalogue they name said in English; and every way a file is no library refused by its own
//! cause, said in its own words.

use qymcad_home::{Resource, ResourceBytes, RonWrong};
use qymcad_math::Length;
use qymcad_phrase::{DisplayName, Said};
use qymcad_tooling::{
    HolderLibrary, LibraryEntry, LibraryProblem, MaterialLibrary, ToolLibrary, built_in_holder_libraries,
    built_in_material_libraries, built_in_tool_libraries, row_ron,
};
use qymcad_toolpath::{
    ChipLoadPoint, CutterClass, CutterMaterial, CutterPreset, CutterShape, CuttingAsk, CuttingRefusal, Engagement,
    Holder, HolderStep, InputRefusal, MachineFrame, MachineLimits, MaterialCutting, MaterialFamily, MaterialProblem,
    MaterialRecord, PresetChip, PresetFor, RecordName, SpindleIntent, SpindleLimits, ToolRecord, cutting_rates,
};

/// The built-in library of cutters, read.
fn tools() -> ToolLibrary {
    let built_in = built_in_tool_libraries();
    assert_eq!(built_in.len(), 1, "one built-in library of cutters");
    ToolLibrary::read(built_in[0].bytes.clone()).expect("the built-in cutters read")
}

/// The built-in library of holders, read.
fn holders() -> HolderLibrary {
    let built_in = built_in_holder_libraries();
    assert_eq!(built_in.len(), 1, "one built-in library of holders");
    HolderLibrary::read(built_in[0].bytes.clone()).expect("the built-in holders read")
}

/// The built-in library of materials, read.
fn materials() -> MaterialLibrary {
    let built_in = built_in_material_libraries();
    assert_eq!(built_in.len(), 1, "one built-in library of materials");
    MaterialLibrary::read(built_in[0].bytes.clone()).expect("the built-in materials read")
}

/// The machines a first work is cut on: none described, a small router slow at its fastest, a trimmer fast at its
/// slowest, a stiff router, a mill.
fn machines() -> Vec<MachineLimits> {
    let of = |min, max, feed, frame| MachineLimits {
        spindle: SpindleLimits::Range { min, max },
        feed_xy: Some(feed),
        feed_z: Some(feed / 2.0),
        frame,
    };
    vec![
        MachineLimits::UNKNOWN,
        of(1000.0, 10_000.0, 1500.0, MachineFrame::Desktop),
        of(10_000.0, 30_000.0, 4000.0, MachineFrame::Desktop),
        of(6000.0, 24_000.0, 10_000.0, MachineFrame::Rigid),
        of(100.0, 8000.0, 15_000.0, MachineFrame::Rigid),
    ]
}

/// A FIRST WORK HAS ITS RATES: every built-in cutter in every built-in material on every kind of machine is planned, or
/// refused because the material holds no data for the class of it - and every cutter is planned in a material at least.
#[test]
fn every_built_in_cutter_is_rated_in_every_material_on_every_machine_or_refused_for_no_data() {
    let tools = tools();
    let materials = materials();
    assert_eq!(tools.records().len(), 54, "the starting set of cutters");
    assert_eq!(materials.records().len(), 22, "the starting set of materials");
    for entry in tools.records() {
        let mut planned = 0;
        for material in materials.records() {
            for limits in &machines() {
                let diameter = entry.record.shape.diameter();
                let engagement = Engagement { step_down: Length::mm(diameter.mm / 2.0), step_over: diameter };
                let ask = CuttingAsk { cutter: &entry.record, material: &material.record.cutting, engagement, limits };
                let what = format!("{} in {} on {limits:?}", entry.key, material.key);
                match cutting_rates(ask) {
                    Ok(plan) => {
                        planned += 1;
                        let most = limits.feed_xy.unwrap_or(20_000.0);
                        assert!(plan.feed > 10.0 && plan.feed <= most, "{what}: {plan:?}");
                        assert!(plan.plunge > 0.0 && plan.plunge <= plan.feed, "{what}: {plan:?}");
                        // a tap goes down one pitch a turn, whatever its diameter; any other cutter takes a chip
                        // no thicker than a tenth of itself
                        if let CutterShape::Tap(tap) = entry.record.shape {
                            let turn = plan.feed / plan.spindle;
                            assert!((turn - tap.pitch.mm).abs() < 1e-9, "{what}: a turn of a tap: {plan:?}");
                            assert!((plan.chip_load - tap.pitch.mm).abs() < 1e-9, "{what}: a turn of a tap: {plan:?}");
                        } else {
                            let thick = diameter.mm * 0.1;
                            assert!(plan.chip_load <= thick, "{what}: a chip of a tenth of the cutter: {plan:?}");
                        }
                    }
                    Err(CuttingRefusal::TapPastFeed { pitch, most }) => {
                        let CutterShape::Tap(tap) = entry.record.shape else {
                            panic!("{what}: a tap refusal of no tap")
                        };
                        assert_eq!(pitch, tap.pitch, "{what}");
                        assert_eq!(limits.feed_z, Some(most), "{what}");
                    }
                    Err(why) => {
                        assert_eq!(why, CuttingRefusal::NoCuttingData { class: entry.record.class() }, "{what}");
                    }
                }
            }
        }
        assert!(planned > 0, "{} is rated in no material", entry.key);
    }
    // the common work of a router never stands without a number: wood, board and plastic by an end mill of any flow
    for tool in tools.records().iter().filter(|entry| matches!(entry.record.shape, CutterShape::FlatEnd(_))) {
        for material in ["softwood", "hardwood", "plywood", "mdf", "laminate", "soft-plastic", "acrylic", "pom", "foam"]
        {
            let held = materials.records().iter().find(|entry| entry.key == material).expect("a material");
            let engagement = Engagement { step_down: Length::mm(1.0), step_over: tool.record.shape.diameter() };
            let limits = MachineLimits::UNKNOWN;
            let ask = CuttingAsk { cutter: &tool.record, material: &held.record.cutting, engagement, limits: &limits };
            assert!(cutting_rates(ask).is_ok(), "{} in {material} has no rates", tool.key);
        }
    }
}

#[test]
fn every_name_the_built_in_libraries_give_is_said_by_the_catalogue_and_one_it_does_not_hold_as_written() {
    let tools = tools();
    let materials = materials();
    let mut by_catalogue = 0;
    let names = [tools.name(), materials.name()]
        .into_iter()
        .chain(tools.records().iter().map(|entry| &entry.record.name))
        .chain(materials.records().iter().map(|entry| &entry.record.name));
    for name in names {
        if matches!(name, RecordName::Catalogue(_)) {
            by_catalogue += 1;
        }
    }
    assert!(by_catalogue >= 25, "the libraries, a cutter and the materials by the catalogue: {by_catalogue}");
    // every one shown by its phrase of the catalogue, none by its key as text
    let shown = [tools.shown(), materials.shown()]
        .into_iter()
        .chain(tools.records().iter().map(LibraryEntry::shown))
        .chain(materials.records().iter().map(LibraryEntry::shown));
    for name in shown {
        assert!(matches!(name, DisplayName::Made(_)), "{name:?} is shown as text");
    }
    // a key of the catalogue the program does not hold is shown as written, a typed name as typed
    let entry = |name: RecordName| LibraryEntry {
        key: "k".to_owned(),
        record: ToolRecord { name, ..tools.records()[0].record.clone() },
    };
    assert_eq!(
        entry(RecordName::Catalogue("no-such-key".to_owned())).shown(),
        DisplayName::Given("no-such-key".to_owned())
    );
    assert_eq!(entry(RecordName::Typed("Mine".to_owned())).shown(), DisplayName::Given("Mine".to_owned()));
}

#[test]
fn every_cutter_of_the_built_in_library_is_written_in_degrees_and_read_back_as_it_was_its_presets_or_none() {
    let presets = vec![
        CutterPreset {
            for_stock: PresetFor::Any,
            spindle: SpindleIntent::Fixed { rpm: 16_000.0 },
            chip: PresetChip { low: 0.02, high: 0.08 },
            plunge_share: 0.3,
        },
        CutterPreset {
            for_stock: PresetFor::Family(MaterialFamily::Aluminium),
            spindle: SpindleIntent::Surface { metres_per_minute: 250.0 },
            chip: PresetChip { low: 0.01, high: 0.04 },
            plunge_share: 0.25,
        },
    ];
    for entry in tools().records() {
        let text = row_ron(&entry.record).expect("written");
        assert!(!text.contains("radians") && !text.contains("presets"), "{}: {text}", entry.key);
        let back: ToolRecord = ron::from_str(&text).expect("read back");
        assert_eq!(back, entry.record, "{}", entry.key);
        let own = ToolRecord { presets: presets.clone(), ..entry.record.clone() };
        let back: ToolRecord = ron::from_str(&row_ron(&own).expect("written")).expect("read back");
        assert_eq!(back, own, "{} with presets", entry.key);
    }
    let whole = tools().written().expect("written");
    assert!(whole.contains("degrees") && !whole.contains("radians"), "{whole}");
    assert_eq!(ToolLibrary::parse(whole.as_bytes()).expect("read back").records(), tools().records());
}

/// One way the data of a material do not read.
struct Unread {
    cutting: Vec<MaterialCutting>,
    problem: MaterialProblem,
    key: &'static str,
}

#[test]
fn every_way_the_data_of_a_material_do_not_read_is_refused_by_its_cause() {
    let good = MaterialCutting {
        class: CutterClass::EndMill,
        cutter: CutterMaterial::Carbide,
        spindle: SpindleIntent::ShareOfMax { share: 0.75 },
        chip_load: vec![
            ChipLoadPoint { diameter: 3.0, low: 0.1, high: 0.15 },
            ChipLoadPoint { diameter: 6.0, low: 0.28, high: 0.33 },
        ],
        plunge_share: 0.3,
        source: "a chart".to_owned(),
    };
    let with = |change: &dyn Fn(&mut MaterialCutting)| {
        let mut data = good.clone();
        change(&mut data);
        vec![data]
    };
    let end_mill = CutterClass::EndMill;
    let cases = [
        Unread { cutting: vec![], problem: MaterialProblem::NoCutting, key: "toolpath-material-no-cutting" },
        Unread {
            cutting: with(&|data| data.chip_load.reverse()),
            problem: MaterialProblem::Table { class: end_mill },
            key: "toolpath-material-table",
        },
        Unread {
            cutting: with(&|data| data.chip_load[0].high = 0.01),
            problem: MaterialProblem::Table { class: end_mill },
            key: "toolpath-material-table",
        },
        Unread {
            cutting: with(&|data| data.chip_load.clear()),
            problem: MaterialProblem::Table { class: end_mill },
            key: "toolpath-material-table",
        },
        Unread {
            cutting: with(&|data| data.spindle = SpindleIntent::ShareOfMax { share: 1.5 }),
            problem: MaterialProblem::Spindle { class: end_mill },
            key: "toolpath-material-spindle",
        },
        Unread {
            cutting: with(&|data| data.spindle = SpindleIntent::Surface { metres_per_minute: 0.0 }),
            problem: MaterialProblem::Spindle { class: end_mill },
            key: "toolpath-material-spindle",
        },
        Unread {
            cutting: with(&|data| data.plunge_share = 1.5),
            problem: MaterialProblem::Plunge { class: end_mill },
            key: "toolpath-material-plunge",
        },
        Unread {
            cutting: vec![good.clone(), good.clone()],
            problem: MaterialProblem::Twice { class: end_mill },
            key: "toolpath-material-twice",
        },
        Unread {
            cutting: with(&|data| data.source = " ".to_owned()),
            problem: MaterialProblem::NoSource { class: end_mill },
            key: "toolpath-material-no-source",
        },
    ];
    for case in cases {
        let record = MaterialRecord {
            name: RecordName::Described,
            family: MaterialFamily::Softwood,
            cutting: case.cutting,
            also: Vec::new(),
        };
        assert_eq!(record.problem(), Some(case.problem), "{:?}", case.problem);
        assert_eq!(case.problem.phrase().key.text(), case.key, "the words of {:?}", case.problem);
    }
    let sound = MaterialRecord {
        name: RecordName::Described,
        family: MaterialFamily::Softwood,
        cutting: vec![good],
        also: Vec::new(),
    };
    assert_eq!(sound.problem(), None, "sound data refused");
}

/// A file and the problem it is.
struct Bad {
    bytes: ResourceBytes,
    problem: LibraryProblem,
    key: &'static str,
}

/// A library of cutters as a file writes it: its format, its id and its cutters.
struct Written<'a> {
    format: u32,
    id: &'a str,
    tools: &'a str,
}

/// The bytes of the library `written`.
fn library(written: &Written<'_>) -> ResourceBytes {
    let Written { format, id, tools } = written;
    ResourceBytes::File(
        format!("ToolLibrary(format: {format}, id: \"{id}\", name: Described, tools: [{tools}])").into_bytes(),
    )
}

/// A flat end mill of the key `key` and `flutes`.
fn mill(key: &str, flutes: u32) -> String {
    format!(
        "(key: \"{key}\", tool: (name: Described, shape: FlatEnd((diameter: (mm: 6.0), flutes: {flutes}, \
         flute_length: (mm: 20.0))), made_of: Carbide))"
    )
}

#[test]
fn every_way_a_file_is_no_library_is_refused_by_its_cause_in_its_own_words() {
    let two = format!("{}, {}", mill("a", 2), mill("a", 2));
    let cases = [
        Bad {
            bytes: ResourceBytes::Folder(std::collections::BTreeMap::new()),
            problem: LibraryProblem::NotAFile,
            key: "tooling-not-a-file",
        },
        Bad { bytes: ResourceBytes::File(vec![0xFF, 0xFE]), problem: LibraryProblem::NotText, key: "tooling-not-text" },
        Bad {
            bytes: ResourceBytes::File(b"ToolLibrary(".to_vec()),
            problem: LibraryProblem::NotRon { line: 1, column: 12, wrong: RonWrong::Spelling },
            key: "tooling-not-ron",
        },
        Bad {
            bytes: library(&Written { format: 3, id: "x", tools: "" }),
            problem: LibraryProblem::Newer { format: 3 },
            key: "tooling-newer",
        },
        // a file of a newer format holding a kind of cutter this build does not know is said as newer
        Bad {
            bytes: library(&Written { format: 4, id: "x", tools: "(key: \"f\", tool: (shape: FaceMill(lead: 45.0)))" }),
            problem: LibraryProblem::Newer { format: 4 },
            key: "tooling-newer",
        },
        Bad {
            bytes: library(&Written { format: 1, id: " x", tools: "" }),
            problem: LibraryProblem::BadId,
            key: "tooling-bad-id",
        },
        Bad {
            bytes: library(&Written { format: 1, id: "x", tools: &mill("Big", 2) }),
            problem: LibraryProblem::BadKey { key: "Big".to_owned() },
            key: "tooling-bad-key",
        },
        Bad {
            bytes: library(&Written { format: 1, id: "x", tools: &two }),
            problem: LibraryProblem::KeyTwice { key: "a".to_owned() },
            key: "tooling-key-twice",
        },
        Bad {
            bytes: library(&Written { format: 1, id: "x", tools: &mill("none", 0) }),
            problem: LibraryProblem::Cutter { key: "none".to_owned(), refusal: InputRefusal::NoFlutes },
            key: "tooling-cutter-refused",
        },
        Bad {
            bytes: ResourceBytes::File(
                b"MaterialLibrary(format: 1, id: \"m\", name: Described, materials: [(key: \"w\", material: (name: \
                  Described, family: Softwood, cutting: []))])"
                    .to_vec(),
            ),
            problem: LibraryProblem::Material { key: "w".to_owned(), problem: MaterialProblem::NoCutting },
            key: "tooling-material-unread",
        },
    ];
    for case in cases {
        let got = match &case.bytes {
            ResourceBytes::File(bytes) if case.key == "tooling-material-unread" => MaterialLibrary::parse(bytes).err(),
            ResourceBytes::File(bytes) => ToolLibrary::parse(bytes).err(),
            ResourceBytes::Folder(_) => ToolLibrary::read(case.bytes.clone()).err().map(|_| LibraryProblem::NotAFile),
        };
        assert_eq!(got.as_ref(), Some(&case.problem), "{}", case.key);
        assert_eq!(case.problem.phrase().key.text(), case.key, "the words of {:?}", case.problem);
    }
    // a folder is refused by the engine in the words of the problem
    let folder = ToolLibrary::read(ResourceBytes::Folder(std::collections::BTreeMap::new())).err();
    assert_eq!(folder.map(|refusal| refusal.phrase), Some(LibraryProblem::NotAFile.phrase()), "a folder read");
    let big = vec![b' '; 5 * 1024 * 1024];
    let too_big = ToolLibrary::parse(&big).err();
    assert!(matches!(too_big, Some(LibraryProblem::TooBig { .. })), "a file past the limit is read: {too_big:?}");
    assert_eq!(too_big.map(|problem| problem.phrase().key.text().to_owned()).as_deref(), Some("tooling-too-big"));
}

/// What a library is changed by and written as is read back whole: the built-in ones, then one of the person's begun
/// empty, a record put, put again, named, taken out - the text read back equal after every step.
#[test]
fn a_library_changed_record_by_record_is_written_and_read_back_as_it_stands() {
    let back = |library: &ToolLibrary| {
        ToolLibrary::parse(library.written().expect("written").as_bytes()).expect("its own text reads")
    };
    let built_in = tools();
    assert_eq!(back(&built_in), built_in, "the built-in cutters");
    let materials = materials();
    let text = materials.written().expect("written");
    assert_eq!(MaterialLibrary::parse(text.as_bytes()).expect("its own text reads"), materials, "the materials");

    let id = qymcad_home::ResourceId::new("my-cutters").expect("an id");
    let mut own = ToolLibrary::new(id, RecordName::Typed("My \"cutters\"".to_owned()));
    assert_eq!(back(&own), own, "an empty one");
    for entry in built_in.records() {
        own = own.with(entry.clone()).expect("a cutter that reads");
        assert_eq!(back(&own), own, "{} put", entry.key);
    }
    assert_eq!(own.records(), built_in.records(), "in the order they were put");
    let first = &built_in.records()[0];
    let other = ToolRecord { made_of: CutterMaterial::Hss, ..first.record.clone() };
    let put = own.with(LibraryEntry { key: first.key.clone(), record: other.clone() }).expect("put again");
    assert_eq!(put.records().len(), own.records().len(), "a record put again is not another");
    assert_eq!(put.record(&first.key).map(|entry| &entry.record), Some(&other), "the record put again");
    let left = put.without(&first.key).named(RecordName::Typed("Left".to_owned()));
    assert_eq!(left.record(&first.key), None, "the record taken out");
    assert_eq!(back(&left), left, "named, a record less");
    // a change that makes a record none is refused, and the library it was asked of stands
    let mut none = first.record.clone();
    none.body.shank = Some(Length::mm(-1.0));
    let refused = own.with(LibraryEntry { key: first.key.clone(), record: none });
    assert!(matches!(refused, Err(LibraryProblem::Cutter { .. })), "{refused:?}");
    let bad_key = own.with(LibraryEntry { key: "Bad key".to_owned(), record: other });
    assert!(matches!(bad_key, Err(LibraryProblem::BadKey { .. })), "{bad_key:?}");
}

/// THE HOLDERS, from their bytes and back: the built-in ones read, each sound and named by the catalogue; a library of
/// the person's changed holder by holder reads back as it stands; a holder of no step or a step of no height is
/// refused by the law of a holder, in its words, and the library asked stands.
#[test]
fn a_library_of_holders_reads_its_holders_and_refuses_one_a_holder_could_not_be() {
    let built_in = holders();
    assert_eq!(built_in.records().len(), 6, "five nuts of ER collets and a chuck of BT30");
    for entry in built_in.records() {
        assert_eq!(entry.record.refused(), None, "{} is a holder", entry.key);
        assert!(matches!(entry.shown(), DisplayName::Made(_)), "{} is named by the catalogue", entry.key);
    }
    assert!(matches!(built_in.shown(), DisplayName::Made(_)), "the library is named by the catalogue");
    let back = |library: &HolderLibrary| {
        HolderLibrary::parse(library.written().expect("written").as_bytes()).expect("its own text reads")
    };
    assert_eq!(back(&built_in), built_in, "the built-in holders");
    let id = qymcad_home::ResourceId::new("my-holders").expect("an id");
    let mut own = HolderLibrary::new(id, RecordName::Typed("My holders".to_owned()));
    for entry in built_in.records() {
        own = own.with(entry.clone()).expect("a sound holder");
        assert_eq!(back(&own), own, "{} put", entry.key);
    }
    let first = &built_in.records()[0];
    let step = HolderStep { height: Length::mm(30.0), bottom: Length::mm(40.0), top: Length::mm(30.0) };
    let narrowing = Holder { steps: vec![step; 3], ..first.record.clone() };
    let put = own.with(LibraryEntry { key: first.key.clone(), record: narrowing.clone() }).expect("three cones");
    assert_eq!(back(&put).record(&first.key).map(|entry| &entry.record), Some(&narrowing), "read back");
    let refusals = [
        Holder { steps: Vec::new(), ..first.record.clone() },
        Holder { steps: vec![HolderStep { height: Length::mm(0.0), ..step }], ..first.record.clone() },
    ];
    for holder in refusals {
        let why = holder.refused().map(|refusal| refusal.phrase());
        let refused = own.with(LibraryEntry { key: first.key.clone(), record: holder.clone() });
        let said = refused.as_ref().err().map(|problem| problem.phrase().key.text().to_owned());
        assert_eq!(said.as_deref(), Some("tooling-record-refused"), "{holder:?}");
        let told = match &refused {
            Err(LibraryProblem::Record { key, why: told }) if *key == first.key => Some(told),
            Ok(_) | Err(_) => None,
        };
        assert_eq!(told, why.as_ref(), "{refused:?}");
    }
    assert_eq!(own.record(&first.key).map(|entry| &entry.record), Some(&first.record), "the library asked stands");
}
