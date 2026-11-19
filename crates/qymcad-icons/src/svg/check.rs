//! The checker: an SVG passes or is refused with the fault and its place in the file.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::rules::{
    AttributeText, attribute_fault, attribute_value, element_fault, external_css, predefined_entity, token_fault,
};
use super::{SvgFault, SvgProblem, SvgUse};

/// The aspect ratio an icon's view box may be off square: 5 %, past the rounding an editor leaves in a square
/// artboard.
const SQUARE_SLACK: f32 = 0.05;

/// The view box of the root, as written, and where.
struct ViewBox {
    text: String,
    offset: usize,
}

/// What the walk of the elements has found so far.
#[derive(Default)]
struct Walk {
    root_found: bool,
    view_box: Option<ViewBox>,
    /// The depth of the content of an open `<style>`, while one is open.
    style_depth: Option<usize>,
}

/// The byte offset of `fragment` at or after `from` in `data`, or `from`.
fn offset_of(data: &[u8], from: usize, fragment: &[u8]) -> usize {
    if fragment.is_empty() {
        return from;
    }
    data.get(from..)
        .and_then(|tail| tail.windows(fragment.len()).position(|window| window == fragment))
        .map_or(from, |found| from + found)
}

/// The offset of the first byte of an attribute's value: past the first quote from the attribute's name at `name`.
fn value_start(data: &[u8], name: usize) -> usize {
    data.get(name..)
        .and_then(|tail| tail.iter().position(|byte| *byte == b'"' || *byte == b'\''))
        .map_or(name, |quote| name + quote + 1)
}

