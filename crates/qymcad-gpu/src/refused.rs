//! Why the graphics card does not draw, and how that is told to the person: a key per variant and its tone, every
//! match exhaustive.

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_settings::Samples;

use crate::{DeviceLost, FaultKind, GpuFault, LostWhy};

/// Why a device or a renderer of the graphics card was not made, or stopped drawing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GpuRefused {
    /// The system offered no adapter this window can draw with: almost always a missing graphics driver.
    NoAdapter,
    /// The adapter gave no device.
    DeviceNotOpened {
        /// What the driver said.
        driver: String,
    },
    /// The device does not draw with the samples the plan holds: the plan was made on another device than the one
    /// handed over, or without the adapter's own format features.
    SamplesUnsupported {
        /// The samples of the plan.
        samples: Samples,
    },
    /// The driver took the device away.
    Lost(DeviceLost),
    /// The device raised an error while a frame was drawn.
    Faulted(GpuFault),
}

impl Said for GpuRefused {
    fn phrase(&self) -> Phrase {
        match self {
            GpuRefused::NoAdapter => Phrase::new(key!("gpu-no-adapter")),
            GpuRefused::DeviceNotOpened { driver } => {
                Phrase::new(key!("gpu-device-not-opened")).with("driver", Arg::Text(driver.clone()))
            }
            GpuRefused::SamplesUnsupported { samples } => {
                Phrase::new(key!("gpu-samples-unsupported")).with("samples", Arg::count(samples.count()))
            }
            GpuRefused::Lost(lost) => {
                let phrase = match lost.why {
                    LostWhy::Driver => Phrase::new(key!("gpu-device-lost")),
                    LostWhy::Destroyed => Phrase::new(key!("gpu-device-destroyed")),
                };
                phrase.with("driver", Arg::Text(lost.message.clone()))
            }
            GpuRefused::Faulted(fault) => {
                let phrase = match fault.kind {
                    FaultKind::OutOfMemory => Phrase::new(key!("gpu-out-of-memory")),
                    FaultKind::Validation => Phrase::new(key!("gpu-call-refused")),
                    FaultKind::Internal => Phrase::new(key!("gpu-driver-failed")),
                };
                phrase.with("driver", Arg::Text(fault.message.clone()))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            GpuRefused::NoAdapter | GpuRefused::SamplesUnsupported { .. } => Tone::Warning,
            GpuRefused::DeviceNotOpened { .. } | GpuRefused::Lost(_) | GpuRefused::Faulted(_) => Tone::Error,
        }
    }
}
