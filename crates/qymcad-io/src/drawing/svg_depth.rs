//! How deep the elements of an SVG text nest, found by a scan of the bytes before the SVG library parses them.
//!
//! The library applies its depth limit only to the finished tree, and its XML parser builds that tree by recursion,
//! once per level, for the elements of an entity's text where the entity is used as well. Reported behaviour: 3,466
//! nested groups (a 24 KB file) ran a 2 MB stack out, the main thread's 8 MB 13,866, and the program died. So the
//! text is scanned first: it passes over what holds no element (comments, CDATA, processing instructions, quoted
//! attribute values where a `>` may stand) and reads the doctype's internal subset for its entities, as the parser
//! reads it, since the text of an entity is parsed where the entity is used.

use crate::xml::past_spaces;
use std::collections::HashMap;

/// How many entity expansions the parser nests inside one another: it refuses the file at the next one.
const ENTITY_LEVELS: usize = 10;

/// Whether an element of the XML text `b` sits deeper than `limit` below the outermost one.
pub(crate) fn deeper_than(b: &[u8], limit: usize) -> bool {
    Depth::default().reach(b, Scan { level: 0, stop: limit + 1 }) > limit + 1
}

/// How a scan runs: how many entity expansions its text sits in, and the reach it stops past.
#[derive(Clone, Copy)]
struct Scan {
    level: usize,
    stop: usize,
}

/// An entity expanded so many levels deep.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Expanded<'a> {
    name: &'a [u8],
    level: usize,
}

/// The entities of a text and the reach of each, measured once.
#[derive(Default)]
struct Depth<'a> {
    /// The text of each entity by its name; the first declaration of a name counts.
    entities: HashMap<&'a [u8], &'a [u8]>,
    /// The reach of an entity expanded so many levels deep.
    known: HashMap<Expanded<'a>, usize>,
}

/// Bytes searched for a marker.
#[derive(Clone, Copy)]
struct Hay<'a> {
    bytes: &'a [u8],
}

impl Hay<'_> {
    /// The place of the first `what`.
    fn find(self, what: &[u8]) -> Option<usize> {
        self.bytes.windows(what.len()).position(|w| w == what)
    }
}

impl<'a> Depth<'a> {
    /// How far the markup `b` reaches below where it stands: 1 for an element, 2 for one with an element inside it,
    /// and an entity used reaches as far as its text does from there.
    fn reach(&mut self, b: &'a [u8], scan: Scan) -> usize {
        let Scan { level, stop } = scan;
        let mut i = 0usize;
        let mut open = 0usize;
        let mut deepest = 0usize;
        while let Some(rest) = b.get(i..).filter(|r| !r.is_empty() && deepest <= stop) {
            let first = rest.first().copied().unwrap_or(0);
            if first == b'&' {
                match self.used_entity(rest, level) {
                    Some(used) => {
                        deepest = deepest.max(open + used.reach);
                        i += used.length;
                    }
                    None => i += 1,
                }
                continue;
            }
            if first != b'<' {
                i += 1;
                continue;
            }
            let skip = |end: &[u8]| Hay { bytes: rest }.find(end).map_or(rest.len(), |k| k + end.len());
            i += if rest.starts_with(b"<!--") {
                skip(b"-->")
            } else if rest.starts_with(b"<![CDATA[") {
                skip(b"]]>")
            } else if rest.starts_with(b"<?") {
                skip(b"?>")
            } else if level == 0 && rest.starts_with(b"<!DOCTYPE") {
                // a doctype stands before the outermost element only
                self.doctype(rest)
            } else if rest.starts_with(b"<!") {
                skip(b">")
            } else if rest.starts_with(b"</") {
                open = open.saturating_sub(1);
                skip(b">")
            } else {
                // an opening tag, to its `>` past quoted values
                deepest = deepest.max(open + 1);
                match opening_tag(rest) {
                    OpeningTag::Stays { length } => {
                        open += 1;
                        length
                    }
                    OpeningTag::SelfClosed { length } => length,
                    OpeningTag::Unended => rest.len(),
                }
            };
        }
        deepest
    }

    /// The entity reference at the start of `rest` (`&name;`), where it is one: its elements nest from here. The name
    /// ends at the `;`, looked for only as far as a name goes, so a text of many bare `&` is not read over and over.
    fn used_entity(&mut self, rest: &'a [u8], level: usize) -> Option<EntityUse> {
        let k = 1 + rest
            .get(1..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&c| c != b';' && c != b'&' && c != b'<' && !c.is_ascii_whitespace())
            .count();
        if rest.get(k) != Some(&b';') {
            return None;
        }
        let name = rest.get(1..k).unwrap_or_default();
        Some(EntityUse { length: k + 1, reach: self.entity(name, level) })
    }

    /// The reach of the entity `name` used `level` expansions deep: none past the nesting of expansions, for a name
    /// not declared, for the five names XML reads as characters, or for a character reference.
    fn entity(&mut self, name: &'a [u8], level: usize) -> usize {
        if level >= ENTITY_LEVELS || matches!(name, b"lt" | b"gt" | b"amp" | b"quot" | b"apos") {
            return 0;
        }
        let Some(&text) = self.entities.get(name) else { return 0 };
        let key = Expanded { name, level };
        if let Some(&r) = self.known.get(&key) {
            return r;
        }
        let r = self.reach(text, Scan { level: level + 1, stop: usize::MAX });
        self.known.insert(key, r);
        r
    }

