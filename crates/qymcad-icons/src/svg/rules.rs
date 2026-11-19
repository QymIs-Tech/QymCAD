//! The predicates of the SVG policy, asked by the checker (refuse) and the cleaner (remove) alike.

use std::borrow::Cow;

use quick_xml::events::attributes::Attribute;
use qymcad_scheme::Role;

use super::SvgFault;

/// The deepest nesting of `var()` inside a fallback that is followed. Ten is past any theme written by hand; a deeper
/// chain is built to make the resolver recurse.
const MAX_TOKEN_DEPTH: usize = 10;

/// Elements that run code, pull content from outside or carry metadata, by local name.
const FORBIDDEN_LOCAL: &[&str] =
    &["script", "foreignobject", "applet", "object", "embed", "iframe", "audio", "video", "metadata"];

/// Prefixes of editors' metadata elements and attributes.
const EDITOR_PREFIXES: &[&str] = &["sodipodi:", "inkscape:", "adobe:", "sketch:", "figma:"];

/// Prefixes of editors' metadata attributes besides [`EDITOR_PREFIXES`] (Illustrator's `i:` and `x:`).
const EDITOR_ATTRIBUTE_PREFIXES: &[&str] = &["i:", "x:"];

/// Whole qualified names of editors' metadata elements.
const EDITOR_ELEMENTS: &[&str] = &["rdf:rdf", "i:pgf", "x:xmpmeta"];

/// An attribute as written: its qualified name and its unescaped value.
#[derive(Clone, Copy)]
pub(crate) struct AttributeText<'a> {
    pub(crate) key: &'a str,
    pub(crate) value: &'a str,
}

/// Where a scan of colour tokens stands: the offset of its text in the outer text, and how deep in fallbacks.
#[derive(Clone, Copy)]
struct Scan {
    base: usize,
    depth: usize,
}

/// A fault and its byte offset in the text it was found in.
pub(crate) struct Located {
    pub(crate) offset: usize,
    pub(crate) fault: SvgFault,
}

/// Whether a qualified name is in a numbered namespace an exporter made up (`ns1:`, `ns42:`).
fn numbered_namespace(lower: &str) -> bool {
    lower
        .strip_prefix("ns")
        .and_then(|rest| rest.split_once(':'))
        .is_some_and(|parts| !parts.0.is_empty() && parts.0.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Why an element is refused, or none.
pub(crate) fn element_fault(qualified: &str) -> Option<SvgFault> {
    let lower = qualified.to_ascii_lowercase();
    let local = lower.rsplit(':').next().unwrap_or(&lower);
    if local == "image" {
        return Some(SvgFault::RasterImage);
    }
    let forbidden = FORBIDDEN_LOCAL.contains(&local)
        || EDITOR_PREFIXES.iter().any(|prefix| lower.starts_with(prefix))
        || numbered_namespace(&lower)
        || EDITOR_ELEMENTS.contains(&lower.as_str());
    forbidden.then(|| SvgFault::ForbiddenElement { name: qualified.to_owned() })
}

/// Whether a reference points outside the file: anything but a local fragment.
pub(crate) fn external_reference(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty() && !value.starts_with('#')
}

/// The byte offset of the first CSS `@import` or `url()` that points outside the file, or none.
pub(crate) fn external_css(value: &str) -> Option<usize> {
    let lower = value.to_ascii_lowercase();
    if let Some(index) = lower.find("@import") {
        return Some(index);
    }
    let mut cursor = 0;
    while let Some(relative) = lower[cursor..].find("url") {
        let start = cursor + relative;
        let after_word = start + 3;
        let spaces = lower[after_word..].len() - lower[after_word..].trim_start().len();
        let open_from = after_word + spaces;
        let Some(open) = lower[open_from..].find('(').map(|index| open_from + index) else {
            cursor = after_word;
            continue;
        };
        if !lower[after_word..open].chars().all(char::is_whitespace) {
            cursor = after_word;
            continue;
        }
        let raw = value[open + 1..].trim_start();
        let raw = raw.strip_prefix(['\'', '"']).unwrap_or(raw);
        if external_reference(raw) {
            return Some(start);
        }
        cursor = open + 1;
    }
    None
}

/// Why an attribute is refused, or none.
pub(crate) fn attribute_fault(attribute: AttributeText<'_>) -> Option<SvgFault> {
    let AttributeText { key, value } = attribute;
    let lower = key.to_ascii_lowercase();
    let handler =
        lower.strip_prefix("on").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphabetic()));
    if handler {
        return Some(SvgFault::EventHandler { name: key.to_owned() });
    }
    if lower == "xml:base" {
        return Some(SvgFault::XmlBase);
    }
    let href = lower == "href" || lower.ends_with(":href");
    if href && external_reference(value) {
        return Some(SvgFault::ExternalReference);
    }
    let editor = EDITOR_PREFIXES.iter().chain(EDITOR_ATTRIBUTE_PREFIXES).any(|prefix| lower.starts_with(prefix))
        || (numbered_namespace(&lower) && !href);
    if editor {
        return Some(SvgFault::EditorAttribute { name: key.to_owned() });
    }
    if lower.starts_with("xmlns:") && lower != "xmlns:xlink" {
        return Some(SvgFault::EditorNamespace { name: key.to_owned() });
    }
    if value.to_ascii_lowercase().contains("data:image/") {
        return Some(SvgFault::RasterImage);
    }
    external_css(value).map(|_| SvgFault::ExternalCss)
}

