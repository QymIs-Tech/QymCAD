//! The Machining registered beside a CAD workbench, against the help and the words the program ships, with its switch
//! at its default, off and on: switched off it is listed among the add-ons and registers nothing of its own, switched
//! on it registers its workbench and its panel; the CAD workbench beside it registers as it does alone every time.

use std::sync::Arc;

use qymcad_machining::MachiningBench;
use qymcad_settings::{AddOnStates, Switched};
use qymcad_sketch::SketchBench;
use qymcad_tool::{BuiltinHelp, Lit, Registry, Shelves, WordsOf, Workbench};

/// One state of the switch of the Machining and whether it stands on.
struct Case {
    set: Option<Switched>,
    on: Lit,
}

#[test]
fn an_add_on_switched_off_registers_nothing_of_its_own_and_its_switch_row_says_so() {
    let sketch: Arc<dyn Workbench> = Arc::new(SketchBench::new().expect("the Sketch's own data is sound"));
    let machining: Arc<dyn Workbench> = Arc::new(MachiningBench::new().expect("the Machining's own data is sound"));
    let help = qymcad_help::HelpIndex::embedded();
    let catalogue = qymcad_words::Catalogue::embedded();
    let articles = BuiltinHelp { help: &help };
    let holds = |key: &qymcad_phrase::Key| catalogue.holds_english(key);
    let words = WordsOf { holds: &holds };
    let shelves = Shelves { articles: &articles, words: &words };
    let code = machining.id().settings_code().clone();
    let cases = [
        Case { set: None, on: Lit::Off },
        Case { set: Some(Switched::Off), on: Lit::Off },
        Case { set: Some(Switched::On), on: Lit::On },
    ];
    let alone = match Registry::build(&[Arc::clone(&sketch)], &AddOnStates::default(), &shelves) {
        Ok(registry) => registry.commands().rows().count(),
        Err(errors) => panic!("the Sketch alone does not register: {errors:#?}"),
    };
    for case in cases {
        let switches =
            case.set.map_or_else(AddOnStates::default, |state| AddOnStates::default().with(code.clone(), state));
        let benches = [Arc::clone(&sketch), Arc::clone(&machining)];
        let registry = match Registry::build(&benches, &switches, &shelves) {
            Ok(registry) => registry,
            Err(errors) => panic!("{:?}: the workbenches do not register: {errors:#?}", case.set),
        };
        let row = registry.add_ons().iter().find(|row| row.id == machining.id()).expect("the switch row is listed");
        assert_eq!(row.lit, case.on, "{:?}: the row says the switch", case.set);
        let on = case.on == Lit::On;
        let its = |bench: &qymcad_tool::WorkbenchId| *bench == machining.id();
        assert_eq!(registry.benches().any(|bench| its(&bench.id())), on, "{:?}: the workbench", case.set);
        assert_eq!(registry.panels().iter().any(|panel| its(&panel.bench)), on, "{:?}: its panel", case.set);
        assert!(registry.benches().any(|bench| bench.id() == sketch.id()), "{:?}: the Sketch beside it", case.set);
        let sketch_rows = registry.commands().rows().filter(|row| row.id.bench == sketch.id()).count();
        assert_eq!(sketch_rows, alone, "{:?}: the Sketch registers as it does alone", case.set);
    }
}
