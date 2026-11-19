//! What the machine was when the trouble happened: the block of facts every report carries.
//!
//! Half of the complaints about a viewport (black, torn, upside down) are answered by the adapter and the drawing path
//! and by nothing else, and neither can be guessed from a screenshot. The block is in English whatever the window
//! speaks: it is read by whoever picks the report up.

use qymcad_kernel_port::KernelRefusal;
use qymcad_phrase::LanguageCode;

use crate::graphics::{AdapterOffer, DeviceKind, GraphicsPlan, PlannedAdapter};
use crate::stamp::BuildStamp;

/// How many kernel refusals the block keeps, newest last: enough to show what the kernel turned down before a crash,
/// few enough for the block to stay readable.
pub const REFUSALS_KEPT: usize = 20;

/// The name of the operating system as its own people write it: `Ubuntu 24.04.1 LTS (linux x86_64)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OsLine(String);

impl OsLine {
    /// The line of this machine. Read from `/etc/os-release`, which every current Linux distribution carries;
    /// elsewhere the family and the architecture are all it says, since saying less beats naming a version nobody
    /// measured.
    #[must_use]
    pub fn of_this_machine() -> OsLine {
        let os = std::env::consts::OS;
        let arch = std::env::consts::ARCH;
        let pretty = std::fs::read_to_string("/etc/os-release").ok().and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("PRETTY_NAME=").map(|value| value.trim_matches('"').to_owned()))
                .filter(|value| !value.is_empty())
        });
        match pretty {
            Some(name) => OsLine(format!("{name} ({os} {arch})")),
            None => OsLine(format!("{os} {arch}")),
        }
    }

    /// A line given as it is.
    #[must_use]
    pub fn new(text: &str) -> OsLine {
        OsLine(text.to_owned())
    }

    /// The line.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The canvas in points and the scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowSize {
    /// Width in points.
    pub width: u32,
    /// Height in points.
    pub height: u32,
    /// Pixels per point.
    pub scale: f32,
}

/// The facts a report carries about the build and the machine.
#[derive(Clone, Debug, PartialEq)]
pub struct DiagnosticBlock {
    /// The build.
    pub build: BuildStamp,
    /// The operating system, written once.
    pub os: OsLine,
    /// The graphics plan, or none before the window started.
    pub graphics: Option<GraphicsPlan>,
    /// Every adapter the machine offered: on a machine that will not start, "no graphics" and "three cards, none of
    /// which draws into a window" need different answers, and only this tells them apart.
    pub offers: Vec<AdapterOffer>,
    /// The canvas, or none before the first frame.
    pub window: Option<WindowSize>,
    /// The interface language, or none before the words were chosen.
    pub language: Option<LanguageCode>,
    /// The last kernel refusals, newest last, at most [`REFUSALS_KEPT`]. Untranslated and naming internals, which is
    /// why they belong here and never in a window.
    pub last_refusals: Vec<KernelRefusal>,
}

impl DiagnosticBlock {
    /// A block that knows the build and the machine and nothing of the window yet.
    #[must_use]
    pub fn new(build: BuildStamp, os: OsLine) -> DiagnosticBlock {
        DiagnosticBlock {
            build,
            os,
            graphics: None,
            offers: Vec::new(),
            window: None,
            language: None,
            last_refusals: Vec::new(),
        }
    }

    /// Keep a kernel refusal, dropping the oldest past [`REFUSALS_KEPT`].
    pub fn note_refusal(&mut self, refusal: KernelRefusal) {
        self.last_refusals.push(refusal);
        if self.last_refusals.len() > REFUSALS_KEPT {
            self.last_refusals.remove(0);
        }
    }

    /// The block as text, every line answering a question that would otherwise cost a conversation.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = vec![self.build.report_head()];
        out.push(format!("\nSystem: {}\n", self.os.as_str()));
        match &self.graphics {
            Some(GraphicsPlan { adapter: PlannedAdapter::Offer(offer), samples, step }) => {
                out.push(format!(
                    "Graphics: {:?}, {} ({:?}), {} sample(s), step {step:?}\n",
                    offer.backend,
                    offer.name,
                    offer.kind,
                    samples.count()
                ));
                if offer.kind == DeviceKind::Cpu {
                    out.push(format!("Drawing on the processor: {}\n", offer.name));
                }
            }
            Some(GraphicsPlan { adapter: PlannedAdapter::NoneOffered, .. }) => {
                out.push(String::from("Graphics: none offered\n"));
            }
            None => out.push(String::from("Graphics: (the window has not started)\n")),
        }
        if !self.offers.is_empty() {
            let offered: Vec<String> = self
                .offers
                .iter()
                .map(|offer| format!("{:?} {:?} {} ({:?})", offer.backend, offer.kind, offer.name, offer.draws))
                .collect();
            out.push(format!("Adapters offered: {}\n", offered.join("; ")));
        }
        if let Some(window) = self.window {
            out.push(format!("Window: {}x{} at {:.2}x\n", window.width, window.height, window.scale));
        }
        let language = self.language.as_ref().map_or("und", LanguageCode::as_str);
        out.push(format!("Language: {language}\n"));
        for refusal in &self.last_refusals {
            out.push(format!("Kernel refused: {refusal:?}\n"));
        }
        out.concat()
    }
}
