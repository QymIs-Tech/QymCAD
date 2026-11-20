//! The cleaner: an SVG rewritten so it passes [`check_svg`], by removing exactly what the checker refuses plus the
//! junk editors leave (comments, declarations, export settings, the root's fixed size).
//!
//! Geometry and the view box are kept. What the cleaner cannot fix by removing (a view box that is not square, a
//! broken tag) is refused, never "repaired" by guessing.

use std::borrow::Cow;

use quick_xml::events::attributes::Attribute;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::QName;
use quick_xml::{Reader, Writer};

use super::rules::{AttributeText, attribute_fault, attribute_value, element_fault, predefined_entity};
use super::{SvgFault, SvgProblem, SvgUse, check_svg};

/// The SVG namespace, added to a root that lacks it.
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
/// The `XLink` namespace, added when a link uses it.
const XLINK_NAMESPACE: &str = "http://www.w3.org/1999/xlink";
/// Attributes of the root an editor writes and an icon must not carry: the size comes from the view box.
const ROOT_JUNK: &[&str] = &["id", "width", "height", "version"];
/// Style properties of one editor.
const EDITOR_STYLE: &[&str] = &["-inkscape-", "-sodipodi-", "inkscape-"];

/// Where the element being cleaned stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Root,
    Inner,
}

/// Whether a link to the `XLink` namespace is in the file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Links {
    Present,
    Absent,
}

/// Whether the cleaner removed or rewrote anything.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cleaning {
    Untouched,
    Changed,
}

/// Whether the root element has been met.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RootSeen {
    Not,
    Met,
}

/// An attribute with its value escaped for writing.
fn attribute(text: AttributeText<'_>) -> Attribute<'_> {
    let value = quick_xml::escape::escape(text.value).into_owned().into_bytes();
    Attribute { key: QName(text.key.as_bytes()), value: Cow::Owned(value) }
}

/// A style value without one editor's properties; none if nothing is left.
fn clean_style(value: &str) -> Option<String> {
    let kept: Vec<&str> = value
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .filter(|part| {
            let property = part.split(':').next().unwrap_or_default().trim().to_ascii_lowercase();
            !EDITOR_STYLE.iter().any(|prefix| property.starts_with(prefix))
        })
        .collect();
    (!kept.is_empty()).then(|| kept.join(";"))
}

/// The element with its refused and junk attributes removed; `changed` is set when anything was.
fn cleaned_start(
    start: &BytesStart<'_>,
    place: Place,
    links: Links,
    changed: &mut Cleaning,
) -> Result<BytesStart<'static>, SvgFault> {
    let mut cleaned = start.to_owned();
    cleaned.clear_attributes();
    let mut has_namespace = false;
    let mut has_xlink = false;
    for item in start.attributes() {
        let item = item.map_err(|_| SvgFault::NotXml)?;
        let key = String::from_utf8_lossy(item.key.as_ref()).into_owned();
        let value = attribute_value(&item).ok_or(SvgFault::NotXml)?;
        let lower = key.to_ascii_lowercase();
        let export = lower.starts_with("export-") || lower.contains(":export-");
        let root_junk = place == Place::Root && ROOT_JUNK.contains(&lower.as_str());
        if attribute_fault(AttributeText { key: &key, value: &value }).is_some() || export || root_junk {
            *changed = Cleaning::Changed;
        } else if lower.ends_with(":href") && lower != "xlink:href" {
            *changed = Cleaning::Changed;
            cleaned.push_attribute(attribute(AttributeText { key: "xlink:href", value: &value }));
        } else if lower == "style" && EDITOR_STYLE.iter().any(|prefix| value.to_ascii_lowercase().contains(prefix)) {
            *changed = Cleaning::Changed;
            if let Some(style) = clean_style(&value) {
                cleaned.push_attribute(attribute(AttributeText { key: "style", value: &style }));
            }
        } else {
            has_namespace |= lower == "xmlns";
            has_xlink |= lower == "xmlns:xlink";
            cleaned.push_attribute(attribute(AttributeText { key: &key, value: &value }));
        }
    }
    if place == Place::Root {
        if !has_namespace {
            *changed = Cleaning::Changed;
            cleaned.push_attribute(attribute(AttributeText { key: "xmlns", value: SVG_NAMESPACE }));
        }
        if links == Links::Present && !has_xlink {
            *changed = Cleaning::Changed;
            cleaned.push_attribute(attribute(AttributeText { key: "xmlns:xlink", value: XLINK_NAMESPACE }));
        }
    }
    Ok(cleaned)
}

/// Where an element opening at depth `open` stands; the root must be the one `<svg>`.
fn place_of(open: usize, name: &[u8], root_seen: &mut RootSeen) -> Result<Place, SvgFault> {
    if open > 0 {
        return Ok(Place::Inner);
    }
    if *root_seen == RootSeen::Met {
        return Err(SvgFault::MultipleRoots);
    }
    if name != b"svg" {
        return Err(SvgFault::RootNotSvg { found: String::from_utf8_lossy(name).into_owned() });
    }
    *root_seen = RootSeen::Met;
    Ok(Place::Root)
}

