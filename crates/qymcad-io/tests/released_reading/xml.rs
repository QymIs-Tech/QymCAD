//! THE MARKUP OF 3MF AND AMF reads as written - a prefix dropped from a name, single quotes, named and numeric
//! entities, CDATA, a comment and a declaration passed over - and broken markup is refused: the probes of the
//! released XML reader, through the AMF reader.

use qymcad_io::FormatId;
use qymcad_phrase::key;

use super::{Number, name, read, said};

#[test]
fn the_markup_reads_as_written() {
    let vertex = |x: &str, y: &str| {
        format!("<a:vertex><a:coordinates><a:x>{x}</a:x><a:y>{y}</a:y><a:z>0</a:z></a:coordinates></a:vertex>")
    };
    let text = format!(
        "<?xml version=\"1.0\"?>\n<!-- a comment -->\n<!DOCTYPE amf>\n<a:amf unit='inch' xmlns:a=\"urn:x\">\n <a:object id=\"1\"><a:metadata type=\"name\">a &amp; b &#x41;&#66;</a:metadata><a:mesh><a:vertices>{}{}{}</a:vertices><a:volume><a:triangle><a:v1>0</a:v1><a:v2>1</a:v2><a:v3>2</a:v3></a:triangle></a:volume></a:mesh></a:object>\n</a:amf>",
        vertex(" 1.5 ", "0"),
        vertex("0", "<![CDATA[2]]>"),
        vertex("0", "0")
    );
    let back = read(FormatId::Amf, text.as_bytes()).expect("the markup reads");
    assert_eq!(name(&back[0]), "a & b AB", "named and numeric entities");
    let v = back[0].piece.mesh.vertices();
    assert!(v[0].x.same_as(1.5 * 25.4), "a number with spaces round it, in the unit of single quotes: {:?}", v[0]);
    assert!(v[1].y.same_as(2.0 * 25.4), "CDATA kept as it is: {:?}", v[1]);
}

#[test]
fn broken_markup_is_refused() {
    for bad in ["<amf><b></amf>", "<amf>", "<amf x=1/>", "not xml", "<amf/><b/>", "<amf x=\"&nope;\"/>"] {
        assert_eq!(
            read(FormatId::Amf, bad.as_bytes()).err(),
            Some(said(key!("io-amf-not-amf"), &[])),
            "{bad:?} was read"
        );
    }
}
