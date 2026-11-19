//! The problem form's address, the cases `tests/form.rs` does not hold: each kind of character comes out of the
//! address exactly as a query needs it (unreserved as it is, a space, the reserved `&=#`, a two-byte letter as two
//! escapes, a new line escaped); a long Russian text is cut to an address that opens and still begins with what was
//! written; and by default the environment travels and the document does not.
//!
//! A module of `tests/form.rs` (`#[path = "form/form_more.rs"] mod form_more;`): it calls that file's `query`,
//! `decode` and `block`, not copies of them.

use qymcad_diag::{Attachment, ProblemDraft, UrlBudget, issue_url, report_text};

use super::{block, decode, query};

/// Letters from code points: U+0430..U+044F is the Russian lower-case alphabet, which percent-encoding triples.
fn letters(points: std::ops::RangeInclusive<u32>) -> String {
    points.filter_map(char::from_u32).collect()
}

/// What a person typed as the first line and how the title of the address must carry it.
struct EncodeRow {
    typed: String,
    encoded: &'static str,
}

fn url_of(what: &str) -> String {
    issue_url(&ProblemDraft { what: what.to_owned(), ..ProblemDraft::default() }, &block(), UrlBudget::default()).0
}

#[test]
fn every_kind_of_character_comes_out_of_the_address_as_a_query_needs_it() {
    let rows = [
        EncodeRow { typed: "a-b_c.d~e".to_owned(), encoded: "a-b_c.d~e" },
        EncodeRow { typed: "a b".to_owned(), encoded: "a%20b" },
        EncodeRow { typed: "a&b=c#d".to_owned(), encoded: "a%26b%3Dc%23d" },
        EncodeRow { typed: letters(0x0434..=0x0434) + &letters(0x0430..=0x0430), encoded: "%D0%B4%D0%B0" },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        let fields = query(&url_of(&row.typed));
        let title = fields.iter().find(|field| field.name == "title").map(|field| field.value.as_str());
        if title != Some(row.encoded) {
            failures.push(format!("{:?}: title {title:?}, want {:?}", row.typed, row.encoded));
        }
    }
    let fields = query(&url_of("line\nline"));
    let body = fields.iter().find(|field| field.name == "what-happened").map(|field| field.value.clone());
    let body = body.unwrap_or_default();
    if body.contains('\n') || !body.contains("line%0Aline") {
        failures.push(format!("a new line is not escaped in the body: {body:?}"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_long_russian_text_is_cut_to_an_address_that_opens_and_still_begins_with_what_was_written() {
    let alphabet = letters(0x0430..=0x044F);
    let url = url_of(&format!("{alphabet} ").repeat(400));
    assert!(url.len() < 8000, "the address came out {} characters long and will not open", url.len());
    let fields = query(&url);
    let body = fields.iter().find(|field| field.name == "what-happened").map(|field| field.value.clone());
    let body = body.unwrap_or_default();
    assert!(decode(&body).is_some(), "the body was cut through a letter");
    // the first three letters, U+0430 U+0431 U+0432, two bytes each
    let head = &body[..body.len().min(200)];
    assert!(body.contains("%D0%B0%D0%B1%D0%B2"), "the beginning did not survive the cut: {head}");
}

#[test]
fn by_default_the_environment_travels_and_the_document_does_not_and_the_text_says_only_what_is_ticked() {
    let mut draft = ProblemDraft { what: "the fillet does not take".to_owned(), ..ProblemDraft::default() };
    assert!(draft.attach.contains(&Attachment::Environment), "the environment carries nothing personal, yet unticked");
    assert!(!draft.attach.contains(&Attachment::Document), "the document would travel to a public tracker unasked");
    let with = report_text(&draft, &block());
    assert!(with.contains("## Environment") && with.contains("QymCAD "), "ticked and not in the text:\n{with}");
    draft.attach.remove(&Attachment::Environment);
    let without = report_text(&draft, &block());
    assert!(!without.contains("## Environment"), "the environment travelled unticked:\n{without}");
    assert!(without.contains("the fillet does not take"), "what the person wrote was lost:\n{without}");
}
