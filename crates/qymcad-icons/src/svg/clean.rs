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
    let mut skipped = 0usize;
    let mut open = 0usize;
    let mut root_seen = RootSeen::Not;
    let mut changed = Cleaning::Untouched;
    loop {
        let event = reader.read_event().map_err(|_| fail(SvgFault::NotXml))?;
        let written = match event {
            Event::Start(_) if skipped > 0 => {
                skipped += 1;
                open += 1;
                None
            }
            Event::Start(start) => {
                let place = place_of(open, start.name().as_ref(), &mut root_seen).map_err(fail)?;
                open += 1;
                let name = String::from_utf8_lossy(start.name().as_ref()).into_owned();
                if element_fault(&name).is_some() {
                    skipped = 1;
                    changed = Cleaning::Changed;
                    None
                } else {
                    Some(Event::Start(cleaned_start(&start, place, links, &mut changed).map_err(fail)?))
                }
            }
            Event::Empty(_) if skipped > 0 => None,
            Event::Empty(empty) => {
                let place = place_of(open, empty.name().as_ref(), &mut root_seen).map_err(fail)?;
                let name = String::from_utf8_lossy(empty.name().as_ref()).into_owned();
                if element_fault(&name).is_some() {
                    changed = Cleaning::Changed;
                    None
                } else {
                    Some(Event::Empty(cleaned_start(&empty, place, links, &mut changed).map_err(fail)?))
                }
            }
            Event::End(end) => {
                open = open.checked_sub(1).ok_or_else(|| fail(SvgFault::UnexpectedClose))?;
                if skipped > 0 {
                    skipped -= 1;
                    None
                } else {
                    Some(Event::End(end))
                }
            }
            Event::Text(text) if open == 0 => {
                let bytes: &[u8] = text.as_ref();
                if !bytes.iter().all(u8::is_ascii_whitespace) {
                    return Err(fail(SvgFault::OutsideRoot));
                }
                changed = Cleaning::Changed;
                None
            }
            Event::CData(_) | Event::GeneralRef(_) if open == 0 => return Err(fail(SvgFault::OutsideRoot)),
            Event::Decl(_) | Event::DocType(_) | Event::PI(_) | Event::Comment(_) => {
                changed = Cleaning::Changed;
                None
            }
            Event::Eof => break,
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) if skipped > 0 => None,
            Event::GeneralRef(reference) => {
                if predefined_entity(reference.as_ref()) {
                    Some(Event::GeneralRef(reference))
                } else {
                    changed = Cleaning::Changed;
                    None
                }
            }
            other @ (Event::Text(_) | Event::CData(_)) => Some(other),
        };
        if let Some(event) = written {
            writer.write_event(event).map_err(|_| fail(SvgFault::NotXml))?;
        }
    }
    if root_seen == RootSeen::Not || open != 0 || skipped != 0 {
        return Err(fail(SvgFault::UnclosedRoot));
    }
    let mut cleaned = writer.into_inner();
    if !cleaned.ends_with(b"\n") {
        cleaned.push(b'\n');
    }
    match check_svg(&cleaned, SvgUse::Icon) {
        Ok(()) => Ok(cleaned),
        Err(problem) if changed == Cleaning::Changed => Err(problem),
        Err(problem) => Err(SvgProblem { fault: SvgFault::NeedsManualRepair, ..problem }),
    }
}
