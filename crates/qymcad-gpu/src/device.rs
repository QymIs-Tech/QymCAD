//! THE GRAPHICS DEVICE AND ITS WATCH: the device and the queue a renderer draws with, and what the driver said behind
//! the program's back. The one job owned here: turn the two ways a device goes wrong outside a call - the driver taking
//! it away, and an error no scope caught - into typed values, so neither is a panic.
//!
//! Left to itself the toolkit turns an error no scope caught into a panic, and a lost device took the window down
//! with a report that blamed the program. The watch is installed on every device this crate opens or is handed, before
//! anything is drawn with it.

use std::sync::{Arc, Mutex, PoisonError};

use qymcad_diag::{JournalEvent, Lifecycle};

use crate::GpuRefused;

/// How many faults the watch keeps between two reads: a broken frame repeated at every frame must not grow without
/// end, and the first of a run is the one that tells what went wrong.
const FAULTS_KEPT: usize = 16;

/// Why the driver took the device away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LostWhy {
    /// The driver gave no reason it could name: a reset, a removed card, a driver that died.
    Driver,
    /// The device was destroyed on purpose.
    Destroyed,
}

/// The device was lost: nothing more is drawn with it, and the next start draws a step more safely.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceLost {
    /// Why.
    pub why: LostWhy,
    /// What the driver said, in its own words.
    pub message: String,
}

impl DeviceLost {
    /// The event the run journal takes: the graphics ladder reads it at the next start and steps down.
    #[must_use]
    pub fn journal_event(&self) -> JournalEvent {
        let why = match self.why {
            LostWhy::Driver => "driver",
            LostWhy::Destroyed => "destroyed",
        };
        JournalEvent::DeviceLost { reason: format!("{why}: {}", self.message) }
    }
}

/// What kind of error the device raised with no scope to catch it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultKind {
    /// The card ran out of memory.
    OutOfMemory,
    /// A call the toolkit refused: a fault of this program.
    Validation,
    /// The driver failed inside.
    Internal,
}

/// An error the device raised outside any scope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuFault {
    /// Its kind.
    pub kind: FaultKind,
    /// What the toolkit said.
    pub message: String,
}

/// Whether a device still draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Health {
    /// It draws.
    Ready,
    /// The driver took it away.
    Lost(DeviceLost),
}

/// Whether the journal was told the device was lost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Told {
    /// Not yet.
    #[default]
    Nothing,
    /// It was: a lost device is told once, whoever of those that share it asks first.
    Lost,
}

/// What the watch has heard.
#[derive(Debug, Default)]
struct Heard {
    lost: Option<DeviceLost>,
    faults: Vec<GpuFault>,
    told: Told,
}

/// THE DEVICE A RENDERER DRAWS WITH, its queue, and the watch over both.
#[derive(Debug, Clone)]
pub struct GpuDevice {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// Shared with the callbacks the toolkit runs on its own threads.
    watch: Arc<Mutex<Heard>>,
}

impl GpuDevice {
    /// Opens a device on `adapter` as [`GpuDevice::descriptor`] asks for it.
    ///
    /// # Errors
    /// [`GpuRefused::DeviceNotOpened`] with the driver's words when the adapter gives no device.
    pub fn open(adapter: &wgpu::Adapter) -> Result<GpuDevice, GpuRefused> {
        let (device, queue) = pollster::block_on(adapter.request_device(&GpuDevice::descriptor(adapter)))
            .map_err(|error| GpuRefused::DeviceNotOpened { driver: error.to_string() })?;
        Ok(GpuDevice::adopt(device, queue))
    }

    /// THE DEVICE EVERY DEVICE OF THE PROGRAM ON `adapter` IS ASKED FOR, its own and the window's: every limit the
    /// adapter has (a device asked for the toolkit's defaults is refused on an adapter below them, which is every
    /// adapter reached through OpenGL ES) and the adapter's own format features when it offers them, so the sample
    /// counts probed on the adapter are the ones the device takes.
    #[must_use]
    pub fn descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
        wgpu::DeviceDescriptor {
            label: Some("qymcad"),
            required_features: crate::choose::device_features(adapter),
            required_limits: adapter.limits(),
            ..wgpu::DeviceDescriptor::default()
        }
    }

    /// Takes a device opened elsewhere (the window's, which the toolkit of the window opened on the adapter of the
    /// plan) and puts the watch on it.
    #[must_use]
    pub fn adopt(device: wgpu::Device, queue: wgpu::Queue) -> GpuDevice {
        let watch: Arc<Mutex<Heard>> = Arc::default();
        let lost = Arc::clone(&watch);
        device.set_device_lost_callback(move |reason, message| {
            let why = match reason {
                wgpu::DeviceLostReason::Unknown => LostWhy::Driver,
                wgpu::DeviceLostReason::Destroyed => LostWhy::Destroyed,
            };
            heard(&lost).lost = Some(DeviceLost { why, message });
        });
        let faults = Arc::clone(&watch);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            let fault = fault_of(&error);
            let mut heard = heard(&faults);
            if heard.faults.len() < FAULTS_KEPT {
                heard.faults.push(fault);
            }
        }));
        GpuDevice { device, queue, watch }
    }

    /// Whether the device still draws.
    #[must_use]
    pub fn health(&self) -> Health {
        match &heard(&self.watch).lost {
            Some(lost) => Health::Lost(lost.clone()),
            None => Health::Ready,
        }
    }

    /// WHETHER THE DEVICE STILL DRAWS, ASKED OF THE DRIVER NOW: a device is found lost only when something is sent to
    /// it, so nothing is sent and the answer read.
    #[must_use]
    pub fn asked(&self) -> Health {
        if self.health() == Health::Ready {
            self.queue.submit(None::<wgpu::CommandBuffer>);
            self.settle();
        }
        self.health()
    }

    /// Lets the device say what became of it after a submission: its callbacks run here. A device the submission found
    /// lost is not polled - the toolkit panics polling it, and its loss is heard already.
    pub(crate) fn settle(&self) {
        if self.health() == Health::Ready {
            let _polled = self.device.poll(wgpu::PollType::Poll);
        }
    }

    /// THE LOST DEVICE TOLD TO THE JOURNAL, once: the graphics ladder of the next start reads it and steps down.
    /// Answers the health of the device.
    #[must_use]
    pub fn report_to(&self, lifecycle: &Lifecycle) -> Health {
        let mut heard = heard(&self.watch);
        let Some(lost) = heard.lost.clone() else { return Health::Ready };
        if std::mem::replace(&mut heard.told, Told::Lost) == Told::Nothing {
            lifecycle.note(&lost.journal_event());
        }
        Health::Lost(lost)
    }

    /// The faults heard since the last call, oldest first.
    #[must_use]
    pub fn take_faults(&self) -> Vec<GpuFault> {
        std::mem::take(&mut heard(&self.watch).faults)
    }

    /// The device.
    #[must_use]
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The queue.
    #[must_use]
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }
}

/// What the watch has heard, taken even from a callback that unwound while holding it: what it wrote before is still
/// worth reading.
fn heard(watch: &Mutex<Heard>) -> std::sync::MutexGuard<'_, Heard> {
    watch.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An error of the toolkit as a fault.
pub(crate) fn fault_of(error: &wgpu::Error) -> GpuFault {
    let kind = match error {
        wgpu::Error::OutOfMemory { .. } => FaultKind::OutOfMemory,
        wgpu::Error::Validation { .. } => FaultKind::Validation,
        wgpu::Error::Internal { .. } => FaultKind::Internal,
    };
    GpuFault { kind, message: error.to_string() }
}
