//! The address of the problem form over generated texts and every set of attachments: every field the address fills
//! is a field of the tracker's form, the template it names is there, the address is plain ASCII with every value
//! encoded, the values decode to the title and to a whole-character beginning of the report within the budget, the
//! environment travels exactly when ticked, and the document is never ticked by itself.

use std::collections::BTreeSet;
use std::path::Path;

use proptest::prelude::*;
use qymcad_diag::{
    Attachment, BuildStamp, DiagnosticBlock, ISSUES_NEW, OsLine, ProblemDraft, UrlBudget, issue_url, report_text,
};

#[path = "form/form_more.rs"]
mod form_more;

/// The tracker's issue form, beside the program in the repository.
fn form_file(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/ISSUE_TEMPLATE").join(name)
}

/// The ids of the fields of a form, as its `id:` lines name them.
fn form_ids(text: &str) -> BTreeSet<String> {
    text.lines().filter_map(|line| line.trim().strip_prefix("id: ")).map(|id| id.trim().to_owned()).collect()
}

/// A percent-encoded value decoded; none for a broken escape or bytes that are not UTF-8.
fn decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = std::str::from_utf8(bytes.get(at + 1..at + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The query of an address as name and raw value, in order.
struct Field {
    name: String,
    value: String,
}

fn query(url: &str) -> Vec<Field> {
    let (_, query) = url.split_once('?').expect("a query");
    query
        .split('&')
        .map(|pair| {
            let (name, value) = pair.split_once('=').expect("name=value");
            Field { name: name.to_owned(), value: value.to_owned() }
        })
        .collect()
}

fn block() -> DiagnosticBlock {
    DiagnosticBlock::new(BuildStamp::of_this_build(), OsLine::new("Testix 1 (linux x86_64)"))
}

/// Text a person types: letters of several scripts, spaces, new lines, and every character an address reserves.
fn typed() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![
            "[a-zA-Z0-9 ]{1,8}",
            "[а-яА-ЯёЁ ]{1,8}",
            "[&=?#%+/;:@ ]{1,3}",
            Just("\n".to_owned()),
            Just("\r\n".to_owned()),
            "\\PC{1,4}",
        ],
        0..400,
    )
    .prop_map(|parts| parts.concat())
}

#[test]
fn every_field_the_address_fills_is_a_field_of_the_form_it_names() {
    let url = issue_url(
        &ProblemDraft { what: "it broke".to_owned(), ..ProblemDraft::default() },
        &block(),
        UrlBudget::default(),
    )
    .0;
    assert!(url.starts_with(&format!("{ISSUES_NEW}?")), "{url}");
    let fields = query(&url);
    let template = fields.iter().find(|field| field.name == "template").expect("the address names its form");
    let form =
        std::fs::read_to_string(form_file(&template.value)).expect("the form the address names is in the repository");
    let ids = form_ids(&form);
    for field in fields.iter().filter(|field| !["template", "title"].contains(&field.name.as_str())) {
        assert!(ids.contains(&field.name), "the address fills {:?}, the form has {ids:?}", field.name);
    }
}

#[test]
fn the_document_is_never_ticked_by_itself_and_the_environment_travels_exactly_when_ticked() {
    assert!(!ProblemDraft::default().attach.contains(&Attachment::Document));
    let all = [Attachment::Screenshot, Attachment::Environment, Attachment::LastCrash, Attachment::Document];
    for mask in 0u8..16 {
        let attach: BTreeSet<Attachment> =
            all.iter().enumerate().filter(|(n, _)| mask & (1 << n) != 0).map(|(_, a)| *a).collect();
        let ticked = attach.contains(&Attachment::Environment);
        let draft = ProblemDraft { what: "it broke".to_owned(), attach, ..ProblemDraft::default() };
        let text = report_text(&draft, &block());
        assert_eq!(text.contains("## Environment"), ticked, "mask {mask:04b}");
        assert_eq!(text.contains("System: "), ticked, "mask {mask:04b}: the machine travelled unticked");
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    #[test]
    fn every_typed_text_is_encoded_and_decodes_to_its_title_and_a_whole_beginning_of_the_report_within_budget(
        what in typed(),
        expected in typed(),
        steps in typed(),
        budget in 0usize..8000,
        environment in prop::bool::ANY,
    ) {
        let mut draft = ProblemDraft { what, expected, steps, ..ProblemDraft::default() };
        if !environment {
            draft.attach.remove(&Attachment::Environment);
        }
        let budget = UrlBudget { encoded_chars: budget };
        let url = issue_url(&draft, &block(), budget).0;
        prop_assert!(url.is_ascii(), "raw letters in the address");
        prop_assert!(!url.contains(' ') && !url.contains('\n') && !url.contains('#'), "a raw reserved character");
        let fields = query(&url);
        let names: Vec<&str> = fields.iter().map(|field| field.name.as_str()).collect();
        prop_assert_eq!(names, vec!["template", "title", "what-happened"], "a value broke the query apart");
        let title = decode(&fields[1].value).expect("the title decodes");
        let want_title: String = draft.what.trim().lines().next().unwrap_or_default().chars().take(80).collect();
        prop_assert_eq!(title, want_title);
        let body = decode(&fields[2].value).expect("the body decodes to whole characters");
        prop_assert!(fields[2].value.len() <= budget.encoded_chars, "over budget: {}", fields[2].value.len());
        prop_assert!(report_text(&draft, &block()).starts_with(&body), "the body is not a beginning of the report");
    }
}
