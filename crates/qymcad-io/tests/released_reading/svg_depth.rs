//! AN SVG NESTED DEEPER THAN THE SVG LIBRARY ALLOWS IS REFUSED BEFORE IT IS PARSED.
//!
//! The library refuses a node more than 1024 levels below the outermost element, but only after its XML parser has
//! parsed the whole text - recursing once per level, through the text of an entity where it is used as well - and
//! 3,466 nested groups (a 24 KB file) ran an import thread's 2 MB stack out: the program died. The text is scanned for
//! its depth first, with the library's own rule and number. The checks run on a thread with the 2 MB stack of the
//! program's import threads.

use std::fmt::Write as _;

use qymcad_io::FormatId;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_value::Limits;

/// The drawing `bytes`, read on a worker of the thread budget, where the window reads an SVG: a
/// thread with the 2 MB stack of a thread the program starts. The count of its curves, or the words of its refusal.
fn read_on_an_import_thread(bytes: Vec<u8>) -> Result<usize, Phrase> {
    let pool = qymcad_threads::ThreadPool::start(qymcad_threads::ThreadCount::new(1)).expect("the pool starts");
    let job = move || crate::drawing::read(FormatId::Svg, &bytes).map(|d| d.curves.len());
    match pool.budget().run(job).wait(std::time::Duration::from_secs(600)) {
        qymcad_threads::Taken::Done(answer) => answer,
        qymcad_threads::Taken::Pending
        | qymcad_threads::Taken::Panicked
        | qymcad_threads::Taken::Dropped
        | qymcad_threads::Taken::Gone => panic!("the import thread did not come back"),
    }
}

/// A drawing whose innermost element - a short line - sits `depth` levels below the outermost `<svg>` (at 0).
fn nested(depth: usize) -> String {
    let groups = depth - 1;
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10mm\" height=\"10mm\" viewBox=\"0 0 10 10\">{}<path d=\"M 1 1 \
         L 9 1\" stroke=\"black\"/>{}</svg>",
        "<g>".repeat(groups),
        "</g>".repeat(groups)
    )
}

/// `text` as a gzip stream - what an `.svgz` is - its deflate stream taken out of a zip archive: compressed for real,
/// so not one `<g>` of the text is left to be seen in the bytes.
fn gzip(text: &[u8]) -> Vec<u8> {
    use std::io::{Read, Write};
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("drawing.svg", options).expect("an entry");
    zip.write_all(text).expect("compressed");
    let mut archive = zip::ZipArchive::new(zip.finish().expect("an archive")).expect("read back");
    let mut entry = archive.by_index_raw(0).expect("the entry");
    let crc = entry.crc32();
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    entry.read_to_end(&mut out).expect("the deflate stream");
    assert!(!out.windows(3).any(|w| w == b"<g>"), "the drawing is not compressed: its groups are seen in the bytes");
    out.extend(crc.to_le_bytes());
    out.extend(u32::try_from(text.len()).expect("a small drawing").to_le_bytes());
    out
}

fn too_deep() -> Result<usize, Phrase> {
    Err(Phrase::new(key!("io-svg-too-deep")).with("v", Arg::Text(Limits::MAX_DEPTH_SVG.to_string())))
}

#[test]
fn a_drawing_nested_five_thousand_levels_is_refused() {
    let got = read_on_an_import_thread(nested(5_000).into_bytes());
    assert_eq!(got, too_deep(), "a drawing 5,000 levels deep was not refused before parsing");
}

#[test]
fn a_compressed_drawing_is_scanned_as_it_is_read() {
    let got = read_on_an_import_thread(gzip(nested(5_000).as_bytes()));
    assert_eq!(got, too_deep(), "an .svgz 5,000 levels deep was not refused before parsing");
}

/// THE LIMIT IS THE LIBRARY'S: an element at depth 1024 is read, one at 1025 is refused here.
#[test]
fn the_limit_is_the_librarys() {
    let at = read_on_an_import_thread(nested(Limits::MAX_DEPTH_SVG).into_bytes());
    assert!(at.as_ref().is_ok_and(|n| *n > 0), "a line at depth {} did not come in: {at:?}", Limits::MAX_DEPTH_SVG);
    let past = read_on_an_import_thread(nested(Limits::MAX_DEPTH_SVG + 1).into_bytes());
    assert_eq!(past, too_deep(), "a line one level past the limit was not refused");
}

