//! THE BOX OF A DRESSING TOOL: the seldom switches of a tool folded in its box, so its bar keeps to what every use asks.
//! The one job owned here: the layout the dressing tools share.

use qymcad_phrase::key;
use qymcad_tool::SwitchKey;
use qymcad_tool::kit::builtin;

/// THE BOX OF A DRESSING TOOL WITH ITS SELDOM SWITCHES FOLDED: its fields at the top as the spec lays them, and the
/// switches `switches` in a section "More options" folded as the box opens, a row each - the bar over the view keeps to
/// what every use of the tool asks.
pub(in crate::dress) fn folded_options(switches: &[&SwitchKey]) -> qymcad_tool::BoxLayout {
    let row = |switch: &&SwitchKey| {
        qymcad_tool::BoxRow { caption: None, cells: Vec::new() }
            .option(qymcad_tool::BoxOption::Switch((*switch).clone()))
    };
    qymcad_tool::BoxLayout {
        sections: vec![qymcad_tool::BoxSection::titled(
            builtin(key!("box-more-options")),
            qymcad_tool::Opens::Folded,
            switches.iter().map(row).collect(),
        )],
        foot: Vec::new(),
    }
}
