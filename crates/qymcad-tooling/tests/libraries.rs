//! THE LIBRARIES OF CUTTERS AND MATERIALS, from their bytes: the built-in ones read (seventeen cutters, nine
//! materials), every end mill of them rated in every material on a router, every name of the catalogue they name said
//! in English; and every way a file is no library refused by its own cause, said in its own words.

use qymcad_home::{Resource, ResourceBytes};
use qymcad_phrase::{DisplayName, Said};
use qymcad_tooling::{
    LibraryProblem, MaterialLibrary, ToolEntry, ToolLibrary, built_in_material_libraries, built_in_tool_libraries,
};
use qymcad_toolpath::{
    ChipLoadPoint, CutterClass, CutterMaterial, CuttingAsk, Engagement, InputRefusal, MachineLimits, MaterialCutting,
    MaterialFamily, MaterialProblem, MaterialRecord, RecordName, SpindleIntent, SpindleLimits, ToolRecord,
    cutting_rates,
};

/// The built-in library of cutters, read.
fn tools() -> ToolLibrary {
    let built_in = built_in_tool_libraries();
    assert_eq!(built_in.len(), 1, "one built-in library of cutters");
    ToolLibrary::read(built_in[0].bytes.clone()).expect("the built-in cutters read")
}

/// The built-in library of materials, read.
fn materials() -> MaterialLibrary {
    let built_in = built_in_material_libraries();
    assert_eq!(built_in.len(), 1, "one built-in library of materials");
    MaterialLibrary::read(built_in[0].bytes.clone()).expect("the built-in materials read")
}

#[test]
fn the_built_in_libraries_read_and_every_end_mill_is_rated_in_every_material_on_a_router() {
    let tools = tools();
    let materials = materials();
    assert_eq!(tools.tools().len(), 17, "the starting set of cutters");
    assert_eq!(materials.materials().len(), 9, "the starting set of materials");
    let router = MachineLimits {
        spindle: SpindleLimits::Range { min: 8000.0, max: 24_000.0 },
        feed_xy: Some(10_000.0),
        feed_z: Some(3000.0),
    };
    let mills = tools.tools().iter().filter(|entry| entry.tool.shape.class() == CutterClass::EndMill);
    let mut rated = 0;
    for mill in mills {
        for material in materials.materials() {
            let diameter = mill.tool.shape.diameter();
            let engagement = Engagement { step_down: diameter, step_over: diameter };
            let ask = CuttingAsk {
                cutter: &mill.tool.shape,
                made_of: mill.tool.made_of,
                material: &material.material.cutting,
                engagement,
                limits: &router,
            };
            let plan = cutting_rates(ask).unwrap_or_else(|why| panic!("{} in {}: {why:?}", mill.key, material.key));
            assert!(plan.feed > 0.0 && plan.spindle <= 24_000.0, "{} in {}: {plan:?}", mill.key, material.key);
            rated += 1;
        }
    }
    assert_eq!(rated, 9 * 9, "nine end mills in nine materials");
}

#[test]
fn every_name_the_built_in_libraries_give_is_said_by_the_catalogue_and_one_it_does_not_hold_as_written() {
    let tools = tools();
    let materials = materials();
    let mut by_catalogue = 0;
    let names = [tools.name(), materials.name()]
        .into_iter()
        .chain(tools.tools().iter().map(|entry| &entry.tool.name))
        .chain(materials.materials().iter().map(|entry| &entry.material.name));
    for name in names {
        if matches!(name, RecordName::Catalogue(_)) {
            by_catalogue += 1;
        }
    }
    assert!(by_catalogue >= 13, "the libraries, three cutters and nine materials by the catalogue: {by_catalogue}");
    // every one shown by its phrase of the catalogue, none by its key as text
    let shown = [tools.shown(), materials.shown()]
        .into_iter()
        .chain(tools.tools().iter().map(ToolEntry::shown))
        .chain(materials.materials().iter().map(qymcad_tooling::MaterialEntry::shown));
    for name in shown {
        assert!(matches!(name, DisplayName::Made(_)), "{name:?} is shown as text");
    }
    // a key of the catalogue the program does not hold is shown as written, a typed name as typed
    let entry = |name: RecordName| ToolEntry {
        key: "k".to_owned(),
        tool: ToolRecord { name, ..tools.tools()[0].tool.clone() },
    };
    assert_eq!(
        entry(RecordName::Catalogue("no-such-key".to_owned())).shown(),
        DisplayName::Given("no-such-key".to_owned())
    );
    assert_eq!(entry(RecordName::Typed("Mine".to_owned())).shown(), DisplayName::Given("Mine".to_owned()));
}

