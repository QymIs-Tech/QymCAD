//! The commands of the registry as a check reads them: their words, their places, and why one may not run now.

use qymcad_tool::{Binding, CommandId, CommandPlace, Runs, Shelf, WorkbenchId};

use super::{Harness, Phrase};

/// A COMMAND OF THE REGISTRY as a check reads it: its id, its words, where the registry places it.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandSeen {
    /// The command.
    pub command: CommandId,
    /// The workbench it belongs to.
    pub bench: WorkbenchId,
    /// Its name, in the language of the program.
    pub name: String,
    /// What it does in a sentence, in the language of the program: the hint of the tool it takes.
    pub hint: String,
    /// Whether it stands on its workbench's bar or is found by the search only.
    pub shelf: Shelf,
    /// The places of the window it is placed in besides.
    pub places: Vec<CommandPlace>,
    /// Its key.
    pub key: Binding,
    /// What it does: the tool it takes, the action of its workbench it runs, the button of a tool it presses.
    pub runs: Runs,
    /// Its icon.
    pub icon: qymcad_tool::IconRef,
    /// The article F1 opens on it.
    pub help: qymcad_tool::ArticleRef,
}

impl Harness {
    /// WHY THE COMMAND `command` MAY NOT RUN NOW, in the words its button says under the pointer; `None` for one that
    /// may.
    #[must_use]
    pub fn lacks(&self, command: &CommandId) -> Option<String> {
        let program = self.frontend.program()?;
        let holding = crate::program::tool::held_records(&program.hand.tools);
        let switches = program.world.path_switches();
        let lit = program.lit(command, &switches);
        let views = crate::program::tool::ViewsOf { holding: &holding, switches: &switches };
        program.lacks(command, &views, lit).map(|why| program.world.words.say(&why.phrase))
    }

    /// THE COMMANDS OF THE REGISTRY, with their words in the language of the program.
    #[must_use]
    pub fn commands(&self) -> Vec<CommandSeen> {
        let Some(program) = self.frontend.program() else { return Vec::new() };
        let world = &program.world;
        world
            .registry
            .commands()
            .rows()
            .map(|row| CommandSeen {
                command: row.id.clone(),
                bench: row.id.bench.clone(),
                name: world.words.say(&Phrase::of_key(row.name.clone())),
                hint: world.words.say(&Phrase::of_key(row.hint.clone())),
                shelf: row.shelf,
                places: row.places.clone(),
                key: row.key.clone(),
                runs: row.runs.clone(),
                icon: row.icon.clone(),
                help: row.help.clone(),
            })
            .collect()
    }
}
