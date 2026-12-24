//! What the program itself says: the few facts of the wiring that no lower crate owns - a door of a plugin that waited
//! too long for the frame, a paste with nothing to paste, the 3D view drawn by the processor, the step of the graphics
//! ladder this run took. The one job owned here: give each of them its words and its tone, exhaustively.

use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

/// A FACT OF THE PROGRAM'S WIRING, said to the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppSaid {
    /// A plugin asked the document from its own thread and the window did not answer in time.
    DocDoorTimedOut,
    /// A paste with nothing on the clipboard to paste here.
    NothingToPaste,
    /// A file waiting to land was let go: nothing came in.
    ImportDropped,
    /// A drawing waiting for its plane was let go: nothing came in.
    DrawingDropped,
    /// A drawing landed as a sketch of this many curves, opened.
    DrawingLanded {
        /// How many curves the sketch holds.
        curves: usize,
    },
    /// A component pasted where only an assembly takes one.
    PasteNeedsAssembly,
    /// The project changed while a part was being copied: the part was not brought in.
    CopyOvertaken,
    /// The 3D view is drawn by the processor: no graphics card draws it.
    DrawnByProcessor {
        /// What draws it, as the system names it.
        name: String,
    },
    /// The window did not open on the adapter planned first, and opened on another in the same run.
    WindowRefused {
        /// The adapter the window did not open on.
        refused: String,
        /// The adapter that draws.
        drawing: String,
    },
    /// The graphics of this run stepped down after the last run stopped while drawing.
    GraphicsStepped {
        /// The words of the step, as the plan names them.
        step: Key,
    },
}

impl Said for AppSaid {
    fn phrase(&self) -> Phrase {
        match self {
            AppSaid::DocDoorTimedOut => Phrase::new(key!("plugin-door-timed-out")),
            AppSaid::NothingToPaste => Phrase::new(key!("tree-clipboard-empty")),
            AppSaid::ImportDropped => Phrase::new(key!("import-scale-cancelled")),
            AppSaid::DrawingDropped => Phrase::new(key!("in-import-cancelled")),
            AppSaid::DrawingLanded { curves } => Phrase::new(key!("g-sketch-imported")).with("n", Arg::count(*curves)),
            AppSaid::PasteNeedsAssembly => Phrase::new(key!("status-paste-needs-assembly")),
            AppSaid::CopyOvertaken => Phrase::new(key!("session-copy-overtaken")),
            AppSaid::DrawnByProcessor { name } => {
                Phrase::new(key!("gpu-on-the-processor")).with("name", Arg::Text(name.clone()))
            }
            AppSaid::GraphicsStepped { step } => Phrase::new(*step),
            AppSaid::WindowRefused { refused, drawing } => Phrase::new(key!("gpu-window-refused"))
                .with("refused", Arg::Text(refused.clone()))
                .with("drawing", Arg::Text(drawing.clone())),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            AppSaid::DocDoorTimedOut | AppSaid::PasteNeedsAssembly => Tone::Refusal,
            AppSaid::NothingToPaste
            | AppSaid::ImportDropped
            | AppSaid::DrawingDropped
            | AppSaid::DrawingLanded { .. } => Tone::Info,
            AppSaid::CopyOvertaken
            | AppSaid::DrawnByProcessor { .. }
            | AppSaid::GraphicsStepped { .. }
            | AppSaid::WindowRefused { .. } => Tone::Warning,
        }
    }
}
