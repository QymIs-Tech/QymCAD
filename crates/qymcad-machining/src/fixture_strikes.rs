//! WHAT THE CLAMP IN HAND WOULD BE STRUCK BY, before Enter: the operations of its setup whose paths strike it, read
//! through the one check of a path ([`crate::clash_view::clashes_seen`]) with the clamp standing where the section
//! will keep it - so the count before Enter is the mark of the rows after it. The one job owned here: that count, in
//! words for the plate of the tool.

use qymcad_cam::ClashKind;
use qymcad_ops::DerivedFacts;
use qymcad_phrase::{Arg, Notice, Phrase, Tone, key};

use crate::clash_view::{ClashRead, clashes_seen, unchecked_said};
use crate::derived::Seen;
use crate::kept::OwnSection;
use crate::kit::Flying;
use crate::named::worked_named;
use crate::setup_bodies::{BodiesOf, HandClamp};
use crate::surfaces::FinestCuts;

/// What the count reads: the section and its side files, the seat of derived values and the machine of the setup.
#[derive(Clone, Copy)]
pub(crate) struct StrikesRead<'a> {
    /// The section and its side files.
    pub(crate) of: BodiesOf<'a>,
    /// The section of the machining: the keys of its paths.
    pub(crate) own: &'a OwnSection,
    /// The seat of derived values.
    pub(crate) facts: &'a dyn DerivedFacts,
    /// The machine of the setup.
    pub(crate) flying: &'a Flying,
}

/// The operations a clamp is struck by.
enum Strikes {
    /// A path, a part or a copy is still being made.
    Counting,
    /// The names of the operations, as their rows name them.
    Counted(Vec<Phrase>),
    /// None is known to strike it, and a path was not checked, for this reason.
    Unchecked(Phrase),
}

/// WHAT THE PLATE OF THE TOOL SAYS OF THE CLAMP IN HAND `hand`: how many operations of its setup strike it and which,
/// a warning; that none does; that a path was not checked, a warning; or that they are being checked.
pub(crate) fn strikes_said(hand: HandClamp, read: StrikesRead<'_>) -> Notice {
    match strikes_of(hand, read) {
        Strikes::Counting => Notice { tone: Tone::Info, phrase: Phrase::new(key!("cam-fixture-strikes-counting")) },
        Strikes::Unchecked(why) => Notice { tone: Tone::Warning, phrase: unchecked_said(why) },
        Strikes::Counted(names) if names.is_empty() => {
            Notice { tone: Tone::Info, phrase: Phrase::new(key!("cam-fixture-strikes-none")) }
        }
        Strikes::Counted(names) => Notice {
            tone: Tone::Warning,
            phrase: Phrase::new(key!("cam-fixture-strikes"))
                .with("n", Arg::count(names.len()))
                .with("operations", Arg::List(names.into_iter().map(|name| Arg::Phrase(Box::new(name))).collect())),
        },
    }
}

/// The operations of the setup of `hand` whose paths strike a clamp with `hand` put; a part struck is not the clamp's.
fn strikes_of(hand: HandClamp, read: StrikesRead<'_>) -> Strikes {
    let section = read.of.held;
    let paths = read.own.paths_of(read.of);
    let finest = FinestCuts::of(section);
    let (mut names, mut unchecked) = (Vec::new(), None);
    for named in worked_named(section, hand.fixture.setup) {
        let Ok(at) = paths.at(named.entry) else { continue };
        let found = match at.seen(read.facts) {
            Seen::Ready(found) => found,
            Seen::Waiting => return Strikes::Counting,
            Seen::Refused(_) => continue,
        };
        let ask = ClashRead { of: read.of, finest: &finest, facts: read.facts, flying: read.flying, hand: Some(hand) };
        match clashes_seen(&at, &found, ask) {
            Seen::Ready(clashes) if clashes.found.iter().any(|run| on_clamp(run.kind)) => names.push(named.name),
            Seen::Ready(_) => {}
            Seen::Refused(why) => unchecked = Some(why),
            Seen::Waiting => return Strikes::Counting,
        }
    }
    match unchecked {
        Some(why) if names.is_empty() => Strikes::Unchecked(why),
        Some(_) | None => Strikes::Counted(names),
    }
}

/// Whether `kind` is a clamp struck.
fn on_clamp(kind: ClashKind) -> bool {
    match kind {
        ClashKind::CutterInFixture
        | ClashKind::RapidInFixture
        | ClashKind::HolderInFixture
        | ClashKind::SpindleInFixture => true,
        ClashKind::HolderInPart | ClashKind::ShankInPart | ClashKind::SpindleInPart => false,
    }
}
