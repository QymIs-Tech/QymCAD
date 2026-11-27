//! THE SWITCHES OF A FILLET LAID on its bar and in its box.
//!
//! Its fields stand at the top of the box, and its seldom options - the corners set back, the surface kept past an
//! edge, the span of an edge and its span per edge - in a section "More options" folded as the box opens, so the bar
//! over the view keeps to the edges, the mode, the profile and what is asked of every fillet. The one job owned here:
//! where the switches of a fillet stand.

use super::super::kit;

/// The switches of a fillet laid: those of the bar (`bar`, the radius per edge offered under `radius_mode`) put at the
/// head of its switches, and the seldom ones - the corners set back, the surface kept, the span and its span per edge -
/// folded in its box ([`kit::folded_options`]).
pub(super) fn lay_switches(
    spec: &mut qymcad_tool::ToolSpec,
    bar: &super::BarKeys<'_>,
    span: &super::span::Span,
    radius_mode: qymcad_tool::Condition,
) {
    spec.switches.splice(0..0, super::bar_switches(bar, radius_mode));
    let switch = |key: &qymcad_tool::SwitchKey| qymcad_tool::BoxOption::Switch(key.clone());
    spec.layout = kit::folded_options(vec![
        switch(bar.corners),
        switch(bar.surface),
        switch(&span.switch),
        switch(&span.per_edge),
    ]);
}
