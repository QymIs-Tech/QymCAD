//! The parameters window driven by hand, in real frames: opened from the bar of the path, a parameter added as the
//! released table added it - an empty row whose name and first value make the parameter in one step -, a formula
//! reading another and following it, a formula refused with the document left as it was, the search narrowing the
//! table, and the name of a constant refused under its field.

use qymcad_harness::{Driver, Fixture};
use qymcad_phrase::key;

use crate::{start, undo_steps};

/// The role the accessibility tree gives a field of text.
pub(crate) const TEXT_INPUT: &str = "TextInput";

/// The parameters of the document, by name and number.
fn params(driver: &Driver) -> Vec<String> {
    driver
        .harness()
        .read(|read| {
            let state = read.state();
            read.doc()
                .params()
                .iter()
                .map(|param| {
                    let number = state.evaluation.number(&qymcad_doc::ValueKey::Param(param.id)).ok();
                    format!("{}={number:?}", param.name.as_str())
                })
                .collect()
        })
        .expect("the program runs")
}

/// The field of text showing `text`, lowest on screen: the row added last.
fn field_showing(driver: &Driver, text: &str) -> Option<egui::Rect> {
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == TEXT_INPUT && node.value.as_deref() == Some(text))
        .filter_map(|node| node.bounds)
        .max_by(|a, b| a.top().total_cmp(&b.top()))
}

/// What a field shows and what is typed over it.
struct Typing<'t> {
    shown: &'t str,
    typed: &'t str,
}

/// Type into the field showing what it shows, and answer the parameters while it is typed, before Enter.
fn type_into(driver: &mut Driver, typing: &Typing<'_>) -> Vec<String> {
    let Typing { shown, typed } = *typing;
    let at = field_showing(driver, shown).unwrap_or_else(|| panic!("a field shows {shown:?}"));
    driver.click(at.center()).expect("the field takes the keyboard");
    driver.replace_text(typed).expect("typed");
    params(driver)
}

/// How far apart two fields stand and still count as one row of the table, points.
const SAME_ROW: f32 = 2.0;

/// The window of the parameters, on screen.
fn params_window(driver: &Driver) -> Option<egui::Rect> {
    let title = driver.say(key!("win-params"));
    driver.window(&title)
}

/// The fields of text standing in the window of the parameters.
fn window_fields(driver: &Driver) -> Vec<egui::Rect> {
    let Some(window) = params_window(driver) else { return Vec::new() };
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == TEXT_INPUT)
        .filter_map(|node| node.bounds)
        .filter(|rect| window.contains(rect.center()))
        .collect()
}

/// The search of the window: its topmost field, after the magnifying glass; its words are the hint inside it.
fn search_field(driver: &Driver) -> Option<egui::Rect> {
    window_fields(driver).into_iter().min_by(|a, b| a.top().total_cmp(&b.top()))
}

/// Which field of the new row is typed into first.
#[derive(Clone, Copy, Debug)]
enum First {
    /// The name, then the value.
    Name,
    /// The value, then the name.
    Value,
}

/// The name and the value typed into the row Add opens, and which goes first.
struct NewRow<'t> {
    name: &'t str,
    value: &'t str,
    first: First,
}

/// A field of the row Add opened and what is typed into it.
struct Entry<'t> {
    place: egui::Rect,
    text: &'t str,
}

/// The two fields of the new row in the order they are typed into.
struct Order<'t> {
    first: Entry<'t>,
    then: Entry<'t>,
}

/// The two empty fields of the row Add opened: the one row of the window holding two empty fields, its name field
/// left of its formula field.
struct DraftFields {
    name: egui::Rect,
    formula: egui::Rect,
}

/// The fields of the row Add opened.
fn draft_fields(driver: &Driver) -> Option<DraftFields> {
    let window = params_window(driver)?;
    let empty: Vec<egui::Rect> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == TEXT_INPUT && node.value.as_deref().is_none_or(str::is_empty))
        .filter_map(|node| node.bounds)
        .filter(|rect| window.contains(rect.center()))
        .collect();
    empty.iter().find_map(|one| {
        let mut row: Vec<egui::Rect> =
            empty.iter().copied().filter(|rect| (rect.center().y - one.center().y).abs() < SAME_ROW).collect();
        row.sort_by(|a, b| a.left().total_cmp(&b.left()));
        match row.as_slice() {
            [name, formula] => Some(DraftFields { name: *name, formula: *formula }),
            _ => None,
        }
    })
}

