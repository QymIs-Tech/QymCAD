//! THE KEYS OF THE TOOL IN HAND while no widget holds the keyboard: Enter applies through the gate, Esc steps back,
//! Tab and Shift+Tab take the keyboard into the fields of the box. A field holding the keyboard takes these keys
//! itself first (Esc gives the keyboard up, Enter commits and applies, Tab goes round the box), so a key is answered
//! once.

use egui::{Context, Key, Modifiers};
use qymcad_settings::hotkeys::Focus;
use qymcad_tool::{Keyboard, TabWay, ToolEvent, ToolView};

/// The keys of this frame for the tool in hand, read by the input phase of the frame before anything is drawn. With a
/// widget holding the keyboard (a field, the search) - `focus` - nothing is taken: the widget answers its keys.
#[must_use]
pub fn tool_keys(ctx: &Context, view: &ToolView<'_>, focus: Focus) -> Vec<ToolEvent> {
    if focus == Focus::Field {
        return Vec::new();
    }
    let mut events = Vec::new();
    // Esc with Shift, Ctrl or Alt held is Esc all the same, as it always was in a sketch. A field of the box the host
    // holds the keyboard in takes the first Esc (it gives the keyboard up) even before the toolkit gives the field its
    // focus (a field reached by Tab), so the host's word is read beside `focus`, which tells the fields of the panels.
    let in_field = matches!(view.keyboard, Keyboard::InField(_));
    if !in_field && ctx.input(|input| input.key_pressed(Key::Escape)) {
        events.push(ToolEvent::Esc);
    }
    // Ctrl+Enter belongs to the commands, not to the tool.
    if ctx.input(|input| input.key_pressed(Key::Enter) && !input.modifiers.command) {
        events.push(ToolEvent::Enter);
    }
    if !view.shown_fields().is_empty() {
        let back = ctx.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::Tab));
        let forward = !back && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Tab));
        if back {
            events.push(ToolEvent::Tab(TabWay::Back));
        } else if forward {
            events.push(ToolEvent::Tab(TabWay::Forward));
        }
    }
    events
}
