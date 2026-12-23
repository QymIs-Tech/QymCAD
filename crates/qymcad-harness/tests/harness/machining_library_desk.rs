//! THE DESK OF A LIBRARY ON EVERY TAB OF RECORDS, from the click: a click on a head of the table orders its rows by
//! that column and a second click the other way; a library begun is the person's own, named in its field and written
//! by Write, an empty name not taken; with all the libraries chosen the button that deletes one stands greyed and
//! says why; a library of the person's is deleted only after the question.

use qymcad_cam::{
    CamTool, ContourRecord, CurvesTaken, GeometryRule, OpTemplate, OperationKind, StepWords, TemplateOperation,
    TemplateStep,
};
use qymcad_harness::{Driver, Fixture};
use qymcad_home::{Resource, ResourceId, ResourceKind};
use qymcad_math::Length;
use qymcad_phrase::{Key, key};
use qymcad_tooling::{Library, LibraryEntry, MaterialLibrary, Shelvable, built_in_material_libraries};
use qymcad_toolpath::{
    CutterMaterial, CutterShape, FlatEndMillSize, Holder, HolderStep, MaterialFamily, MaterialRecord, RecordName,
    ToolRecord,
};

use crate::machining_library::{library_text, open, pressed, typed, window_shows};
use crate::switch_hints::{Hinted, unsaid};

/// The names of the three records of a library to order, as the name orders them.
const NAMES: [&str; 3] = ["Alpha", "Bravo", "Charlie"];

/// The order the three are given in by the column of a head, rising: Bravo, Charlie, Alpha.
const RISING: [&str; 3] = ["Bravo", "Charlie", "Alpha"];

/// The name of the library of the three.
const SORTED: &str = "Sorted";

/// A tab of records: its kind, the head its rows are ordered by, the text of a library of the three records named
/// [`NAMES`] whose values under that head rise as [`RISING`], and the name a library file gives.
struct Tab {
    words: Key,
    kind: ResourceKind,
    head: Key,
    three: fn() -> String,
    name_of: fn(&[u8]) -> Option<RecordName>,
}

/// The text of the library "Sorted" of `records`, named [`NAMES`] in their order, each under its name as its key.
fn library_of<R: Shelvable>(records: Vec<R>) -> String {
    let mut names = NAMES.iter();
    let entries = records.into_iter().map(|record| {
        let name = names.next().expect("a name for each of the three");
        LibraryEntry { key: name.to_lowercase(), record }
    });
    let id = ResourceId::new("sorted").expect("the id is a code");
    library_text(id, SORTED, entries.collect())
}

/// The name `name` as typed.
fn typed_name(name: &str) -> RecordName {
    RecordName::Typed(name.to_owned())
}

/// Cutters of 10, 3 and 6 mm.
fn cutters() -> String {
    let mill = |diameter: f64, name: &str| {
        let size = FlatEndMillSize { diameter: Length::mm(diameter), flutes: 2, flute_length: Length::mm(20.0) };
        ToolRecord { name: typed_name(name), ..ToolRecord::of(CutterShape::FlatEnd(size), CutterMaterial::Carbide) }
    };
    library_of(vec![mill(10.0, NAMES[0]), mill(3.0, NAMES[1]), mill(6.0, NAMES[2])])
}

/// Holders of 3, 1 and 2 steps.
fn holders() -> String {
    let step = HolderStep { height: Length::mm(10.0), bottom: Length::mm(20.0), top: Length::mm(20.0) };
    let holder = |steps: usize, name: &str| Holder { name: typed_name(name), steps: vec![step; steps] };
    library_of(vec![holder(3, NAMES[0]), holder(1, NAMES[1]), holder(2, NAMES[2])])
}

/// Materials of steel, acetal and hardwood: their families in words rise as acetal, hardwood, steel.
fn materials() -> String {
    let built_in = built_in_material_libraries();
    let first = MaterialLibrary::read(built_in[0].bytes.clone()).expect("the built-in materials read");
    let like = first.records()[0].record.clone();
    // no other names: a note after the words of a row takes the room the column of the family stands in
    let of = |family, name: &str| MaterialRecord { name: typed_name(name), family, also: Vec::new(), ..like.clone() };
    library_of(vec![
        of(MaterialFamily::Steel, NAMES[0]),
        of(MaterialFamily::Acetal, NAMES[1]),
        of(MaterialFamily::Hardwood, NAMES[2]),
    ])
}