/// Add pressed and the new row filled in, in the order `row.first` says (the released row took either): nothing is
/// written until both are in, and then one step.
fn add_one(driver: &mut Driver, row: &NewRow<'_>, faults: &mut Vec<String>) {
    let before = params(driver);
    let steps_before = undo_steps(driver);
    driver.press(key!("win-add-param")).expect("Add a parameter");
    if params(driver) != before || undo_steps(driver) != steps_before {
        faults.push(format!("Add wrote {:?} before a name and a value were typed", params(driver)));
    }
    let Some(fields) = draft_fields(driver) else {
        faults.push("Add opened no empty row of a name and a value".to_owned());
        return;
    };
    let name = Entry { place: fields.name, text: row.name };
    let value = Entry { place: fields.formula, text: row.value };
    let order = match row.first {
        First::Name => Order { first: name, then: value },
        First::Value => Order { first: value, then: name },
    };
    type_entry(driver, &order.first);
    if undo_steps(driver) != steps_before || params(driver) != before {
        faults.push(format!("{:?} alone wrote {:?}", order.first.text, params(driver)));
    }
    type_entry(driver, &order.then);
    if undo_steps(driver) != steps_before + 1 {
        let steps = undo_steps(driver) - steps_before;
        faults.push(format!("{:?} then {:?}: {steps} steps", order.first.text, order.then.text));
    }
}

/// `entry.text` typed into its field and given by Enter.
fn type_entry(driver: &mut Driver, entry: &Entry<'_>) {
    driver.click(entry.place.center()).expect("the field takes the keyboard");
    driver.replace_text(entry.text).expect("typed");
    driver.enter().expect("Enter");
}

