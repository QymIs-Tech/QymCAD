//! A small XML reader for the formats that are XML: 3MF, AMF and the package parts around them.
//!
//! These files are written by machines, and what they use of XML is small: elements, attributes in either quotes,
//! the five named entities and numeric ones, text, comments, processing instructions, a doctype, CDATA. Names are
//! compared by their local part, so `m:object` and `object` meet. The tree is built without recursion and freed
//! without recursion, and an element deeper than [`Limits::MAX_DEPTH_XML`] is refused, so a file of any depth cannot
//! run a stack out.

use qymcad_value::Limits;

/// An attribute of an element.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Attr {
    /// The local name.
    pub(crate) name: String,
    /// The value, entities decoded.
    pub(crate) value: String,
}

/// An element: its local name, its attributes, its children, and the text directly inside it.
#[derive(Debug, Default)]
pub(crate) struct XmlNode {
    /// The local name.
    pub(crate) name: String,
    /// The attributes.
    pub(crate) attrs: Vec<Attr>,
    /// The elements inside.
    pub(crate) children: Vec<XmlNode>,
    /// The text directly inside.
    pub(crate) text: String,
    /// The line of the file its opening tag stands on, from 1: a refusal says where to look.
    pub(crate) line: usize,
}

/// Why a document was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum XmlRefusal {
    /// Not well-formed enough to read.
    Malformed,
    /// An element sits deeper than [`Limits::MAX_DEPTH_XML`].
    TooDeep,
}

/// A tree of any depth is freed in a loop. Reported behaviour: freed by one nested call per level, a 3MF of 2,208
/// bytes nested 43,750 levels deep ran an import thread's 2 MB stack out.
impl Drop for XmlNode {
    fn drop(&mut self) {
        let mut rest = std::mem::take(&mut self.children);
        while let Some(mut node) = rest.pop() {
            rest.append(&mut node.children);
        }
    }
}

impl XmlNode {
    /// The value of the attribute of this local name.
    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.name == name).map(|a| a.value.as_str())
    }

    /// The first child of this name.
    pub(crate) fn child(&self, name: &str) -> Option<&XmlNode> {
        self.children.iter().find(|c| c.name == name)
    }

    /// Every child of this name.
    pub(crate) fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a XmlNode> + 'a {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// Every element under this one, at any depth, in document order.
    pub(crate) fn descendants(&self) -> Vec<&XmlNode> {
        let mut out = Vec::new();
        let mut stack: Vec<&XmlNode> = self.children.iter().rev().collect();
        while let Some(node) = stack.pop() {
            out.push(node);
            stack.extend(node.children.iter().rev());
        }
        out
    }
}

/// The local part of a name.
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// Text with its entities decoded; `None` for an entity that does not end or names no character.
fn unescape(s: &str) -> Option<String> {
    if !s.contains('&') {
        return Some(s.to_owned());
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(rest.get(..i)?);
        let end = rest.get(i..)?.find(';')? + i;
        let entity = rest.get(i + 1..end)?;
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                let code = if let Some(h) = entity.strip_prefix("#x").or_else(|| entity.strip_prefix("#X")) {
                    u32::from_str_radix(h, 16).ok()?
                } else {
                    entity.strip_prefix('#')?.parse().ok()?
                };
                out.push(char::from_u32(code)?);
            }
        }
        rest = rest.get(end + 1..)?;
    }
    out.push_str(rest);
    Some(out)
}

/// Text for an attribute or an element of an XML being written: the characters XML gives a meaning, as entities.
pub(crate) fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// The text from `from` to the first `what` after it, as a byte count past `from`.
fn find_from(text: &str, from: usize, what: &str) -> Option<usize> {
    text.get(from..)?.find(what)
}

/// A document parsed into its root element.
pub(crate) fn parse(text: &str) -> Result<XmlNode, XmlRefusal> {
    use XmlRefusal::Malformed;
    let b = text.as_bytes();
    let mut i = 0usize;
    // a holder for the root
    let mut stack: Vec<XmlNode> = vec![XmlNode::default()];
    let mut counted = 0usize;
    let mut line = 1usize;
    while let Some(&byte) = b.get(i) {
        if byte != b'<' {
            i = text_run(text, i, &mut stack)?;
            continue;
        }
        let rest = text.get(i..).ok_or(Malformed)?;
        match markup(rest, &mut stack)? {
            AtAngle::Read { length } => i += length,
            AtAngle::OpeningTag => {
                line += text.get(counted..i).ok_or(Malformed)?.matches('\n').count();
                counted = i;
                if stack.len() > Limits::MAX_DEPTH_XML {
                    return Err(XmlRefusal::TooDeep);
                }
                i = open_tag(text, TagAt { start: i, line }, &mut stack)?;
            }
        }
    }
    finish(stack)
}

/// A run of text from `i` up to the next `<`, its entities decoded into the open element; the place it ends.
fn text_run(text: &str, i: usize, stack: &mut [XmlNode]) -> Result<usize, XmlRefusal> {
    use XmlRefusal::Malformed;
    let end = find_from(text, i, "<").map_or(text.len(), |k| i + k);
    let t = unescape(text.get(i..end).ok_or(Malformed)?).ok_or(Malformed)?;
    stack.last_mut().ok_or(Malformed)?.text.push_str(&t);
    Ok(end)
}

