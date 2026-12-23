//! What a tool that plays something over time shows: the bodies it lays in the view in place of those of the workbench,
//! the track its time is dragged along and what the colours of the bodies mean. The one job owned here: these records
//! of what a tool works out; the scene lays the bodies, the bar draws the track, the plate the legend.

use qymcad_notice::Notice;
use qymcad_phrase::Phrase;
use qymcad_scene::LaidBody;
use qymcad_scheme::Role;

use crate::FieldKey;

/// WHAT THE TOOL IN HAND LAYS IN THE VIEW, in place of what the workbench lays ([`crate::Workbench::laid`]): the stock
/// as it is cut and the cutter over it, meshes of the tool's own with no kernel behind them.
#[derive(Clone, Debug, Default)]
pub struct ToolLaid {
    /// The bodies.
    pub bodies: Vec<LaidBody>,
}

/// Whose bodies stand in the view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LaidBy {
    /// Those the workbench lays, or none.
    #[default]
    Workbench,
    /// Those the tool in hand lays in their place ([`ToolLaid`]).
    Tool,
}

/// THE TRACK OF A TOOL: a number of one of its fields shown as a place on a line from zero, dragged along it
/// ([`crate::ToolEvent::Tracked`]), with the places that matter marked - the time of a simulation with what goes wrong
/// in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// The field whose number it is.
    pub field: FieldKey,
    /// Where it stands.
    pub at: f64,
    /// The number at the far end.
    pub most: f64,
    /// What is said under the pointer.
    pub hint: Phrase,
    /// The places marked, in order.
    pub marks: Vec<TrackMark>,
}

/// A place marked on a track: a press on it goes there.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackMark {
    /// Where.
    pub at: f64,
    /// Its words and its tone, the colour of the mark.
    pub said: Notice,
}

/// A ROW OF THE LEGEND OF A TOOL: a colour what it lays in the view is drawn in, and what it means there.
#[derive(Clone, Debug, PartialEq)]
pub struct LegendRow {
    /// The colour, by its role in the scheme.
    pub colour: Role,
    /// What it means.
    pub says: Phrase,
}