/// A position of the reader as a byte offset.
fn position(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// Check an SVG against the policy of its use.
///
/// # Errors
/// The [`SvgProblem`] of the first fault found, with its line and column.
pub fn check_svg(data: &[u8], usage: SvgUse) -> Result<(), SvgProblem> {
    let limit = usage.max_bytes();
    if data.len() > limit {
        return Err(SvgProblem::at(data, 0, SvgFault::TooBig { limit }));
    }
    let text =
        std::str::from_utf8(data).map_err(|error| SvgProblem::at(data, error.valid_up_to(), SvgFault::NotUtf8))?;
    if let Some(offset) = data.iter().position(|byte| *byte == 0) {
        return Err(SvgProblem::at(data, offset, SvgFault::NulByte));
    }
    if let Some(offset) = text.to_ascii_lowercase().find("javascript:") {
        return Err(SvgProblem::at(data, offset, SvgFault::Script));
    }
    let mut reader = Reader::from_str(text);
    reader.config_mut().check_end_names = true;
    let mut depth = 0usize;
    let mut walk = Walk::default();
    let mut root_closed = false;
    loop {
        let event_start = position(reader.buffer_position());
        let event = reader
            .read_event()
            .map_err(|_| SvgProblem::at(data, position(reader.error_position()), SvgFault::NotXml))?;
        match event {
            Event::Start(element) => {
                element_rules(data, event_start, &element, depth, &mut walk)?;
                depth += 1;
            }
            Event::Empty(element) => {
                element_rules(data, event_start, &element, depth, &mut walk)?;
                root_closed |= depth == 0;
            }
            Event::End(_) => {
                if depth == 0 {
                    return Err(SvgProblem::at(data, event_start, SvgFault::UnexpectedClose));
                }
                if walk.style_depth == Some(depth) {
                    walk.style_depth = None;
                }
                depth -= 1;
                root_closed |= depth == 0;
            }
            Event::Text(content) => {
                let bytes: &[u8] = content.as_ref();
                if depth == 0 && !bytes.iter().all(u8::is_ascii_whitespace) {
                    return Err(SvgProblem::at(data, event_start, SvgFault::OutsideRoot));
                }
                if walk.style_depth.is_some() {
                    let decoded =
                        content.xml11_content().map_err(|_| SvgProblem::at(data, event_start, SvgFault::NotXml))?;
                    style_rules(data, event_start, &decoded, usage)?;
                }
            }
            Event::CData(content) => {
                if depth == 0 {
                    return Err(SvgProblem::at(data, event_start, SvgFault::OutsideRoot));
                }
                if walk.style_depth.is_some() {
                    let style = std::str::from_utf8(content.as_ref())
                        .map_err(|_| SvgProblem::at(data, event_start, SvgFault::NotUtf8))?;
                    style_rules(data, event_start, style, usage)?;
                }
            }
            Event::GeneralRef(reference) => {
                if depth == 0 {
                    return Err(SvgProblem::at(data, event_start, SvgFault::OutsideRoot));
                }
                if !predefined_entity(reference.as_ref()) {
                    return Err(SvgProblem::at(data, event_start, SvgFault::UndeclaredEntity));
                }
            }
            Event::DocType(_) => return Err(SvgProblem::at(data, event_start, SvgFault::Doctype)),
            Event::PI(_) => return Err(SvgProblem::at(data, event_start, SvgFault::ProcessingInstruction)),
            Event::Comment(_) | Event::Decl(_) => {}
            Event::Eof => break,
        }
    }
    if !walk.root_found {
        return Err(SvgProblem::at(data, 0, SvgFault::MissingRoot));
    }
    if depth != 0 || !root_closed {
        return Err(SvgProblem::at(data, data.len(), SvgFault::UnclosedRoot));
    }
    view_box_rules(data, walk.view_box, usage)?;
    // Colour variables may stand in any presentation attribute (`fill="var(...)"`, `stop-color="var(...)"`), not only
    // in `style`; one pass over the whole text covers them all. Under the 512 KiB limit it takes under 0.2 ms.
    if usage == SvgUse::Icon
        && let Some(found) = token_fault(text)
    {
        return Err(SvgProblem::at(data, found.offset, found.fault));
    }
    Ok(())
}

/// The rules of the text of a `<style>`.
fn style_rules(data: &[u8], base: usize, style: &str, usage: SvgUse) -> Result<(), SvgProblem> {
    if let Some(offset) = external_css(style) {
        return Err(SvgProblem::at(data, base + offset, SvgFault::ExternalCss));
    }
    if usage == SvgUse::Icon
        && let Some(found) = token_fault(style)
    {
        return Err(SvgProblem::at(data, base + found.offset, found.fault));
    }
    Ok(())
}

/// The rules of one element and its attributes.
fn element_rules(
    data: &[u8],
    event_start: usize,
    element: &BytesStart<'_>,
    depth: usize,
    walk: &mut Walk,
) -> Result<(), SvgProblem> {
    let qualified = String::from_utf8_lossy(element.name().as_ref()).into_owned();
    let local = String::from_utf8_lossy(element.local_name().as_ref()).to_ascii_lowercase();
    if depth == 0 {
        if walk.root_found {
            return Err(SvgProblem::at(data, event_start, SvgFault::MultipleRoots));
        }
        if local != "svg" {
            return Err(SvgProblem::at(data, event_start, SvgFault::RootNotSvg { found: qualified }));
        }
        walk.root_found = true;
    }
    if let Some(fault) = element_fault(&qualified) {
        return Err(SvgProblem::at(data, event_start, fault));
    }
    if local == "style" {
        walk.style_depth = Some(depth + 1);
    }
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| SvgProblem::at(data, event_start, SvgFault::NotXml))?;
        let key = String::from_utf8_lossy(attribute.key.as_ref()).into_owned();
        let value = attribute_value(&attribute).ok_or_else(|| SvgProblem::at(data, event_start, SvgFault::NotXml))?;
        let at = offset_of(data, event_start, key.as_bytes());
        if let Some(fault) = attribute_fault(AttributeText { key: &key, value: &value }) {
            // An outside reference in CSS is placed where it stands in the value, as in a `<style>`, not at the
            // attribute: the value starts past the quote after the name, and the offset holds while no entity
            // stands before the reference.
            let at = match external_css(&value).filter(|_| fault == SvgFault::ExternalCss) {
                Some(inside) => value_start(data, at) + inside,
                None => at,
            };
            return Err(SvgProblem::at(data, at, fault));
        }
        if depth == 0 && key.eq_ignore_ascii_case("viewbox") {
            walk.view_box = Some(ViewBox { text: value.into_owned(), offset: at });
        }
    }
    Ok(())
}

/// The rules of the root's view box: four finite numbers, a positive size, square for an icon.
fn view_box_rules(data: &[u8], view_box: Option<ViewBox>, usage: SvgUse) -> Result<(), SvgProblem> {
    let Some(view_box) = view_box else {
        return Err(SvgProblem::at(data, 0, SvgFault::MissingViewBox));
    };
    let numbers: Vec<f32> = view_box
        .text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|part| !part.is_empty())
        .map_while(|part| part.parse::<f32>().ok().filter(|number| number.is_finite()))
        .collect();
    let [_, _, width, height] = numbers[..] else {
        return Err(SvgProblem::at(data, view_box.offset, SvgFault::BadViewBox));
    };
    if width <= 0.0 || height <= 0.0 {
        return Err(SvgProblem::at(data, view_box.offset, SvgFault::EmptyViewBox));
    }
    if usage == SvgUse::Icon && ((width / height) - 1.0).abs() > SQUARE_SLACK {
        return Err(SvgProblem::at(data, view_box.offset, SvgFault::NotSquare));
    }
    Ok(())
}
