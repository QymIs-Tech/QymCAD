//! Hidden fields and groups of modes shown before they are used: the one job owned here is the choices of the bar a
//! hidden field or group asks for, made as a person makes them.

use qymcad_tool::{FieldKey, ModeKey, SwitchIs};

use super::flow::Run;
use crate::check::StepKind;
use crate::error::DriverError;

impl Run<'_> {
    /// A FIELD HIDDEN NOW SHOWN as a person shows it before typing: the switches and the modes its condition names set
    /// through the bar ([`qymcad_tool::Condition::reveal`]), the switches standing now first - a group of modes of a second
    /// direction stands only once its switch is on; nothing for a field shown, or one no mode or switch shows.
    pub(super) fn reveal(&mut self, field: &FieldKey) -> Result<(), DriverError> {
        self.reveal_hidden(&Hidden::Field(field))
    }

    /// A GROUP OF MODES HIDDEN NOW SHOWN as a person shows it before choosing in it: as [`Run::reveal`] shows a field
    /// - the axis of a bar of stock stands once "Bar" is chosen.
    pub(super) fn reveal_group(&mut self, group: &ModeKey) -> Result<(), DriverError> {
        self.reveal_hidden(&Hidden::Group(group))
    }

    /// The modes and switches the condition of `hidden` names set, the switches standing now first.
    fn reveal_hidden(&mut self, hidden: &Hidden<'_>) -> Result<(), DriverError> {
        let reveal = self
            .driver
            .harness()
            .held(|tool| {
                let shown = match hidden {
                    Hidden::Field(field) => tool.spec.field(field).map(|spec| &spec.shown),
                    Hidden::Group(group) => tool.spec.mode(group).map(|spec| &spec.shown),
                };
                match shown {
                    Some(qymcad_tool::Shown::When(condition)) => condition.reveal(tool.state),
                    Some(qymcad_tool::Shown::Always | qymcad_tool::Shown::ByCommand) | None => None,
                }
            })
            .flatten();
        let Some(reveal) = reveal.filter(|r| !r.modes.is_empty() || !r.switches.is_empty()) else { return Ok(()) };
        // a switch only a mode shows (the limits of a freedom the kind of joint moves) is set after the modes
        let stands = |switch: &SwitchIs| {
            let now = self.driver.harness().held(|tool| {
                tool.spec.switches.iter().any(|spec| spec.key == switch.key && spec.shown.holds(tool.state))
            });
            now.unwrap_or(false)
        };
        let first: Vec<&SwitchIs> = reveal.switches.iter().filter(|switch| stands(switch)).collect();
        for switch in &first {
            self.switch(switch)?;
        }
        for mode in &reveal.modes {
            self.mode(mode)?;
        }
        for switch in reveal.switches.iter().filter(|switch| !first.contains(switch)) {
            self.switch(switch)?;
        }
        let settled = self.driver.settle();
        self.watched("a hidden field shown", StepKind::Edit, settled)
    }
}

/// What of the tool in hand is hidden now: a field or a group of modes.
enum Hidden<'a> {
    /// A field.
    Field(&'a FieldKey),
    /// A group of modes.
    Group(&'a ModeKey),
}
