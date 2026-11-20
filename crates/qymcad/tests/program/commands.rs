//! Every command of the registry can be reached on screen: whatever its workbench and its shelf, the search of the
//! commands (Ctrl+K) lists it under its own name when its name is typed, and a command of the workbench
//! worked in that stands on the bar of tools is there as a button named by it, or as a row of the menu of what the bar
//! has no room for.

use qymcad::harness::{CommandSeen, Harness, SeenNode};
use qymcad_phrase::{Key, Phrase, key};
use qymcad_tool::{SEARCH_ROWS, Shelf};

use crate::hand::{click_at, empty_home, frame, middle, press_key, start_on, type_text};

/// The words of the search field, as the search of the commands labels it.
fn search_label(harness: &Harness) -> String {
    harness.say(&Phrase::new(key!("commands-search")))
}

/// The search of the commands opened by its key, Ctrl+K, as the released program opened it, and its field.
fn search_field(harness: &mut Harness, label: &str) -> SeenNode {
    if let Some(field) = harness.seen().labelled(label).cloned() {
        return field;
    }
    let chord = |pressed| egui::Event::Key {
        key: egui::Key::K,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    frame(harness, vec![chord(true), chord(false)]);
    frame(harness, Vec::new());
    harness.seen().labelled(label).cloned().expect("Ctrl+K opens the search of the commands")
}

/// How many widgets named `name` are on screen.
fn shown(harness: &Harness, name: &str) -> usize {
    harness.seen().nodes.iter().filter(|node| node.label.as_deref() == Some(name)).count()
}

#[test]
fn every_command_of_the_registry_is_reached_on_screen() {
    let home = empty_home();
    let mut harness = Harness::start(start_on(&home)).expect("the program starts");
    let _settled = harness.settle(120);
    let commands: Vec<CommandSeen> = harness.commands();
    assert!(!commands.is_empty(), "the built-in workbenches register commands");
    let bench = harness.bench().expect("a workbench is worked in at start");
    let mut missed: Vec<String> = Vec::new();
    // A bar wider than the window puts what does not fit under its last button (three dots), as a menu: a command of
    // the bar is reached as a button of its own or as a row of that menu.
    let on_bar: Vec<&CommandSeen> =
        commands.iter().filter(|command| command.bench == bench && command.shelf == Shelf::Bar).collect();
    let mut beyond: Vec<&CommandSeen> =
        on_bar.into_iter().filter(|command| shown(&harness, &command.name) == 0).collect();
    // the button of the rest is named by its hint, for a reader of the screen
    let more_words = harness.say(&Phrase::new(key!("bar-more-hint")));
    if !beyond.is_empty()
        && let Some(more) = harness.seen().labelled(&more_words).cloned()
    {
        click_at(&mut harness, middle(&more));
        beyond.retain(|command| shown(&harness, &command.name) == 0);
        press_key(&mut harness, egui::Key::Escape, 1);
    }
    for command in beyond {
        missed.push(format!("{} on the bar", command.name));
    }
    let label = search_label(&harness);
    for command in &commands {
        let field = search_field(&mut harness, &label);
        // A command of the bar already has a button of its name: the search lists one more.
        let before = shown(&harness, &command.name);
        click_at(&mut harness, middle(&field));
        type_text(&mut harness, &command.name);
        if shown(&harness, &command.name) <= before {
            missed.push(format!("{} by the search", command.name));
        }
        press_key(&mut harness, egui::Key::Backspace, command.name.chars().count());
    }
    harness.quit();
    assert!(missed.is_empty(), "commands not reached on screen: {missed:?}");
}

/// A command of the workbench worked in, and how many widgets bore its name before a letter was typed.
struct Watched<'a> {
    command: &'a CommandSeen,
    before: usize,
}

/// A workbench and the catalogue key of its name: a row of the search of another workbench than the one worked in is
/// marked by that name.
struct BenchName {
    code: &'static str,
    word: Key,
}

/// How many marks of a workbench other than `worked_in` stand on screen.
fn other_marks(harness: &Harness, worked_in: &str) -> usize {
    let benches = [
        BenchName { code: "sketch", word: key!("wb-sketch") },
        BenchName { code: "part", word: key!("wb-part") },
        BenchName { code: "assembly", word: key!("wb-assembly") },
    ];
    benches
        .iter()
        .filter(|bench| bench.code != worked_in)
        .map(|bench| {
            let word = harness.say(&Phrase::new(bench.word));
            // A label's words are its value in the accessibility tree.
            harness.seen().nodes.iter().filter(|node| node.value.as_deref() == Some(word.as_str())).count()
        })
        .sum()
}

