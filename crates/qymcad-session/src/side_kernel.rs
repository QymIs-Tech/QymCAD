//! The kernel a side job of the session asks: a job that holds no lock of the document (a count of the surfaces of a
//! mesh, the drawing of a copy an add-on keeps) opens a kernel session of its own, holding no body. The one job owned
//! here: what such a session is opened with, taken by the tick from the program's kernels and the settings of the
//! session.

use std::sync::Arc;

use qymcad_kernel_port::{KernelFactory, KernelSession, KernelSettings};

use crate::Session;

/// The kernels a side job opens its own session of, and what that session is opened with.
#[derive(Clone)]
pub(crate) struct SideKernel {
    /// The kernels.
    pub(crate) factory: Arc<dyn KernelFactory>,
    /// What a session is opened with.
    pub(crate) settings: KernelSettings,
}

impl SideKernel {
    /// A session of its own, holding no body.
    pub(crate) fn session(&self) -> Box<dyn KernelSession> {
        self.factory.session(self.settings.clone())
    }
}

impl Session {
    /// The kernels of the program and the settings of the session, for a side job.
    pub(crate) fn side_kernel(&self) -> SideKernel {
        SideKernel { factory: Arc::clone(&self.kernels), settings: self.env().kernel_settings() }
    }
}
