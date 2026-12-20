//! THE RECORDS OF THE LIBRARIES OF THE SHELF: every cutter and every material a person has, each with the library it
//! stands in and its names as shown. The one job owned here: the libraries read into one list of records, and the key
//! a record is chosen by on a bar - by its library and its key in it, so a library put on the shelf or taken off
//! between two frames never turns a choice into another record.

use qymcad_cam::LibraryRecord;
use qymcad_home::ResourceId;
use qymcad_math::Fnv128;
use qymcad_phrase::{Arg, DisplayName, Phrase, key};
use qymcad_tool::{ChoiceKey, LiveChoice, ShelfDoor};
use qymcad_tooling::{Library, Shelvable};

/// The beginning of the key of a record of a library: the digest of its library and its key follows.
const SHELVED: &str = "lib-";

/// A record of a library of the shelf.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shelved<R> {
    /// Which it is.
    pub(crate) from: LibraryRecord,
    /// The record.
    pub(crate) record: R,
    /// Its name as shown.
    pub(crate) name: DisplayName,
    /// The name of its library as shown.
    pub(crate) library: DisplayName,
}

impl<R> Shelved<R> {
    /// The record as a choice of a bar: by its name and its library.
    pub(crate) fn choice(&self) -> Option<LiveChoice> {
        let name = Phrase::new(key!("cam-tool-of-library"))
            .with("name", Arg::from(self.name.clone()))
            .with("library", Arg::from(self.library.clone()));
        Some(LiveChoice { key: shelved_key(&self.from)?, name: DisplayName::Made(name) })
    }
}

/// THE KEY OF THE CHOICE OF THE RECORD `from` on a bar: a digest of the library and the key, as an id of a library may
/// hold what no code does.
pub(crate) fn shelved_key(from: &LibraryRecord) -> Option<ChoiceKey> {
    digest_key(SHELVED, digest_of(from))
}

/// THE KEY OF A CHOICE `begun` FOLLOWED BY `digest` in hex: what a bar lists a thing by whose name holds what no code
/// does.
pub(crate) fn digest_key(begun: &str, digest: u128) -> Option<ChoiceKey> {
    ChoiceKey::new(&format!("{begun}{digest:032x}")).ok()
}

/// The digest of the id `id`.
pub(crate) fn id_digest(id: &ResourceId) -> u128 {
    let mut digest = Fnv128::new();
    digest.bytes(id.as_str().as_bytes());
    digest.value()
}

/// THE NUMBER THE ROWS OF THE RECORD `from` ARE TOLD BY in the window of the libraries: the low half of its digest, so
/// a field left for another record still names the one it is of.
pub(crate) fn record_number(from: &LibraryRecord) -> u64 {
    low_half(digest_of(from))
}

/// THE NUMBER THE CARD OF THE FILE `id` IS TOLD BY in the window of the libraries, as [`record_number`] tells a record:
/// the low half of the digest of the id, so a field left by a click that adds, deletes or sorts files still names it.
pub(crate) fn file_number(id: &ResourceId) -> u64 {
    low_half(id_digest(id))
}

/// The low half of `digest`.
fn low_half(digest: u128) -> u64 {
    u64::try_from(digest & u128::from(u64::MAX)).unwrap_or_default()
}

/// The digest of the library and the key of `from`.
fn digest_of(from: &LibraryRecord) -> u128 {
    let mut digest = Fnv128::new();
    digest.bytes(from.library.as_str().as_bytes());
    // no id holds a line break, so the two texts run together in one way only
    digest.bytes(b"\n");
    digest.bytes(from.key.as_bytes());
    digest.value()
}

/// EVERY RECORD OF A KIND OF THE SHELF, library by library in the order of each.
pub(crate) fn shelved<R: Shelvable>(shelves: &dyn ShelfDoor) -> Vec<Shelved<R>> {
    let mut all = Vec::new();
    for library in libraries::<R>(shelves) {
        all.extend(library.records().iter().map(|entry| Shelved {
            from: LibraryRecord { library: library.id().clone(), key: entry.key.clone() },
            record: entry.record.clone(),
            name: entry.shown(),
            library: library.shown(),
        }));
    }
    all
}

/// EVERY LIBRARY OF A KIND OF THE SHELF, as the shelf read it when it was loaded: nothing is read again.
pub(crate) fn libraries<R: Shelvable>(shelves: &dyn ShelfDoor) -> impl Iterator<Item = &Library<R>> {
    shelves.items(R::KIND).iter().filter_map(|item| item.read.of::<Library<R>>())
}

/// The record of `all` chosen by `key`.
pub(crate) fn chosen_of<R>(all: Vec<Shelved<R>>, key: &ChoiceKey) -> Option<Shelved<R>> {
    all.into_iter().find(|one| shelved_key(&one.from).as_ref() == Some(key))
}