/// THE COMMANDS OF THE WORKBENCH WORKED IN COME FIRST, as the released search listed them (`command_search_hits`):
/// for every letter typed, while the commands of that workbench whose names hold it fit the list, every one of them is
/// listed, however many commands of other workbenches match before them; when they fill it, no row of another
/// workbench is listed. A name shared with a command of another workbench is not watched by its words: its row cannot
/// be told from the other's.
#[test]
fn the_search_lists_the_commands_of_the_workbench_worked_in_first() {
    let home = empty_home();
    let mut harness = Harness::start(start_on(&home)).expect("the program starts");
    let _settled = harness.settle(120);
    let commands: Vec<CommandSeen> = harness.commands();
    let bench = harness.bench().expect("a workbench is worked in at start");
    let label = search_label(&harness);
    let mut missed: Vec<String> = Vec::new();
    for letter in 'a'..='z' {
        let field = search_field(&mut harness, &label);
        let own: Vec<&CommandSeen> = commands
            .iter()
            .filter(|command| command.bench == bench && command.name.to_lowercase().contains(letter))
            .collect();
        if own.is_empty() {
            continue;
        }
        let watched: Vec<Watched<'_>> = own
            .iter()
            .filter(|command| !commands.iter().any(|other| other.bench != bench && other.name == command.name))
            .map(|command| Watched { command, before: shown(&harness, &command.name) })
            .collect();
        let marks_before = other_marks(&harness, bench.as_str());
        click_at(&mut harness, middle(&field));
        type_text(&mut harness, &letter.to_string());
        if own.len() >= SEARCH_ROWS {
            let marks = other_marks(&harness, bench.as_str());
            if marks > marks_before {
                missed.push(format!(
                    "{letter:?}: {} rows of another workbench among {} of its own",
                    marks - marks_before,
                    own.len()
                ));
            }
        } else {
            let unlisted: Vec<&str> = watched
                .iter()
                .filter(|seen| shown(&harness, &seen.command.name) <= seen.before)
                .map(|seen| seen.command.name.as_str())
                .collect();
            if !unlisted.is_empty() {
                missed.push(format!("{letter:?}: {unlisted:?} of the workbench's {} not listed", own.len()));
            }
        }
        press_key(&mut harness, egui::Key::Backspace, 1);
    }
    harness.quit();
    assert!(missed.is_empty(), "the workbench worked in is pushed out of the search: {missed:#?}");
}

/// A COMMAND FOUND BY ITS NAME STANDS ABOVE ONE FOUND BY ITS HINT, of whatever workbench: the released search found
/// names only. For every word of the hints of the workbench worked in that none of its names holds, every command
/// whose name holds the word is listed while they fit the list ("geometry" stands in a dozen hints of the Part and in
/// the name of the Sketch's construction geometry).
#[test]
fn a_command_found_by_its_name_stands_above_one_found_by_its_hint() {
    let home = empty_home();
    let mut harness = Harness::start(start_on(&home)).expect("the program starts");
    let _settled = harness.settle(120);
    let commands: Vec<CommandSeen> = harness.commands();
    let bench = harness.bench().expect("a workbench is worked in at start");
    let own_names: Vec<String> =
        commands.iter().filter(|command| command.bench == bench).map(|command| command.name.to_lowercase()).collect();
    let mut words: Vec<String> = commands
        .iter()
        .filter(|command| command.bench == bench)
        .flat_map(|command| {
            command.hint.to_lowercase().split(|c: char| !c.is_alphabetic()).map(str::to_owned).collect::<Vec<_>>()
        })
        .filter(|word| word.chars().count() >= 5 && !own_names.iter().any(|name| name.contains(word.as_str())))
        .collect();
    words.sort();
    words.dedup();
    let label = search_label(&harness);
    let mut missed: Vec<String> = Vec::new();
    for word in &words {
        let named: Vec<&CommandSeen> =
            commands.iter().filter(|command| command.name.to_lowercase().contains(word.as_str())).collect();
        if named.is_empty() || named.len() > SEARCH_ROWS {
            continue;
        }
        let field = search_field(&mut harness, &label);
        let watched: Vec<Watched<'_>> =
            named.iter().map(|command| Watched { command, before: shown(&harness, &command.name) }).collect();
        click_at(&mut harness, middle(&field));
        type_text(&mut harness, word);
        let unlisted: Vec<&str> = watched
            .iter()
            .filter(|seen| shown(&harness, &seen.command.name) <= seen.before)
            .map(|seen| seen.command.name.as_str())
            .collect();
        if !unlisted.is_empty() {
            missed.push(format!("{word:?}: {unlisted:?} found by name not listed"));
        }
        press_key(&mut harness, egui::Key::Backspace, word.chars().count());
    }
    harness.quit();
    assert!(!words.is_empty(), "the hints of the workbench hold words its names do not");
    assert!(missed.is_empty(), "hints push names out of the search: {missed:#?}");
}

/// How many times the search is opened and let go by Esc in a run: the first opening and the ones after it.
const OPENINGS: usize = 3;

#[test]
fn every_opening_of_the_search_by_its_key_takes_the_keyboard_and_what_is_typed_lands_in_its_field() {
    let home = empty_home();
    let mut harness = Harness::start(start_on(&home)).expect("the program starts");
    let _settled = harness.settle(120);
    let label = search_label(&harness);
    let typed = harness.commands().first().map(|command| command.name.clone()).expect("a command to look for");
    let mut missed: Vec<String> = Vec::new();
    for opening in 0..OPENINGS {
        let field = search_field(&mut harness, &label);
        type_text(&mut harness, &typed);
        let now = harness.seen().labelled(&label).and_then(|node| node.value.clone());
        if now.as_deref() != Some(typed.as_str()) {
            missed.push(format!("opening {opening}: the field reads {now:?} after {typed:?} was typed ({field:?})"));
        }
        press_key(&mut harness, egui::Key::Escape, 1);
        // The search drawn in the frame of Esc goes with the next one.
        frame(&mut harness, Vec::new());
        if harness.seen().labelled(&label).is_some() {
            missed.push(format!("opening {opening}: Esc left the search open"));
        }
    }
    harness.quit();
    assert!(missed.is_empty(), "the search did not take the keyboard: {missed:#?}");
}
