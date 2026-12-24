//! The commands of the registry against what the window shows of them: every command opens an article the help holds,
//! in every language the program speaks, and every command shows an icon of its own - two commands that do different
//! things never look alike on the bar; and every tool of every workbench carries its contract.

use std::collections::BTreeMap;

use qymcad::harness::{CommandSeen, Harness};
use qymcad_pick::{PlaceKind, WantKind};
use qymcad_tool::{ArticleRef, IconRef, RowKind};
use qymcad_words::Catalogue;

use crate::hand::{empty_home, start_on};

/// The program started on a fresh home, and the home, kept while the program runs.
struct Started {
    harness: Harness,
    _home: crate::hand::CheckHome,
}

/// The program started on a fresh home taken to speak `language`.
fn started_in(language: &str) -> Started {
    let home = empty_home();
    let mut start = start_on(&home);
    language.clone_into(&mut start.locale);
    Started { harness: Harness::start(start).expect("the program starts"), _home: home }
}

#[test]
fn every_command_opens_an_article_the_help_holds_in_every_language() {
    let mut problems = Vec::new();
    for language in Catalogue::embedded().languages() {
        let Started { harness, _home } = started_in(language.code.as_str());
        for command in harness.commands() {
            match &command.help {
                ArticleRef::Builtin(id) => {
                    if harness.help_article(id).is_none() {
                        problems.push(format!(
                            "{}: {:?} opens {id:?}, which the help lacks",
                            language.code.as_str(),
                            command.command
                        ));
                    }
                }
                ArticleRef::Plugin(_) => {}
            }
        }
        harness.quit();
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn two_commands_that_do_different_things_never_show_the_same_icon() {
    let Started { harness, _home } = started_in("en");
    let mut by_icon: BTreeMap<String, Vec<CommandSeen>> = BTreeMap::new();
    for command in harness.commands() {
        let icon = match &command.icon {
            IconRef::Builtin(id) => format!("{id:?}"),
            IconRef::Plugin(icon) => format!("{icon:?}"),
            IconRef::Glyph(glyph) => format!("{glyph:?}"),
        };
        by_icon.entry(icon).or_default().push(command);
    }
    let shared: Vec<String> = by_icon
        .iter()
        .filter(|entry| entry.1.iter().any(|command| command.runs != entry.1[0].runs))
        .map(|entry| {
            let names: Vec<String> =
                entry.1.iter().map(|command| format!("{} ({:?})", command.name, command.command)).collect();
            format!("{}: {}", entry.0, names.join(", "))
        })
        .collect();
    assert!(shared.is_empty(), "icons shown by commands that do different things:\n{}", shared.join("\n"));
    harness.quit();
}

/// EVERY COMMAND HAS A NAME OF ITS OWN in every language: not empty, not a key of the catalogue, not its code, and no
/// two commands of one workbench read alike - a row of the search without a name of its own cannot be chosen among the
/// others. The ids repeat nowhere: a key, a setting of the bar and the search name a command by it.
#[test]
fn every_command_has_a_name_of_its_own_in_every_language_and_its_id_once() {
    let mut problems = Vec::new();
    for language in Catalogue::embedded().languages() {
        let Started { harness, _home } = started_in(language.code.as_str());
        let commands = harness.commands();
        let mut ids: Vec<String> = commands.iter().map(|command| format!("{:?}", command.command)).collect();
        ids.sort();
        let all = ids.len();
        ids.dedup();
        if ids.len() != all {
            problems.push(format!("{}: {} command ids repeat", language.code.as_str(), all - ids.len()));
        }
        let mut by_bench: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
        for command in &commands {
            let code = command.command.command.as_str();
            let name = command.name.trim();
            let bare = name.contains('-') && !name.contains(' ') && name.chars().all(|c| !c.is_uppercase());
            if name.is_empty() || name == code || bare {
                problems.push(format!("{}: {:?} is named {name:?}", language.code.as_str(), command.command));
            }
            by_bench
                .entry(format!("{:?}", command.bench))
                .or_default()
                .entry(name.to_lowercase())
                .or_default()
                .push(code.to_owned());
        }
        for (bench, names) in by_bench {
            for (name, codes) in names.into_iter().filter(|entry| entry.1.len() > 1) {
                problems.push(format!("{}: {bench} names {codes:?} alike: {name:?}", language.code.as_str()));
            }
        }
        harness.quit();
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_tool_of_every_workbench_carries_its_contract() {
    let Started { harness, _home } = started_in("en");
    let bare = harness.tools_without_contract();
    let tools = harness.commands().len();
    harness.quit();
    assert!(tools > 0, "GUARD: the program registered commands");
    assert!(bare.is_empty(), "tools without a contract: {bare:?}");
}

/// A PLANE ASKED FOR IS TAKEN FROM THE TREE TOO, by every tool: a slot that takes a plane of the view takes its row. A
/// slot that also takes a point of empty space wants the place under the pointer, which a row has not. Reported
/// behaviour: the split of a body let a click on the row "XY plane" pass in silence.
#[test]
fn every_tool_that_asks_for_a_plane_takes_its_row_of_the_tree() {
    let Started { harness, _home } = started_in("en");
    let specs: Vec<_> = harness.contracts().iter().filter_map(|contract| harness.spec(&contract.tool)).collect();
    harness.quit();
    let mut asked = 0;
    let mut deaf = Vec::new();
    for spec in &specs {
        for slot in &spec.slots {
            let place = slot.wants.takes(WantKind::Place(PlaceKind::Space));
            if place || !slot.wants.kinds.contains(&WantKind::Plane) {
                continue;
            }
            asked += 1;
            if !slot.rows.contains(&RowKind::Plane) {
                deaf.push(format!("{:?} of {:?}", slot.key, spec.id));
            }
        }
    }
    assert!(asked > 0, "GUARD: some tool asks for a plane");
    assert!(deaf.is_empty(), "a plane clicked in the tree is not taken by {deaf:#?}");
}
