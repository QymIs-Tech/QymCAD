//! A 3MF OR AMF NESTED TOO DEEP IS REFUSED in the released words, and a tree of elements of any depth is freed without
//! running a thread's stack out. Reported behaviour: a 3MF of 2,208 bytes nested 43,750 levels deep ran an import
//! thread's 2 MB stack out, and the program died. Each check runs on a thread of the test, whose stack is 2 MB.

use qymcad_io::FormatId;
use qymcad_phrase::key;
use qymcad_value::Limits;

use super::{Entry, package, read, said};

/// Elements nested `depth` levels deep, the outermost named `root`.
fn nested(root: &str, depth: usize) -> String {
    format!("<?xml version=\"1.0\"?><{root}>{}{}</{root}>", "<a>".repeat(depth - 1), "</a>".repeat(depth - 1))
}

#[test]
fn an_amf_nested_fifty_thousand_levels_is_refused() {
    let limit = Limits::MAX_DEPTH_XML.to_string();
    assert_eq!(
        read(FormatId::Amf, nested("amf", 50_000).as_bytes()).err(),
        Some(said(key!("io-xml-too-deep"), &[&limit]))
    );
}

#[test]
fn a_3mf_nested_fifty_thousand_levels_is_refused() {
    let limit = Limits::MAX_DEPTH_XML.to_string();
    let p = package(&[Entry { name: "3D/3dmodel.model", text: &nested("model", 50_000) }]);
    assert_eq!(read(FormatId::ThreeMf, &p).err(), Some(said(key!("io-xml-too-deep"), &[&limit])));
}

/// THE LIMIT IS THE LAST DEPTH READ: a model exactly `MAX_DEPTH_XML` levels deep is read (and holds no mesh), one
/// level more is refused.
#[test]
fn the_limit_is_the_last_depth_read() {
    let at = |depth: usize| read(FormatId::Amf, nested("amf", depth).as_bytes()).err();
    assert_eq!(
        at(Limits::MAX_DEPTH_XML),
        Some(said(key!("io-amf-no-meshes"), &[])),
        "a document at the limit was refused"
    );
    assert!(
        at(Limits::MAX_DEPTH_XML + 1).is_some_and(|p| p != said(key!("io-amf-no-meshes"), &[])),
        "one level past the limit was read"
    );
}
