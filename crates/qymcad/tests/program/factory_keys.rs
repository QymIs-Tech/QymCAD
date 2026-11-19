//! THE FACTORY KEYS OF THE WORKBENCHES: within a workbench no two commands stand on one key, none stands on a key of
//! the general rows, and every key is one a binding can carry and every system lets reach the program.

use qymcad::harness::CommandSeen;
use qymcad_home::Platform;
use qymcad_settings::hotkeys::{Bindable, Binding, PlatformKeys, general_rows};

use crate::hand::{empty_home, start_on};

/// Everything wrong with the key of `command`, against the commands of its workbench before it and the general rows.
fn wrong_with(command: &CommandSeen, before: &[CommandSeen]) -> Vec<String> {
    let mut wrong = Vec::new();
    let key = &command.key;
    for other in before.iter().filter(|other| other.bench == command.bench) {
        if other.key.overlaps(key) {
            wrong.push(format!(
                "{} and {} both stand on {key}",
                other.command.command.as_str(),
                command.command.command.as_str()
            ));
        }
    }
    for general in general_rows() {
        if general.factory.overlaps(key) {
            wrong.push(format!("{} stands on {key}, the key of {}", command.command.command.as_str(), general.action));
        }
    }
    for chord in key.chords() {
        if chord.key.bindable() != Bindable::Free {
            wrong.push(format!("{} stands on {chord}, which no binding carries", command.command.command.as_str()));
        }
        for platform in Platform::ALL {
            if PlatformKeys::of(platform).refusal(chord).is_some() {
                wrong.push(format!(
                    "{} stands on {chord}, which {platform:?} keeps from the program",
                    command.command.command.as_str()
                ));
            }
        }
    }
    wrong
}

#[test]
fn the_factory_keys_of_every_workbench_never_collide_and_reach_the_program_on_every_system() {
    let home = empty_home();
    let harness = qymcad::harness::Harness::start(start_on(&home)).expect("the program starts");
    let commands = harness.commands();
    harness.quit();
    let keyed = commands.iter().filter(|command| command.key != Binding::Unbound).count();
    assert!(keyed > 0, "GUARD: the workbenches bind keys");
    let wrong: Vec<String> =
        commands.iter().enumerate().flat_map(|(at, command)| wrong_with(command, &commands[..at])).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
