//! What a tool that plays something over time shows: the bodies it lays in the view in place of those of the workbench,
//! the track its time is dragged along and what the colours of the bodies mean. The one job owned here: these records
//! of what a tool works out; the scene lays the bodies, the bar draws the track, the plate the legend.

use qymcad_doc::LaidRef;
use qymcad_notice::Notice;
use qymcad_phrase::Phrase;
use qymcad_scene::LaidBody;
use qymcad_scheme::Role;

use crate::FieldKey;

/// WHAT THE TOOL IN HAND LAYS IN THE VIEW: the stock as it is cut and the cutter over it, in place of what the
/// workbench lays ([`crate::Workbench::laid`]); a body held against one of them, beside them all. Meshes of the tool's
/// own with no kernel behind them, and the record they are of, so the workbench lays its own marks of that record and
/// of no other.
#[derive(Clone, Debug)]
pub struct ToolLaid {
    /// The bodies.
    pub bodies: Vec<LaidBody>,
    /// The record of an add-on's section the bodies are of: the setup a simulation plays; none for a tool that lays
    /// what is of no one record.
    pub of: Option<LaidRef>,
    /// How they stand to those of the workbench.
    pub stands: LaidStands,
}

/// How the bodies a tool lays stand to those its workbench lays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaidStands {
    /// In their place: those of the workbench are not laid while the tool is in hand.
    InPlace,
    /// Beside them: both are laid.
    Beside,
}

impl ToolLaid {
    /// Whose bodies stand in the view while the tool lays these.
    #[must_use]
    pub fn laid_by(&self) -> LaidBy {
        match self.stands {
            LaidStands::InPlace => LaidBy::Tool,
            LaidStands::Beside => LaidBy::Workbench,
        }
    }
}

/// Whose bodies stand in the view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LaidBy {
    /// Those the workbench lays, those of the tool in hand beside them ([`LaidStands::Beside`]), or none.
    #[default]
    Workbench,
    /// Those the tool in hand lays in their place ([`LaidStands::InPlace`]).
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