/// Templates of 3, 1 and 2 steps: a contour, manual steps after it.
fn templates() -> String {
    let tool = CamTool::fresh_end_mill();
    let contour = TemplateStep::Operation(Box::new(TemplateOperation {
        name: None,
        kind: OperationKind::Contour(ContourRecord::of(vec![CurvesTaken::blank()], &tool)),
        tool,
        coolant: qymcad_toolpath::Coolant::Off,
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
        zero: qymcad_cam::OpZero::AsSetup,
        takes: GeometryRule::Picked,
    }));
    let by_hand = TemplateStep::Manual(StepWords::new("turn the clamp").expect("words"));
    let template = |steps: usize, name: &str| {
        let steps = std::iter::once(contour.clone()).chain(vec![by_hand.clone(); steps - 1]).collect();
        OpTemplate::new(typed_name(name), steps).expect("a template")
    };
    library_of(vec![template(3, NAMES[0]), template(1, NAMES[1]), template(2, NAMES[2])])
}

/// The name a library file of `R` gives.
fn name_of<R: Shelvable>(bytes: &[u8]) -> Option<RecordName> {
    Library::<R>::parse(bytes).ok().map(|library| library.name().clone())
}

/// Every tab of records.
const TABS: [Tab; 4] = [
    Tab {
        words: key!("cam-lib-cutters"),
        kind: ResourceKind::ToolLibrary,
        head: key!("cam-lib-head-diameter"),
        three: cutters,
        name_of: name_of::<ToolRecord>,
    },
    Tab {
        words: key!("cam-lib-holders"),
        kind: ResourceKind::HolderLibrary,
        head: key!("cam-lib-head-steps"),
        three: holders,
        name_of: name_of::<Holder>,
    },
    Tab {
        words: key!("cam-lib-materials"),
        kind: ResourceKind::MaterialLibrary,
        head: key!("cam-lib-head-family"),
        three: materials,
        name_of: name_of::<MaterialRecord>,
    },
    Tab {
        words: key!("cam-lib-templates"),
        kind: ResourceKind::OpTemplate,
        head: key!("cam-lib-head-template-steps"),
        three: templates,
        name_of: name_of::<OpTemplate>,
    },
];

/// The window over the block on its setup, nothing in hand.
fn window(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    driver
}

/// The three names in the order the table shows them, top first: each by its row, the leftmost of its words.
fn rows_order(driver: &Driver) -> Vec<String> {
    let row_top = |name: &str| leftmost(driver, name).map(|bounds| bounds.min.y);
    let mut placed: Vec<RowAt> =
        NAMES.iter().filter_map(|name| row_top(name).map(|top| RowAt { name: (*name).to_owned(), top })).collect();
    placed.sort_by(|one, other| one.top.total_cmp(&other.top));
    placed.into_iter().map(|row| row.name).collect()
}

/// The leftmost of the widgets that say `words`: the table stands left of the card.
fn leftmost(driver: &Driver, words: &str) -> Option<egui::Rect> {
    let found = driver.widgets(words).into_iter().filter_map(|node| node.bounds);
    found.min_by(|one, other| one.min.x.total_cmp(&other.min.x))
}

/// The head `head` of the table clicked: the leftmost of the words, as a field of the card on the right may be
/// captioned alike.
fn head_clicked(driver: &mut Driver, head: Key) {
    let words = driver.say(head);
    let at = leftmost(driver, &words).expect("the head of the table");
    driver.click(at.center()).expect("the head clicked");
    driver.settle().expect("the program comes to rest");
}

/// A row of the table and how high it stands.
struct RowAt {
    name: String,
    top: f32,
}