#[test]
fn the_parameters_window_names_values_and_follows_formulas_one_step_a_commit() {
    let mut driver = start("params-window");
    Fixture::FirstPart.build(&mut driver).expect("a new part is made");
    let mut faults: Vec<String> = Vec::new();
    driver.press(key!("wb-params")).expect("the bar of the path holds Parameters");
    if driver.widget(&driver.say(key!("win-add-param"))).is_none() {
        faults.push("the window of the parameters did not open".to_owned());
    }
    // Add opens an empty row and writes nothing; its name and its first value typed in make the parameter in one step,
    // and one Ctrl+Z takes it away whole, as the released table did. Reported behaviour: one Ctrl+Z after adding
    // "w = 40" left "w" with no value.
    let before = undo_steps(&driver);
    add_one(&mut driver, &NewRow { name: "width", value: "60", first: First::Name }, &mut faults);
    if params(&driver) != ["width=Some(60.0)"] || undo_steps(&driver) != before + 1 {
        faults.push(format!("width = 60: {:?} after {} steps", params(&driver), undo_steps(&driver) - before));
    }
    driver.undo().expect("Ctrl+Z");
    if !params(&driver).is_empty() {
        faults.push(format!("one Ctrl+Z left {:?}", params(&driver)));
    }
    driver.redo().expect("Ctrl+Y");
    // A second parameter reading the first, its value typed before its name.
    add_one(&mut driver, &NewRow { name: "height", value: "width/2", first: First::Value }, &mut faults);
    if params(&driver) != ["width=Some(60.0)", "height=Some(30.0)"] {
        faults.push(format!("a formula reading another: {:?}", params(&driver)));
    }
    // a value the document cannot read leaves the row unwritten, "no value" in it and the reason under the table; the
    // trash drops the row, and the next Add opens empty
    let before = params(&driver);
    let steps_before = undo_steps(&driver);
    driver.press(key!("win-add-param")).expect("Add a parameter");
    if let Some(fields) = draft_fields(&driver) {
        type_entry(&mut driver, &Entry { place: fields.name, text: "depth" });
        driver.click(fields.formula.center()).expect("the field takes the keyboard");
        driver.replace_text("nobody*2").expect("typed");
        let none = driver.say(key!("par-no-value"));
        if driver.widgets(&none).is_empty() {
            faults.push("a value that does not read shows no \"no value\"".to_owned());
        }
        driver.escape().expect("Esc gives the text back");
        let trash = egui_phosphor::regular::TRASH;
        let window = params_window(&driver).expect("the window of the parameters");
        let dropped = driver
            .widgets(trash)
            .into_iter()
            .filter_map(|node| node.bounds)
            .filter(|rect| {
                window.contains(rect.center()) && (rect.center().y - fields.name.center().y).abs() < SAME_ROW
            })
            .map(|rect| rect.center())
            .next();
        match dropped {
            Some(at) => driver.click(at).expect("the trash of the new row"),
            None => faults.push("the new row has no trash".to_owned()),
        }
        if params(&driver) != before || undo_steps(&driver) != steps_before {
            faults.push(format!("the dropped row wrote {:?}", params(&driver)));
        }
        driver.press(key!("win-add-param")).expect("Add a parameter");
        if draft_fields(&driver).is_none() {
            faults.push("the next Add after a dropped row opened no empty row".to_owned());
        }
    } else {
        faults.push("Add opened no empty row of a name and a value".to_owned());
    }
    if driver.widget(&driver.say(key!("par-value"))).is_none() {
        faults.push("the table has no heading Value".to_owned());
    }
    // A formula reading a name nobody holds: refused with its reason, the document as it was.
    let values_before = params(&driver);
    let steps_before = undo_steps(&driver);
    let _typing = type_into(&mut driver, &Typing { shown: "width/2", typed: "nobody*2" });
    driver.enter().expect("Enter");
    if params(&driver) != values_before || undo_steps(&driver) != steps_before {
        faults.push(format!("a formula reading nobody was written: {:?}", params(&driver)));
    }
    driver.escape().expect("Esc gives the text back");
    // The width changed: the height follows.
    let _typing = type_into(&mut driver, &Typing { shown: "60", typed: "80" });
    driver.enter().expect("Enter");
    if params(&driver) != ["width=Some(80.0)", "height=Some(40.0)"] {
        faults.push(format!("the height did not follow the width: {:?}", params(&driver)));
    }
    // The search narrows the table to the rows found.
    // the search is the topmost field of the window, after the magnifying glass; its words are the hint inside it
    if let Some(field) = search_field(&driver) {
        driver.click(field.center()).expect("the search takes the keyboard");
        driver.replace_text("heig").expect("typed");
        if field_showing(&driver, "width").is_some() || field_showing(&driver, "height").is_none() {
            faults.push("the search did not narrow the table to height".to_owned());
        }
        driver.replace_text("").expect("the search emptied");
    } else {
        faults.push("the window has no search".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "the parameters window: {faults:#?}");
}

/// THE NAME OF A CONSTANT IS REFUSED UNDER ITS FIELD: a new row named `e`, the constant of the expressions, and Enter,
/// says under the field of the name that `e` is a constant, writes no parameter and makes no step.
#[test]
fn the_name_of_a_constant_is_refused_under_its_field() {
    let mut driver = start("params-constant-name");
    Fixture::FirstPart.build(&mut driver).expect("a new part is made");
    driver.press(key!("wb-params")).expect("the bar of the path holds Parameters");
    let steps = undo_steps(&driver);
    driver.press(key!("win-add-param")).expect("Add a parameter");
    let fields = draft_fields(&driver).expect("Add opens an empty row of a name and a value");
    type_entry(&mut driver, &Entry { place: fields.name, text: "e" });
    driver.settle().expect("the program comes to rest");
    let said = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("par-name-constant")).with("name", qymcad_phrase::Arg::Text("e".to_owned())),
    );
    let under = driver.widget(&said).and_then(|node| node.bounds);
    let written = params(&driver);
    let after = undo_steps(&driver);
    driver.quit();
    assert!(written.is_empty() && after == steps, "the name e was written: {written:?}, {} steps", after - steps);
    assert!(
        under.is_some_and(|words| words.top() >= fields.name.top()),
        "the name e is not refused under its field: {said:?} at {under:?}"
    );
}