/// Clean an icon so it passes [`check_svg`] for [`SvgUse::Icon`].
///
/// # Errors
/// The [`SvgProblem`] the file still has after removal, or [`SvgFault::NeedsManualRepair`] when nothing was removed
/// and the file is still refused.
pub fn clean_svg(data: &[u8]) -> Result<Vec<u8>, SvgProblem> {
    let limit = SvgUse::Icon.max_bytes();
    if data.len() > limit {
        return Err(SvgProblem::at(data, 0, SvgFault::TooBig { limit }));
    }
    let source =
        std::str::from_utf8(data).map_err(|error| SvgProblem::at(data, error.valid_up_to(), SvgFault::NotUtf8))?;
    let links = if source.contains(":href") { Links::Present } else { Links::Absent };
    let mut reader = Reader::from_str(source);
    let mut writer = Writer::new(Vec::with_capacity(data.len()));
    let fail = |fault: SvgFault| SvgProblem::at(data, 0, fault);
    let mut cleaner = Cleaner { links, skipped: 0, open: 0, root_seen: RootSeen::Not, changed: Cleaning::Untouched };
    loop {
        let event = reader.read_event().map_err(|_| fail(SvgFault::NotXml))?;
        match cleaner.cleaned(event).map_err(fail)? {
            Out::Write(event) => writer.write_event(event).map_err(|_| fail(SvgFault::NotXml))?,
            Out::Drop => {}
            Out::End => break,
        }
    }
    if cleaner.root_seen == RootSeen::Not || cleaner.open != 0 || cleaner.skipped != 0 {
        return Err(fail(SvgFault::UnclosedRoot));
    }
    let mut out = writer.into_inner();
    if !out.ends_with(b"\n") {
        out.push(b'\n');
    }
    match check_svg(&out, SvgUse::Icon) {
        Ok(()) => Ok(out),
        Err(problem) if cleaner.changed == Cleaning::Changed => Err(problem),
        Err(problem) => Err(SvgProblem { fault: SvgFault::NeedsManualRepair, ..problem }),
    }
}

/// What the cleaner does with one event read.
enum Out<'a> {
    /// The event written, as read or cleaned.
    Write(Event<'a>),
    /// The event left out.
    Drop,
    /// The end of the file.
    End,
}

/// The walk of the cleaner: whether the file links, how deep it stands in an element left out, how many elements
/// are open, whether the root was met, and whether anything was taken out.
struct Cleaner {
    links: Links,
    skipped: usize,
    open: usize,
    root_seen: RootSeen,
    changed: Cleaning,
}

impl Cleaner {
    /// One event cleaned: an element the checker refuses left out with all it holds, the junk of editors left out,
    /// the rest written as it stands, its attributes cleaned.
    fn cleaned<'a>(&mut self, event: Event<'a>) -> Result<Out<'a>, SvgFault> {
        Ok(match event {
            Event::Start(_) if self.skipped > 0 => {
                self.skipped += 1;
                self.open += 1;
                Out::Drop
            }
            Event::Start(start) => {
                let place = place_of(self.open, start.name().as_ref(), &mut self.root_seen)?;
                self.open += 1;
                if refused(&start) {
                    self.skipped = 1;
                    self.changed = Cleaning::Changed;
                    Out::Drop
                } else {
                    Out::Write(Event::Start(cleaned_start(&start, place, self.links, &mut self.changed)?))
                }
            }
            Event::Empty(_) if self.skipped > 0 => Out::Drop,
            Event::Empty(empty) => {
                let place = place_of(self.open, empty.name().as_ref(), &mut self.root_seen)?;
                if refused(&empty) {
                    self.changed = Cleaning::Changed;
                    Out::Drop
                } else {
                    Out::Write(Event::Empty(cleaned_start(&empty, place, self.links, &mut self.changed)?))
                }
            }
            Event::End(end) => {
                self.open = self.open.checked_sub(1).ok_or(SvgFault::UnexpectedClose)?;
                if self.skipped > 0 {
                    self.skipped -= 1;
                    Out::Drop
                } else {
                    Out::Write(Event::End(end))
                }
            }
            Event::Text(text) if self.open == 0 => {
                let bytes: &[u8] = text.as_ref();
                if !bytes.iter().all(u8::is_ascii_whitespace) {
                    return Err(SvgFault::OutsideRoot);
                }
                self.changed = Cleaning::Changed;
                Out::Drop
            }
            Event::CData(_) | Event::GeneralRef(_) if self.open == 0 => return Err(SvgFault::OutsideRoot),
            Event::Decl(_) | Event::DocType(_) | Event::PI(_) | Event::Comment(_) => {
                self.changed = Cleaning::Changed;
                Out::Drop
            }
            Event::Eof => Out::End,
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) if self.skipped > 0 => Out::Drop,
            Event::GeneralRef(reference) => {
                if predefined_entity(reference.as_ref()) {
                    Out::Write(Event::GeneralRef(reference))
                } else {
                    self.changed = Cleaning::Changed;
                    Out::Drop
                }
            }
            other @ (Event::Text(_) | Event::CData(_)) => Out::Write(other),
        })
    }
}

/// Whether the checker refuses the element itself, whatever it holds.
fn refused(element: &BytesStart<'_>) -> bool {
    let name = String::from_utf8_lossy(element.name().as_ref()).into_owned();
    element_fault(&name).is_some()
}