/// What stands at a `<`: markup read to its end, or an opening tag.
enum AtAngle {
    /// Markup of `length` bytes, read.
    Read { length: usize },
    /// An opening tag, read by [`open_tag`].
    OpeningTag,
}

/// The markup at the start of `rest` that is no opening tag: a comment, CDATA (its text into the open element), a
/// processing instruction, a doctype, or a closing tag.
fn markup(rest: &str, stack: &mut Vec<XmlNode>) -> Result<AtAngle, XmlRefusal> {
    use XmlRefusal::Malformed;
    let length = if rest.starts_with("<!--") {
        rest.find("-->").ok_or(Malformed)? + 3
    } else if rest.starts_with("<![CDATA[") {
        let end = rest.find("]]>").ok_or(Malformed)?;
        stack.last_mut().ok_or(Malformed)?.text.push_str(rest.get(9..end).ok_or(Malformed)?);
        end + 3
    } else if rest.starts_with("<?") {
        rest.find("?>").ok_or(Malformed)? + 2
    } else if rest.starts_with("<!") {
        // a doctype; an internal subset with brackets of its own is not written by these formats
        rest.find('>').ok_or(Malformed)? + 1
    } else if rest.starts_with("</") {
        close_tag(rest, stack)?
    } else {
        return Ok(AtAngle::OpeningTag);
    };
    Ok(AtAngle::Read { length })
}

/// A closing tag at the start of `rest`: the open element popped and put into its parent; the tag's length.
fn close_tag(rest: &str, stack: &mut Vec<XmlNode>) -> Result<usize, XmlRefusal> {
    use XmlRefusal::Malformed;
    let end = rest.find('>').ok_or(Malformed)?;
    let name = local(rest.get(2..end).ok_or(Malformed)?.trim());
    let done = stack.pop().ok_or(Malformed)?;
    if done.name != name || stack.is_empty() {
        return Err(Malformed);
    }
    stack.last_mut().ok_or(Malformed)?.children.push(done);
    Ok(end + 1)
}

/// The root out of its holder: one element, nothing left open.
fn finish(mut stack: Vec<XmlNode>) -> Result<XmlNode, XmlRefusal> {
    use XmlRefusal::Malformed;
    let mut holder = stack.pop().ok_or(Malformed)?;
    if !stack.is_empty() || holder.children.len() != 1 {
        return Err(Malformed);
    }
    holder.children.pop().ok_or(Malformed)
}

/// Where an opening tag starts: its byte and its line.
#[derive(Clone, Copy)]
struct TagAt {
    start: usize,
    line: usize,
}

/// The place after the ASCII whitespace from `from` in `b`: the one skip of spaces of the readers of markup.
pub(crate) fn past_spaces(b: &[u8], from: usize) -> usize {
    let mut k = from;
    while b.get(k).is_some_and(u8::is_ascii_whitespace) {
        k += 1;
    }
    k
}

/// An opening tag: its name, then attributes up to `>` (the element stays open) or `/>` (it is closed at once).
/// Returns the place after the tag.
fn open_tag(text: &str, at: TagAt, stack: &mut Vec<XmlNode>) -> Result<usize, XmlRefusal> {
    use XmlRefusal::Malformed;
    let TagAt { start: i, line } = at;
    let b = text.as_bytes();
    let mut k = i + 1;
    while b.get(k).is_some_and(|c| !c.is_ascii_whitespace() && *c != b'>' && *c != b'/') {
        k += 1;
    }
    let name = local(text.get(i + 1..k).ok_or(Malformed)?).to_owned();
    // every field named: `XmlNode` has a `Drop` of its own, so `..Default::default()` cannot move out of it
    let mut node = XmlNode { name, attrs: Vec::new(), children: Vec::new(), text: String::new(), line };
    loop {
        k = past_spaces(b, k);
        match b.get(k).ok_or(Malformed)? {
            b'>' => {
                stack.push(node);
                return Ok(k + 1);
            }
            b'/' if b.get(k + 1) == Some(&b'>') => {
                stack.last_mut().ok_or(Malformed)?.children.push(node);
                return Ok(k + 2);
            }
            _ => {
                let read = attribute(text, k)?;
                node.attrs.push(read.attr);
                k = read.after;
            }
        }
    }
}

/// An attribute read, and the place after its closing quote.
struct AttrRead {
    attr: Attr,
    after: usize,
}

/// The attribute at `k`: its name up to `=`, its value in either quotes, entities decoded.
fn attribute(text: &str, k: usize) -> Result<AttrRead, XmlRefusal> {
    use XmlRefusal::Malformed;
    let b = text.as_bytes();
    let eq = find_from(text, k, "=").ok_or(Malformed)? + k;
    let attr_name = local(text.get(k..eq).ok_or(Malformed)?.trim()).to_owned();
    let q = past_spaces(b, eq + 1);
    let quote = *b.get(q).ok_or(Malformed)?;
    if quote != b'"' && quote != b'\'' {
        return Err(Malformed);
    }
    let close = find_from(text, q + 1, if quote == b'"' { "\"" } else { "'" }).ok_or(Malformed)? + q + 1;
    let value = unescape(text.get(q + 1..close).ok_or(Malformed)?).ok_or(Malformed)?;
    Ok(AttrRead { attr: Attr { name: attr_name, value }, after: close + 1 })
}

#[cfg(test)]
mod tests;
