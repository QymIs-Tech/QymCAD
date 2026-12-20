//! The manifest of a plugin: who it is, which version of the package it was built for, what it asks to be granted,
//! where its component lies, which origins it may reach and which ports it may be reached on. The one job owned
//! here: read `manifest.ron` of a plugin folder into checked fields, and refuse it in words when it is not one, so
//! nothing after this reads an unchecked id, version or capability.
//!
//! A capability is one interface of the package: granting it links that interface, and nothing else gives a plugin
//! a way to call it ([`Capability::interface`]).

use std::fmt;
use std::path::{Component, Path, PathBuf};

use qymcad_home::{RonPlaced, RonWrong, ron_text};
use qymcad_phrase::{Arg, Phrase, PluginId, Said, Tone, key};
use serde::{Deserialize, Serialize};

/// The name of the manifest file in a plugin folder.
pub const MANIFEST_FILE: &str = "manifest.ron";

/// The version of the package `qymcad:plugin` this host serves: a component built for another major is refused, one
/// built for an older minor of this major is served.
pub const API: ApiVersion = ApiVersion { major: 0, minor: 1 };

/// What a plugin may be granted: one interface of the package each. The person grants them one by one; an interface
/// not granted is not linked, so a component that imports it does not load.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Capability {
    /// Read the document: `doc-read`.
    DocRead,
    /// Change the document, one undo step per run or step: `doc-ops`.
    DocOps,
    /// Be on screen: workbenches, commands, tools, panels, cards: `ui`.
    Ui,
    /// Reach the origins the manifest lists: `net`.
    Net,
    /// Be reached from this computer on the ports the manifest lists: `net-local`.
    NetLocal,
    /// Write to the program's journal: `log`.
    Log,
    /// Turn phrases into the person's words: `words`.
    Words,
}

impl Capability {
    /// Every capability, in the order the settings list them.
    pub const ALL: [Capability; 7] = [
        Capability::DocRead,
        Capability::DocOps,
        Capability::Ui,
        Capability::Net,
        Capability::NetLocal,
        Capability::Log,
        Capability::Words,
    ];

    /// The name of its interface as a component imports it: `qymcad:plugin/doc-read@0.1.0`.
    #[must_use]
    pub const fn interface(self) -> &'static str {
        match self {
            Capability::DocRead => "qymcad:plugin/doc-read@0.1.0",
            Capability::DocOps => "qymcad:plugin/doc-ops@0.1.0",
            Capability::Ui => "qymcad:plugin/ui@0.1.0",
            Capability::Net => "qymcad:plugin/net@0.1.0",
            Capability::NetLocal => "qymcad:plugin/net-local@0.1.0",
            Capability::Log => "qymcad:plugin/log@0.1.0",
            Capability::Words => "qymcad:plugin/words@0.1.0",
        }
    }

    /// The capability whose interface a component imports under `name`, when it is one.
    #[must_use]
    pub fn of_interface(name: &str) -> Option<Capability> {
        Capability::ALL.into_iter().find(|capability| capability.interface() == name)
    }

    /// The code the settings and a refusal name it by: `doc-ops`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Capability::DocRead => "doc-read",
            Capability::DocOps => "doc-ops",
            Capability::Ui => "ui",
            Capability::Net => "net",
            Capability::NetLocal => "net-local",
            Capability::Log => "log",
            Capability::Words => "words",
        }
    }

    /// The sentence the settings show for it ("May change the document").
    #[must_use]
    pub fn phrase(self) -> Phrase {
        Phrase::new(match self {
            Capability::DocRead => key!("plugin-may-read"),
            Capability::DocOps => key!("plugin-may-change"),
            Capability::Ui => key!("plugin-may-show"),
            Capability::Net => key!("plugin-may-reach"),
            Capability::NetLocal => key!("plugin-may-listen"),
            Capability::Log => key!("plugin-may-log"),
            Capability::Words => key!("plugin-may-word"),
        })
    }
}

/// Interfaces of the package that hold types only: using them grants nothing, so they are always linked.
pub const TYPE_INTERFACES: [&str; 4] = [
    "qymcad:plugin/types@0.1.0",
    "qymcad:plugin/requests@0.1.0",
    "qymcad:plugin/ui-types@0.1.0",
    "qymcad:plugin/http-types@0.1.0",
];

