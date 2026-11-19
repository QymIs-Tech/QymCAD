//! The emphasis inside a line of an article: `**bold**`, `*italic*`, `` `code` `` and `[a link](target)`. Inside code
//! nothing is emphasis and nothing is a link: articles about formulas write square brackets and asterisks there as
//! they stand.

use crate::{Face, Link, Slant, Span, SpanLook, Weight};

/// A link found in a line: its text, its target, and how many characters it took.
struct InlineLink {
    text: String,
    target: String,
    length: usize,
}

/// The spans of a line.
pub(crate) fn spans(line: &str) -> Vec<Span> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut current = String::new();
    let mut look = SpanLook::default();
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        let prose = look.face == Face::Prose;
        if prose
            && c == '['
            && let Some(link) = link_at(&chars, at)
        {
            flush(&mut current, look, &mut out);
            out.push(Span { text: link.text, look, link: Some(Link::of(&link.target)) });
            at += link.length;
        } else if c == '`' {
            flush(&mut current, look, &mut out);
            look.face = if prose { Face::Code } else { Face::Prose };
            at += 1;
        } else if prose && c == '*' && chars.get(at + 1) == Some(&'*') {
            flush(&mut current, look, &mut out);
            look.weight = if look.weight == Weight::Bold { Weight::Regular } else { Weight::Bold };
            at += 2;
        } else if prose && c == '*' {
            flush(&mut current, look, &mut out);
            look.slant = if look.slant == Slant::Italic { Slant::Upright } else { Slant::Italic };
            at += 1;
        } else {
            current.push(c);
            at += 1;
        }
    }
    flush(&mut current, look, &mut out);
    out
}

/// The text collected so far as a span of `look`, when there is any.
fn flush(current: &mut String, look: SpanLook, out: &mut Vec<Span>) {
    if !current.is_empty() {
        out.push(Span { text: std::mem::take(current), look, link: None });
    }
}

/// A link `[text](target)` starting at `at`. The text holds no `[`: a nested bracket is not a link, and saying so
/// is easier than finding an article with half a line eaten.
fn link_at(chars: &[char], at: usize) -> Option<InlineLink> {
    let close = at + 1 + chars.get(at + 1..)?.iter().position(|c| *c == ']')?;
    if chars.get(close + 1) != Some(&'(') {
        return None;
    }
    let end = close + 2 + chars.get(close + 2..)?.iter().position(|c| *c == ')')?;
    let text: String = chars.get(at + 1..close)?.iter().collect();
    let target: String = chars.get(close + 2..end)?.iter().collect();
    if text.is_empty() || target.is_empty() || text.contains('[') {
        return None;
    }
    Some(InlineLink { text, target, length: end + 1 - at })
}