/// Whether a general reference is one XML defines without a declaration: a character reference or one of five.
pub(crate) fn predefined_entity(name: &[u8]) -> bool {
    name.starts_with(b"#") || [b"amp".as_slice(), b"lt", b"gt", b"quot", b"apos"].contains(&name)
}

/// The first colour-token fault in a text of CSS or an attribute value, with its offset in the text.
///
/// Every `var(--token, fallback)` must name a token of the program and give a fallback colour, so a theme draws
/// without the program's palette too.
pub(crate) fn token_fault(text: &str) -> Option<Located> {
    tokens_in(text, Scan { base: 0, depth: 0 })
}

/// [`token_fault`] of a fallback found `scan.base` bytes into the outer text, `scan.depth` levels down.
fn tokens_in(text: &str, scan: Scan) -> Option<Located> {
    let Scan { base, depth } = scan;
    if depth > MAX_TOKEN_DEPTH {
        return Some(Located { offset: base, fault: SvgFault::TokensTooDeep });
    }
    let mut cursor = 0;
    while let Some(relative) = text[cursor..].find("var(") {
        let start = cursor + relative;
        let inside_start = start + 4;
        let Some(end) = closing(text, inside_start) else {
            return Some(Located { offset: base + start, fault: SvgFault::TokenUnclosed });
        };
        let inside = &text[inside_start..end];
        let Some(parts) = inside.split_once(',') else {
            return Some(Located { offset: base + start, fault: SvgFault::TokenWithoutFallback });
        };
        let token = parts.0.trim();
        let fallback = parts.1.trim();
        if fallback.is_empty() {
            return Some(Located { offset: base + start, fault: SvgFault::TokenWithoutFallback });
        }
        let Some(name) = token.strip_prefix("--") else {
            return Some(Located { offset: base + start, fault: SvgFault::TokenNotDashed });
        };
        if Role::from_token(name).is_none() {
            return Some(Located { offset: base + start, fault: SvgFault::UnknownToken { token: token.to_owned() } });
        }
        if fallback.contains("var(") {
            let fallback_at = base + inside_start + inside.find(fallback).unwrap_or(0);
            if let Some(found) = tokens_in(fallback, Scan { base: fallback_at, depth: depth + 1 }) {
                return Some(found);
            }
        }
        cursor = end + 1;
    }
    None
}

/// The byte offset of the parenthesis that closes one opened just before `from`, or none.
pub(crate) fn closing(text: &str, from: usize) -> Option<usize> {
    let mut nesting = 0usize;
    for (index, character) in text[from..].char_indices() {
        match character {
            '(' => nesting += 1,
            ')' if nesting == 0 => return Some(from + index),
            ')' => nesting -= 1,
            _ => {}
        }
    }
    None
}

/// The text of an attribute as written, its escapes of the five predefined entities resolved and nothing else changed:
/// no line break or tab of it turned into a space, as the attribute normalisation of the XML reader would, so a check
/// and a cleaning read the value the file holds. `None` for bytes that are no UTF-8 or an escape that is no entity.
pub(crate) fn attribute_value<'a>(attribute: &'a Attribute<'_>) -> Option<Cow<'a, str>> {
    let raw = std::str::from_utf8(&attribute.value).ok()?;
    quick_xml::escape::unescape(raw).ok()
}