#[test]
fn on_every_tab_a_click_on_a_head_orders_the_rows_by_its_column_and_a_second_click_the_other_way() {
    let mut driver = window("machining-library-heads");
    let mut faults = Vec::new();
    for tab in &TABS {
        let file = crate::ResourceFile { kind: tab.kind, name: "sorted.ron", text: &(tab.three)() };
        crate::put_resource(driver.home(), &file);
        open(&mut driver, tab.words);
        if !crate::seen_after_a_look(&mut driver, |driver| window_shows(driver, SORTED)) {
            faults.push(format!("{:?}: the library put in is not listed", tab.words));
            crate::windows::close_libraries(&mut driver);
            continue;
        }
        driver.press_words(SORTED).expect("the library of the three picked");
        driver.settle().expect("the program comes to rest");
        head_clicked(&mut driver, tab.head);
        let rising = rows_order(&driver);
        head_clicked(&mut driver, tab.head);
        let falling = rows_order(&driver);
        let mut fallen = RISING.map(str::to_owned).to_vec();
        fallen.reverse();
        if rising != RISING {
            faults.push(format!("{:?}: one click orders {rising:?}", tab.words));
        }
        if falling != fallen {
            faults.push(format!("{:?}: the second click orders {falling:?}", tab.words));
        }
        crate::windows::close_libraries(&mut driver);
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn on_every_tab_a_library_begun_is_named_written_keeps_its_name_emptied_and_is_deleted_only_after_the_question() {
    let mut driver = window("machining-library-begun");
    let mut faults = Vec::new();
    for tab in &TABS {
        open(&mut driver, tab.words);
        pressed(&mut driver, key!("cam-lib-new"));
        let files = crate::resource_files(&driver, tab.kind);
        let Some(begun) = files.first().cloned() else {
            faults.push(format!("{:?}: no file begun", tab.words));
            crate::windows::close_libraries(&mut driver);
            continue;
        };
        typed(&mut driver, key!("cam-lib-field-library-name"), "Shop");
        let unwritten = (tab.name_of)(&crate::resource_bytes(&driver, tab.kind, &begun).unwrap_or_default());
        pressed(&mut driver, key!("cam-kit-save"));
        let named = (tab.name_of)(&crate::resource_bytes(&driver, tab.kind, &begun).unwrap_or_default());
        typed(&mut driver, key!("cam-lib-field-library-name"), "");
        pressed(&mut driver, key!("cam-kit-save"));
        let emptied = (tab.name_of)(&crate::resource_bytes(&driver, tab.kind, &begun).unwrap_or_default());
        let shop = Some(typed_name("Shop"));
        if unwritten == shop || named != shop {
            faults.push(format!("{:?}: named {unwritten:?} before Write, {named:?} after", tab.words));
        }
        if emptied != shop || !window_shows(&driver, "Shop") {
            faults.push(format!("{:?}: an empty name is taken: {emptied:?}", tab.words));
        }
        pressed(&mut driver, key!("cam-lib-all"));
        let greyed_why = Hinted { switch: key!("cam-lib-delete-library"), hint: key!("cam-lib-closed-no-library") };
        if let Some(fault) = unsaid(&mut driver, &greyed_why) {
            faults.push(format!("{:?}: greyed with all chosen, {fault}", tab.words));
        }
        driver.press(key!("cam-lib-delete-library")).expect("the greyed button pressed");
        driver.settle().expect("the program comes to rest");
        let greyed = crate::resource_files(&driver, tab.kind);
        driver.press_words("Shop").expect("the library begun picked");
        driver.settle().expect("the program comes to rest");
        pressed(&mut driver, key!("cam-lib-delete-library"));
        pressed(&mut driver, key!("confirm-no"));
        let kept = crate::resource_files(&driver, tab.kind);
        pressed(&mut driver, key!("cam-lib-delete-library"));
        pressed(&mut driver, key!("confirm-yes"));
        let left = crate::resource_files(&driver, tab.kind);
        let listed = window_shows(&driver, "Shop");
        if greyed != files || kept != files {
            faults.push(format!("{:?}: deleted greyed or after No: {greyed:?}, {kept:?}", tab.words));
        }
        if !left.is_empty() || listed {
            faults.push(format!("{:?}: Yes left {left:?}, listed {listed}", tab.words));
        }
        crate::windows::close_libraries(&mut driver);
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}