/// NOTHING BUT ELEMENTS COUNTS: a doctype whose subset holds a `>`, a comment, a CDATA section and a quoted value with a
/// `>` in them, before the groups. Taken for markup, any one of them would put the line past the limit.
#[test]
fn comments_cdata_doctype_and_quotes_do_not_count() {
    let decoys = concat!(
        "<!-- a > <g> -->",
        "<style><![CDATA[ a > <g> ]]></style>",
        "<path d=\"M 1 2 L 9 2\" stroke=\"black\" data-note=\"a > b\"/>"
    );
    let text = |depth: usize| {
        let body = nested(depth).replacen("viewBox=\"0 0 10 10\">", &format!("viewBox=\"0 0 10 10\">{decoys}"), 1);
        format!("<?xml version=\"1.0\"?><!DOCTYPE svg [ <!ENTITY e \"a > <g>\"> ]>{body}")
    };
    let at = read_on_an_import_thread(text(Limits::MAX_DEPTH_SVG).into_bytes());
    assert!(
        at.as_ref().is_ok_and(|n| *n >= 2),
        "a drawing at the limit with decoys was refused or lost a line: {at:?}"
    );
    let past = read_on_an_import_thread(text(Limits::MAX_DEPTH_SVG + 1).into_bytes());
    assert_eq!(past, too_deep(), "a drawing past the limit with decoys was not refused");
}

/// A chain of entities: how many, and how many groups each nests.
#[derive(Clone, Copy)]
struct Chain {
    links: usize,
    per: usize,
}

/// A doctype whose entities nest `per` groups each, every one using the next, `links` of them; the drawing uses the
/// first, so its line sits `links * per + 1` levels deep, though the body has one element in it.
fn chained(chain: Chain) -> String {
    let Chain { links, per } = chain;
    let mut subset = String::new();
    for k in 0..links {
        let inner =
            if k + 1 < links { format!("&e{};", k + 1) } else { "<path d='M 1 1 L 9 1' stroke='black'/>".to_owned() };
        let _ = write!(subset, "<!ENTITY e{k} \"{}{inner}{}\">", "<g>".repeat(per), "</g>".repeat(per));
    }
    format!(
        "<?xml version=\"1.0\"?><!DOCTYPE svg [{subset}]><svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10mm\" \
         height=\"10mm\" viewBox=\"0 0 10 10\">&e0;</svg>"
    )
}

/// THE TEXT OF AN ENTITY NESTS WHERE IT IS USED: ten entities of 400 groups each put a line 4,001 levels deep.
#[test]
fn groups_inside_entities_count_where_they_are_used() {
    let got = read_on_an_import_thread(chained(Chain { links: 10, per: 400 }).into_bytes());
    assert_eq!(got, too_deep(), "a drawing nested 4,001 levels through its entities was not refused");
}

/// THE LIMIT HOLDS THROUGH ENTITIES TOO: 3 entities of 341 groups put the line at depth 1024 - read; one group more in
/// the body puts it at 1025 - refused.
#[test]
fn the_limit_through_entities_is_the_librarys() {
    let at = read_on_an_import_thread(chained(Chain { links: 3, per: 341 }).into_bytes());
    assert!(at.as_ref().is_ok_and(|n| *n > 0), "a line at depth 1024 through entities did not come in: {at:?}");
    let past =
        read_on_an_import_thread(chained(Chain { links: 3, per: 341 }).replace("&e0;", "<g>&e0;</g>").into_bytes());
    assert_eq!(past, too_deep(), "a line at depth 1025 through entities was not refused");
}

/// A `[` OR `]` INSIDE THE DOCTYPE'S DECLARATIONS DOES NOT END OR PROLONG IT.
#[test]
fn brackets_inside_the_doctype_do_not_hide_the_body() {
    let body = nested(5_000);
    for subset in ["<!ENTITY x \"[\">", "<!-- [ -->", "<?pi [ ?>", "<!ENTITY y ']>'>"] {
        let text = format!("<?xml version=\"1.0\"?><!DOCTYPE svg [{subset}]>{body}");
        let got = read_on_an_import_thread(text.into_bytes());
        assert_eq!(got, too_deep(), "a deep body after the doctype [{subset}] was not refused");
    }
}

/// THE FIVE NAMES XML READS AS CHARACTERS stay characters: a doctype declaring `lt` as 1,100 nested groups does not
/// nest them where `&lt;` stands - the drawing is read.
#[test]
fn a_predefined_name_redeclared_stays_a_character() {
    let text = format!(
        "<?xml version=\"1.0\"?><!DOCTYPE svg [<!ENTITY lt \"{}{}\">]><svg xmlns=\"http://www.w3.org/2000/svg\" \
         width=\"10mm\" height=\"10mm\" viewBox=\"0 0 10 10\"><desc>a &lt; b</desc><path d=\"M 1 1 L 9 1\" \
         stroke=\"black\"/></svg>",
        "<g>".repeat(1_100),
        "</g>".repeat(1_100)
    );
    let got = read_on_an_import_thread(text.into_bytes());
    assert!(got.as_ref().is_ok_and(|n| *n > 0), "a drawing using `&lt;` as a character was refused: {got:?}");
}