/// The version of the package a component was built for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ApiVersion {
    /// A change of it breaks plugins.
    pub major: u32,
    /// A change of it adds to the package.
    pub minor: u32,
}

impl ApiVersion {
    /// Whether this host serves a component built for `self`: the same major, a minor no newer than the host's.
    #[must_use]
    pub fn served(self) -> bool {
        self.major == API.major && self.minor <= API.minor
    }
}

impl fmt::Display for ApiVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.major, self.minor)
    }
}

/// The version of a plugin, `major.minor.patch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PluginVersion {
    /// The major number.
    pub major: u32,
    /// The minor number.
    pub minor: u32,
    /// The patch number.
    pub patch: u32,
}

impl fmt::Display for PluginVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// An origin a plugin may reach: scheme, host and port, as the manifest lists it (`https://api.example.com`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NetOrigin {
    text: String,
}

impl NetOrigin {
    /// The origin `text`: `https://host` or `https://host:port` (`http://` too, for an origin the manifest names so),
    /// lower case, no path; none for anything else.
    #[must_use]
    pub fn new(text: &str) -> Option<NetOrigin> {
        let rest = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"))?;
        let (host, port) = match rest.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (rest, None),
        };
        let host_fits = !host.is_empty()
            && host.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.');
        let port_fits = port.is_none_or(|port| port.parse::<u16>().is_ok_and(|n| n > 0));
        (host_fits && port_fits).then(|| NetOrigin { text: text.to_owned() })
    }

    /// The origin of an absolute URL, when it has one this type can hold.
    #[must_use]
    pub fn of_url(url: &str) -> Option<NetOrigin> {
        let scheme_end = url.find("://")?.saturating_add(3);
        let rest = url.get(scheme_end..)?;
        let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        NetOrigin::new(url.get(..scheme_end.saturating_add(host_end))?)
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

/// A manifest, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginManifest {
    /// The plugin: `vendor.name`.
    pub id: PluginId,
    /// Its version.
    pub version: PluginVersion,
    /// The version of the package it was built for.
    pub api: ApiVersion,
    /// What it asks to be granted.
    pub asks: Vec<Capability>,
    /// Its component, inside its folder.
    pub component: PathBuf,
    /// The origins it may reach, with [`Capability::Net`].
    pub origins: Vec<NetOrigin>,
    /// The ports of this computer it may be reached on, with [`Capability::NetLocal`].
    pub ports: Vec<u16>,
}

/// The manifest as written, before it is checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    id: String,
    version: String,
    api: String,
    asks: Vec<Capability>,
    component: String,
    #[serde(default)]
    origins: Vec<String>,
    #[serde(default)]
    ports: Vec<u16>,
}

/// Why a manifest is not one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestRefusal {
    /// The text does not read as a manifest.
    Malformed {
        /// The line the reader stopped at, from 1.
        line: usize,
        /// The column, from 1.
        column: usize,
        /// What is wrong there.
        wrong: RonWrong,
    },
    /// The id is not `vendor.name` of lower-case codes.
    BadId {
        /// The id written.
        id: String,
    },
    /// The version is not `major.minor.patch`.
    BadVersion {
        /// The version written.
        version: String,
    },
    /// The package version is not `major.minor`, or not one this host serves.
    ApiNotServed {
        /// The version written.
        api: String,
    },
    /// The component path leaves the plugin folder or is not a relative file path.
    BadComponentPath {
        /// The path written.
        path: String,
    },
    /// An origin is not `https://host[:port]`.
    BadOrigin {
        /// The origin written.
        origin: String,
    },
    /// A capability asked twice.
    AskedTwice {
        /// The capability.
        capability: Capability,
    },
}