#[test]
fn every_cutter_of_the_built_in_library_is_written_and_read_back_as_it_was() {
    for entry in tools().tools() {
        let text = ron::to_string(&entry.tool).expect("written");
        let back: ToolRecord = ron::from_str(&text).expect("read back");
        assert_eq!(back, entry.tool, "{}", entry.key);
    }
}

/// One way the data of a material do not read.
struct Unread {
    cutting: Vec<MaterialCutting>,
    sources: Vec<String>,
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
    };
    let with = |change: &dyn Fn(&mut MaterialCutting)| {
        let mut data = good.clone();
        change(&mut data);
        vec![data]
    };
    let source = vec!["a chart".to_owned()];
    let end_mill = CutterClass::EndMill;
    let cases = [
        Unread {
            cutting: vec![],
            sources: source.clone(),
            problem: MaterialProblem::NoCutting,
            key: "toolpath-material-no-cutting",
        },
        Unread {
            cutting: with(&|data| data.chip_load.reverse()),
            sources: source.clone(),
            problem: MaterialProblem::Table { class: end_mill },
            key: "toolpath-material-table",
        },
        Unread {
            cutting: with(&|data| data.chip_load[0].high = 0.01),
            sources: source.clone(),
            problem: MaterialProblem::Table { class: end_mill },
            key: "toolpath-material-table",
        },
        Unread {
            cutting: with(&|data| data.chip_load.clear()),
            sources: source.clone(),
            problem: MaterialProblem::Table { class: end_mill },
            key: "toolpath-material-table",
        },
        Unread {
            cutting: with(&|data| data.spindle = SpindleIntent::ShareOfMax { share: 1.5 }),
            sources: source.clone(),
            problem: MaterialProblem::Spindle { class: end_mill },
            key: "toolpath-material-spindle",
        },
        Unread {
            cutting: with(&|data| data.spindle = SpindleIntent::Surface { metres_per_minute: 0.0 }),
            sources: source.clone(),
            problem: MaterialProblem::Spindle { class: end_mill },
            key: "toolpath-material-spindle",
        },
        Unread {
            cutting: with(&|data| data.plunge_share = 1.5),
            sources: source.clone(),
            problem: MaterialProblem::Plunge { class: end_mill },
            key: "toolpath-material-plunge",
        },
        Unread {
            cutting: vec![good.clone(), good.clone()],
            sources: source.clone(),
            problem: MaterialProblem::Twice { class: end_mill },
            key: "toolpath-material-twice",
        },
        Unread {
            cutting: vec![good.clone()],
            sources: vec![],
            problem: MaterialProblem::NoSource,
            key: "toolpath-material-no-source",
        },
    ];
    for case in cases {
        let record = MaterialRecord {
            name: RecordName::Described,
            family: MaterialFamily::Softwood,
            cutting: case.cutting,
            sources: case.sources,
        };
        assert_eq!(record.problem(), Some(case.problem), "{:?}", case.problem);
        assert_eq!(case.problem.phrase().key.text(), case.key, "the words of {:?}", case.problem);
    }
    let sound = MaterialRecord {
        name: RecordName::Described,
        family: MaterialFamily::Softwood,
        cutting: vec![good],
        sources: source,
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
            problem: LibraryProblem::NotRon { line: 1, column: 12 },
            key: "tooling-not-ron",
        },
        Bad {
            bytes: library(&Written { format: 2, id: "x", tools: "" }),
            problem: LibraryProblem::Newer { format: 2 },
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
                  Described, family: Softwood, cutting: [], sources: [\"s\"]))])"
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
