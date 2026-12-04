//! What a check starts the program with: its home, language, window, graphics, copy, splash and the pixels a point of
//! the window; the one job owned here is the record of a start.

use std::path::PathBuf;

use super::{ScreenSize, ThisCopy};

/// WHAT A CHECK STARTS THE PROGRAM WITH.
#[derive(Clone)]
pub struct HarnessStart {
    /// The folder the program takes for the person's home: settings, autosaves, journals are read and written there.
    pub home: PathBuf,
    /// The language tag the system is taken to speak (`en`, `ru-RU`).
    pub locale: String,
    /// The size of the window, points.
    pub screen: ScreenSize,
    /// The graphics adapters of the machine.
    pub graphics: MachineGraphics,
    /// What copy of the program it is: a release or not, how it is installed.
    pub copy: ThisCopy,
    /// Whether the window opens under the splash of the start or the check passes it over.
    pub splash: StartSplash,
    /// How many pixels a point of the window is drawn with.
    pub density: WindowDensity,
}

/// HOW DENSE THE WINDOW OF A CHECK IS DRAWN, as a screen tells the window its pixels a point: the whole window - the
/// panels, the text and the picture of the 3D view, which the view draws at the window's density - follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowDensity {
    /// One pixel a point: the window the checks look at.
    Plain,
    /// Two pixels a point, as a screen of high density draws: a picture drawn so and halved has smooth edges and sharp
    /// text, the pictures of the help.
    Double,
}

impl WindowDensity {
    /// The pixels a point of this density.
    pub(super) fn pixels_per_point(self) -> f32 {
        match self {
            WindowDensity::Plain => 1.0,
            WindowDensity::Double => 2.0,
        }
    }
}

/// Whether the window of a check opens under the splash of the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartSplash {
    /// Passed over, as the released `Hand` passed it: the check starts at the program.
    PassedOver,
    /// Shown, as a person sees it: the check of the splash itself.
    Shown,
}

/// THE GRAPHICS ADAPTERS OF A MACHINE A CHECK STARTS THE PROGRAM ON. The processor draws the check's pictures either
/// way; what differs is what the program planned and says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MachineGraphics {
    /// The adapters were not asked: a run without a window.
    NotAsked,
    /// The system offered these adapters, probed as listed: the run plans among them as a window's run does, after
    /// the journal of the run before.
    Offered(Vec<qymcad_diag::AdapterOffer>),
}