impl Said for ManifestRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            ManifestRefusal::Malformed { line, column, wrong } => Phrase::new(key!("plugin-manifest-malformed"))
                .with("line", Arg::count(*line))
                .with("column", Arg::count(*column))
                .with("wrong", wrong.said()),
            ManifestRefusal::BadId { id } => {
                Phrase::new(key!("plugin-manifest-bad-id")).with("id", Arg::Text(id.clone()))
            }
            ManifestRefusal::BadVersion { version } => {
                Phrase::new(key!("plugin-manifest-bad-version")).with("version", Arg::Text(version.clone()))
            }
            ManifestRefusal::ApiNotServed { api } => Phrase::new(key!("plugin-manifest-api-not-served"))
                .with("api", Arg::Text(api.clone()))
                .with("served", Arg::Text(API.to_string())),
            ManifestRefusal::BadComponentPath { path } => {
                Phrase::new(key!("plugin-manifest-bad-component")).with("path", Arg::Text(path.clone()))
            }
            ManifestRefusal::BadOrigin { origin } => {
                Phrase::new(key!("plugin-manifest-bad-origin")).with("origin", Arg::Text(origin.clone()))
            }
            ManifestRefusal::AskedTwice { capability } => Phrase::new(key!("plugin-manifest-asked-twice"))
                .with("capability", Arg::Phrase(Box::new(capability.phrase()))),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ManifestRefusal::Malformed { .. }
            | ManifestRefusal::BadId { .. }
            | ManifestRefusal::BadVersion { .. }
            | ManifestRefusal::ApiNotServed { .. }
            | ManifestRefusal::BadComponentPath { .. }
            | ManifestRefusal::BadOrigin { .. }
            | ManifestRefusal::AskedTwice { .. } => Tone::Refusal,
        }
    }
}

impl PluginManifest {
    /// The manifest of `text`.
    ///
    /// # Errors
    ///
    /// The [`ManifestRefusal`] of the first thing that is not as a manifest holds it.
    pub fn read(text: &str) -> Result<PluginManifest, ManifestRefusal> {
        let written: Written = ron_text(text)
            .map_err(|RonPlaced { line, column, wrong }| ManifestRefusal::Malformed { line, column, wrong })?;
        let id = plugin_id(&written.id).ok_or_else(|| ManifestRefusal::BadId { id: written.id.clone() })?;
        let version = version_of(&written.version)
            .ok_or_else(|| ManifestRefusal::BadVersion { version: written.version.clone() })?;
        let api = api_of(&written.api)
            .filter(|api| api.served())
            .ok_or_else(|| ManifestRefusal::ApiNotServed { api: written.api.clone() })?;
        let mut asks: Vec<Capability> = Vec::new();
        for capability in written.asks {
            if asks.contains(&capability) {
                return Err(ManifestRefusal::AskedTwice { capability });
            }
            asks.push(capability);
        }
        let component = inside(&written.component)
            .ok_or_else(|| ManifestRefusal::BadComponentPath { path: written.component.clone() })?;
        let origins = written
            .origins
            .iter()
            .map(|origin| NetOrigin::new(origin).ok_or_else(|| ManifestRefusal::BadOrigin { origin: origin.clone() }))
            .collect::<Result<Vec<NetOrigin>, ManifestRefusal>>()?;
        Ok(PluginManifest { id, version, api, asks, component, origins, ports: written.ports })
    }

    /// Whether it asks for `capability`.
    #[must_use]
    pub fn asks_for(&self, capability: Capability) -> bool {
        self.asks.contains(&capability)
    }
}

/// The id `vendor.name`, each part lower-case letters and digits joined by single hyphens; none for anything else.
/// No part holds `--`, so the code a plugin's workbench is known by (`vendor--name--bench`) names one plugin only.
#[must_use]
pub fn plugin_id(text: &str) -> Option<PluginId> {
    let (vendor, name) = text.split_once('.')?;
    (id_part(vendor) && id_part(name)).then(|| PluginId(text.to_owned()))
}

/// Whether `part` is lower-case letters and digits joined by single hyphens.
fn id_part(part: &str) -> bool {
    !part.is_empty()
        && part
            .split('-')
            .all(|piece| !piece.is_empty() && piece.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

/// `major.minor.patch`.
fn version_of(text: &str) -> Option<PluginVersion> {
    let mut parts = text.split('.').map(str::parse::<u32>);
    let version = PluginVersion { major: parts.next()?.ok()?, minor: parts.next()?.ok()?, patch: parts.next()?.ok()? };
    parts.next().is_none().then_some(version)
}

/// `major.minor`.
fn api_of(text: &str) -> Option<ApiVersion> {
    let (major, minor) = text.split_once('.')?;
    Some(ApiVersion { major: major.parse().ok()?, minor: minor.parse().ok()? })
}

/// A relative path that stays inside its folder: no root, no `..`, no prefix.
fn inside(text: &str) -> Option<PathBuf> {
    let path = Path::new(text);
    let stays = !text.is_empty() && path.components().all(|part| matches!(part, Component::Normal(_)));
    stays.then(|| path.to_path_buf())
}
