//! The person's grants: for each plugin, the capabilities it may use and the origins it may reach, tied to the
//! digest of the component they were given for. The one job owned here: say which interfaces a plugin's linker holds,
//! so a capability the person did not grant (or granted to another build of the plugin) is not linked.
//!
//! A record of the settings: the program keeps it with the person's other choices and hands it to the host when it
//! loads the plugins. A component whose digest changed starts with nothing granted, because what the person allowed
//! was a particular build, not a name.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use qymcad_phrase::PluginId;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Capability, NetOrigin};

/// The digest of a component's bytes: SHA-256, in lower-case hex.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ComponentDigest {
    hex: String,
}

impl ComponentDigest {
    /// The digest of `bytes`.
    #[must_use]
    pub fn of(bytes: &[u8]) -> ComponentDigest {
        let mut hex = String::with_capacity(64);
        for byte in Sha256::digest(bytes) {
            // Writing into a `String` does not fail.
            let _ = write!(hex, "{byte:02x}");
        }
        ComponentDigest { hex }
    }

    /// The hex text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.hex
    }
}

/// What the person decided about an origin a plugin asks to reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Decision {
    /// Every request to it goes.
    Allowed,
    /// No request to it goes.
    Refused,
}

/// What the person granted one plugin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginGrants {
    /// The build the grants were given for.
    pub digest: ComponentDigest,
    /// The capabilities granted.
    pub granted: BTreeSet<Capability>,
    /// The origins decided.
    pub origins: BTreeMap<NetOrigin, Decision>,
}

/// The person's grants, by plugin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grants {
    plugins: BTreeMap<PluginId, PluginGrants>,
}

impl Grants {
    /// No grant at all: what a person who never opened the plugins section holds.
    #[must_use]
    pub fn none() -> Grants {
        Grants::default()
    }

    /// The grants with `grants` given to `plugin`, replacing what it held.
    #[must_use]
    pub fn with(mut self, plugin: PluginId, grants: PluginGrants) -> Grants {
        self.plugins.insert(plugin, grants);
        self
    }

    /// What `plugin` holds for the build of `digest`: its own grants when they were given for this build, nothing
    /// when they were given for another or never.
    #[must_use]
    pub fn of(&self, plugin: &PluginId, digest: &ComponentDigest) -> Granted {
        match self.plugins.get(plugin) {
            Some(grants) if grants.digest == *digest => {
                Granted { capabilities: grants.granted.clone(), origins: grants.origins.clone() }
            }
            Some(_) | None => Granted::nothing(),
        }
    }
}

/// What one build of a plugin holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Granted {
    /// The capabilities.
    pub capabilities: BTreeSet<Capability>,
    /// The origins decided.
    pub origins: BTreeMap<NetOrigin, Decision>,
}

impl Granted {
    /// Nothing granted.
    #[must_use]
    pub fn nothing() -> Granted {
        Granted::default()
    }

    /// Whether `capability` is granted.
    #[must_use]
    pub fn holds(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }

    /// What the person decided about `origin`, when they did.
    #[must_use]
    pub fn origin(&self, origin: &NetOrigin) -> Option<Decision> {
        self.origins.get(origin).copied()
    }
}