    /// The doctype at the start of `b`; returns its length. Its internal subset is read as the parser reads it:
    /// comments, processing instructions, and ENTITY, ELEMENT, ATTLIST and NOTATION declarations. An entity with a
    /// quoted value is kept. Anything else ends the scan of the file: the parser refuses the file there.
    fn doctype(&mut self, b: &'a [u8]) -> usize {
        let mut i = match doctype_head(b) {
            DoctypeHead::Closed { length } => return length,
            DoctypeHead::Subset { from } => from,
        };
        loop {
            i = past_spaces(b, i);
            let rest = b.get(i..).unwrap_or_default();
            if rest.starts_with(b"<!ENTITY") {
                let Some(after) = self.entity_declaration(b, i) else { return b.len() };
                i = after;
            } else if rest.starts_with(b"<!--") {
                i = past(b, i, b"-->");
            } else if rest.starts_with(b"<?") {
                i = past(b, i, b"?>");
            } else if rest.starts_with(b"<!ELEMENT")
                || rest.starts_with(b"<!ATTLIST")
                || rest.starts_with(b"<!NOTATION")
            {
                i = past(b, i, b">");
            } else if rest.starts_with(b"]") {
                let after = past_spaces(b, i + 1);
                return if b.get(after) == Some(&b'>') { after + 1 } else { b.len() };
            } else {
                return b.len();
            }
        }
    }

    /// The ENTITY declaration at `i` of `b`: an entity with a quoted value kept (the first declaration of a name
    /// counts); the place after its `>`, or `None` where the text ends inside it.
    fn entity_declaration(&mut self, b: &'a [u8], i: usize) -> Option<usize> {
        let mut k = past_spaces(b, i + b"<!ENTITY".len());
        if b.get(k) == Some(&b'%') {
            k = past_spaces(b, k + 1);
        }
        let name_end = k + b
            .get(k..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&c| !c.is_ascii_whitespace() && c != b'"' && c != b'\'')
            .count();
        let name = b.get(k..name_end).unwrap_or_default();
        k = past_spaces(b, name_end);
        if let Some(q) = quoted(b, k) {
            self.entities.entry(name).or_insert(q.text);
            k = q.after;
        }
        loop {
            match b.get(k) {
                None => return None,
                Some(b'>') => return Some(k + 1),
                _ => k = quoted(b, k).map_or(k + 1, |q| q.after),
            }
        }
    }
}

/// How the head of a doctype ends: at its `>` with no internal subset, or at the `[` of one.
enum DoctypeHead {
    /// The doctype ends, `length` bytes long.
    Closed { length: usize },
    /// Its internal subset starts at `from`.
    Subset { from: usize },
}

/// The head of the doctype at the start of `b`, past its quoted literals.
fn doctype_head(b: &[u8]) -> DoctypeHead {
    let mut i = b"<!DOCTYPE".len();
    loop {
        match b.get(i) {
            None => return DoctypeHead::Closed { length: b.len() },
            Some(b'>') => return DoctypeHead::Closed { length: i + 1 },
            Some(b'[') => return DoctypeHead::Subset { from: i + 1 },
            _ => i = quoted(b, i).map_or(i + 1, |q| q.after),
        }
    }
}

/// The place after the first `what` from `i` of `b`, or the end of `b`.
fn past(b: &[u8], i: usize, what: &[u8]) -> usize {
    Hay { bytes: b.get(i..).unwrap_or_default() }.find(what).map_or(b.len(), |k| i + k + what.len())
}

/// The quoted literal at `i` of `b`, where one stands there: its text and the place after it.
fn quoted(b: &[u8], i: usize) -> Option<Quoted<'_>> {
    match b.get(i) {
        Some(&q) if q == b'"' || q == b'\'' => {
            let body = b.get(i + 1..).unwrap_or_default();
            body.iter()
                .position(|&c| c == q)
                .map(|k| Quoted { text: body.get(..k).unwrap_or_default(), after: i + k + 2 })
        }
        _ => None,
    }
}

/// An entity used in text: the length of its reference, and how far its text reaches.
struct EntityUse {
    length: usize,
    reach: usize,
}

/// An opening tag read to its `>` past quoted values.
enum OpeningTag {
    /// An element that stays open, the tag `length` bytes long.
    Stays { length: usize },
    /// An element closed by its own tag (`/>`), the tag `length` bytes long.
    SelfClosed { length: usize },
    /// A tag the text ends inside.
    Unended,
}

/// The opening tag at the start of `rest`.
fn opening_tag(rest: &[u8]) -> OpeningTag {
    let mut quote = 0u8;
    let end = rest.iter().enumerate().skip(1).find(|&(_, &c)| {
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
            false
        } else if c == b'"' || c == b'\'' {
            quote = c;
            false
        } else {
            c == b'>'
        }
    });
    match end {
        Some((k, _)) if rest.get(k - 1) == Some(&b'/') => OpeningTag::SelfClosed { length: k + 1 },
        Some((k, _)) => OpeningTag::Stays { length: k + 1 },
        None => OpeningTag::Unended,
    }
}

/// A quoted literal: its text and the place after its closing quote.
struct Quoted<'a> {
    text: &'a [u8],
    after: usize,
}
