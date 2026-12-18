//! The one watcher of resource folders: what was added, edited or removed since the last look.
//!
//! A change is decided by content, not by a modification time: a [`Survey`] holds a hash of every resource's bytes
//! (all files of a folder resource together, its read-me and preview included), and two surveys compared give the
//! events. Reported behaviour: a theme edited twice within one second at the same length was never reloaded, and an
//! edit of a theme's read-me or preview never reloaded it at all.
//!
//! The [`Watcher`] takes a survey once a [`WATCH_PACE`] on a service thread of its own ([`qymcad_threads::service`])
//! and hands the events over a channel; the frame drains them once. It is a value owned by the root of the program,
//! started and stopped explicitly; a second watcher is another value with its own thread, never a shared global
//! signal.

use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use qymcad_threads::{Paused, ServiceHandle, ServiceName, ServiceStop, service};

use crate::scan::{Found, Shape, scan};
use crate::{Folder, Home, ResourceKind};

/// How often the watcher looks. A person who saves an icon in an editor sees it in the program within a second; a
/// look reads the bytes of every watched resource, which for the folders the program ships with and the themes people
/// make is a few megabytes.
pub const WATCH_PACE: Duration = Duration::from_secs(1);

/// How long [`Watcher::stop`] waits for the watcher thread: a stop wakes its pause at once, and the survey it may be
/// in reads a few megabytes, well under a second; the wait is bounded so a disk that hangs cannot hang the end.
const STOP_WAIT: Duration = Duration::from_secs(5);

/// What happened to a resource between two looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Change {
    /// It appeared.
    Added,
    /// Its content changed.
    Edited,
    /// It is gone.
    Removed,
}

/// A change of one resource on disk.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ResourceEvent {
    /// The kind of the resource.
    pub kind: ResourceKind,
    /// Its file or folder.
    pub path: PathBuf,
    /// What happened.
    pub change: Change,
}

/// The resources of some kinds as they are on disk at one moment, by a hash of their content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Survey {
    seen: BTreeMap<PathBuf, Seen>,
}

/// One resource in a survey.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    /// Its kind.
    kind: ResourceKind,
    /// The hash of its content.
    hash: u64,
}

impl Survey {
    /// Look at the folders of `kinds` in `home` now.
    #[must_use]
    pub fn of(home: &Home, kinds: &[ResourceKind]) -> Survey {
        let mut seen = BTreeMap::new();
        for &kind in kinds {
            for found in scan(&home.folder(Folder::Resource(kind)), kind) {
                if let Some(hash) = content_hash(&found) {
                    seen.insert(found.path, Seen { kind, hash });
                }
            }
        }
        Survey { seen }
    }

    /// The events that lead from this survey to `newer`, sorted by path.
    #[must_use]
    pub fn changes_to(&self, newer: &Survey) -> Vec<ResourceEvent> {
        let mut events = Vec::new();
        for (path, now) in &newer.seen {
            match self.seen.get(path) {
                None => events.push(ResourceEvent { kind: now.kind, path: path.clone(), change: Change::Added }),
                Some(before) if before.hash != now.hash => {
                    events.push(ResourceEvent { kind: now.kind, path: path.clone(), change: Change::Edited });
                }
                Some(_) => {}
            }
        }
        for (path, before) in &self.seen {
            if !newer.seen.contains_key(path) {
                events.push(ResourceEvent { kind: before.kind, path: path.clone(), change: Change::Removed });
            }
        }
        events.sort();
        events
    }
}

/// The hash of a resource's content; none when it cannot be read now (it is then not in the survey, and reappears as
/// added when it can).
fn content_hash(found: &Found) -> Option<u64> {
    let mut hasher = DefaultHasher::new();
    match found.shape {
        Shape::File => fs::read(&found.path).ok()?.hash(&mut hasher),
        // a file the shelf refuses unread is not read here either: a large `.zip` would be read on every survey
        Shape::Mistaken { .. } => match crate::FileMark::of(&found.path) {
            crate::FileMark::Missing => return None,
            mark @ crate::FileMark::There { .. } => mark.hash(&mut hasher),
        },
        Shape::Folder => hash_folder(&found.path, &mut hasher).ok()?,
    }
    Some(hasher.finish())
}

/// Hash every file under `root` by its path below `root` and its bytes, in sorted order.
///
/// # Errors
///
/// The first file or folder that cannot be read now.
fn hash_folder(root: &Path, hasher: &mut DefaultHasher) -> io::Result<()> {
    let mut files = Vec::new();
    files_under(root, &mut files)?;
    files.sort();
    for path in files {
        path.strip_prefix(root).unwrap_or(&path).hash(hasher);
        fs::read(&path)?.hash(hasher);
    }
    Ok(())
}

/// Every file under `dir`, links to folders not followed.
///
/// # Errors
///
/// The first folder or entry that cannot be read now.
fn files_under(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        if meta.is_dir() {
            files_under(&path, files)?;
        } else if meta.is_file() {
            files.push(path);
        }
    }
    Ok(())
}

/// A watcher of resource folders on a service thread of its own.
#[derive(Debug)]
pub struct Watcher {
    events: Receiver<ResourceEvent>,
    /// The thread; none when the system refused it, and the watcher then reports nothing.
    service: Option<ServiceHandle>,
}

impl Watcher {
    /// Start watching the folders of `kinds`. The first survey is taken before this returns, so a change made right
    /// after it is seen.
    #[must_use]
    pub fn start(home: &Home, kinds: &[ResourceKind]) -> Watcher {
        Watcher::start_waking(home, kinds, Box::new(|| {}))
    }

    /// Start watching the folders of `kinds`, calling `wake` from the watcher's thread after each look that found a
    /// change: a window drains the events only in a frame, and an idle window draws no frame until it is woken.
    #[must_use]
    pub fn start_waking(home: &Home, kinds: &[ResourceKind], wake: Box<Wake>) -> Watcher {
        let (sender, events) = mpsc::channel();
        let home = home.clone();
        let kinds = kinds.to_vec();
        let first = Survey::of(&home, &kinds);
        let watching = Watching { home, kinds, sender, wake };
        let service = service(ServiceName::new("resource-watcher"), move |stop| watch(&watching, first, stop)).ok();
        Watcher { events, service }
    }

    /// Every event since the last drain, in the order seen. Never blocks.
    #[must_use]
    pub fn drain(&self) -> Vec<ResourceEvent> {
        self.events.try_iter().collect()
    }

    /// Stop the thread and wait for it to end. A watcher dropped without this stops the same way.
    pub fn stop(mut self) {
        if let Some(service) = self.service.take() {
            // A watcher that unwound or did not end in time has nothing left to report; its end is all that is asked.
            let _end = service.stop_and_join(STOP_WAIT);
        }
    }
}

/// What a watcher calls from its thread after a look that found a change.
pub type Wake = dyn Fn() + Send;

/// What the watcher thread holds.
struct Watching {
    home: Home,
    kinds: Vec<ResourceKind>,
    sender: Sender<ResourceEvent>,
    wake: Box<Wake>,
}

/// The watcher thread: a survey every [`WATCH_PACE`] until a stop is asked or the receiver is gone.
fn watch(watching: &Watching, first: Survey, stop: &ServiceStop) {
    let mut last = first;
    while stop.pause(WATCH_PACE) == Paused::Elapsed {
        let now = Survey::of(&watching.home, &watching.kinds);
        let events = last.changes_to(&now);
        let changed = !events.is_empty();
        for event in events {
            if watching.sender.send(event).is_err() {
                return;
            }
        }
        if changed {
            (watching.wake)();
        }
        last = now;
    }
}
