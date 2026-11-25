//! WHAT THE TOOLS KEEP between their takes, read and forgotten for a check: the one job owned here.

use qymcad_tool::ToolId;

use super::Harness;

impl Harness {
    /// THE TOOLS THAT KEEP A CHOICE OF THEIR BAR OFF A FRESH TAKE'S: a tool keeps the choices it was put down with
    /// until its next take, and a tool whose kept choice of a group, or kept switch, differs from its default is named,
    /// in the order of the tools.
    #[must_use]
    pub fn kept_off_fresh(&self) -> Vec<ToolId> {
        let Some(program) = self.frontend.program() else { return Vec::new() };
        let tools = program.world.registry.tools();
        program
            .world
            .tool_settings
            .kept
            .values()
            .filter(|kept| {
                tools.get(&kept.tool).is_some_and(|held| {
                    let spec = held.spec();
                    let mode_off = spec.modes.iter().any(|group| {
                        kept.modes.iter().any(|set| set.group == group.key && set.choice != group.default)
                    });
                    let switch_off = spec.switches.iter().any(|switch| {
                        kept.switches.iter().any(|set| set.key == switch.key && set.is != switch.default)
                    });
                    mode_off || switch_off
                })
            })
            .map(|kept| kept.tool.clone())
            .collect()
    }

    /// EVERY CHOICE THE TOOLS KEPT FORGOTTEN, as on a fresh home: the next take of every tool stands on its fresh
    /// choices, modes, switches and kept values alike, and the switches of the path bar held while the program runs
    /// (the construction of the sketch) stand at their defaults. A check lays its fixture on tools as a fresh program
    /// has them; that a tool keeps its choices is checked by itself (a tool of the part keeps the choice of its bar).
    /// Reported behaviour: the construction a drawing tool's contract ticked stayed on for the next contract of the
    /// share, its fixture was drawn of construction lines, and a corner of two of them was refused as no corner.
    pub fn forget_kept(&mut self) {
        if let Some(program) = self.frontend.program_mut() {
            program.world.tool_settings.kept.clear();
            program.world.switches.clear();
        }
    }
}
