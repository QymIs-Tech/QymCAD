//! "Report a problem": what the person writes, what travels with it, and the address of the prefilled issue form.
//!
//! There is no network here. Sending straight to a tracker needs a token, and a token in the binary of an open program
//! is extracted in a minute and used in the owner's name. So the program does the half a person cannot: it fills the
//! form in advance through the address (the tracker reads its issue form's fields from the query string) and gathers
//! the files into one folder, ready to drag in.
//!
//! The document is never attached by default: an issue is public for ever and a model is the person's own work.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use qymcad_home::{Folder, Home, Refusal, UnixSecs, write_atomically};
use qymcad_phrase::{Phrase, key};

use crate::block::DiagnosticBlock;

/// The new-issue address of the public tracker. The field names of the query are the ids of `bug.yml`.
pub const ISSUES_NEW: &str = "https://github.com/QymIs-Tech/QymCAD/issues/new";
/// The most characters of the first line of what happened taken as the issue title.
const TITLE_CHARS: usize = 80;
/// The characters taken off the end of the body per round while it is over budget: small enough to keep most of the
/// text, large enough that a 6000-character budget is met in a few dozen rounds.
const TRIM_STEP: usize = 64;

/// What may travel with a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Attachment {
    /// A picture of the window.
    Screenshot,
    /// The build and the machine.
    Environment,
    /// The newest crash file.
    LastCrash,
    /// The document itself: off unless the person ticks it.
    Document,
}

/// What the person typed and what is to travel with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProblemDraft {
    /// What happened.
    pub what: String,
    /// What was expected.
    pub expected: String,
    /// How to repeat it.
    pub steps: String,
    /// The attachments ticked.
    pub attach: BTreeSet<Attachment>,
}

impl Default for ProblemDraft {
    fn default() -> ProblemDraft {
        ProblemDraft {
            what: String::new(),
            expected: String::new(),
            steps: String::new(),
            attach: [Attachment::Screenshot, Attachment::Environment, Attachment::LastCrash].into_iter().collect(),
        }
    }
}

/// How many characters the address may carry, counted encoded. Servers and browsers start refusing near eight
/// thousand, and a refusal looks like "the button does nothing"; percent-encoding can triple a Cyrillic sentence, so
/// the budget is on the encoded length and the rest stays in the gathered file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UrlBudget {
    /// The most encoded characters of the body.
    pub encoded_chars: usize,
}

impl Default for UrlBudget {
    fn default() -> UrlBudget {
        UrlBudget { encoded_chars: 6000 }
    }
}

/// The prefilled address of the issue form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssueUrl(pub String);

/// The upper-case hexadecimal digit of a nibble (`0..=15`); the high bits of a larger number are ignored.
fn hex_digit(nibble: u8) -> char {
    char::from_digit(u32::from(nibble & 0x0F), 16).map_or('0', |digit| digit.to_ascii_uppercase())
}

/// Percent-encoding: everything not unreserved becomes `%XX`, the one rule right in every part of an address.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 4);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(hex_digit(byte >> 4));
            out.push(hex_digit(byte & 0x0F));
        }
    }
    out
}

/// The whole report as text: what the person said, then, if ticked, what the machine was.
#[must_use]
pub fn report_text(draft: &ProblemDraft, block: &DiagnosticBlock) -> String {
    let mut out = vec![format!("## What happened\n{}\n\n", draft.what.trim())];
    if !draft.expected.trim().is_empty() {
        out.push(format!("## What was expected\n{}\n\n", draft.expected.trim()));
    }
    if !draft.steps.trim().is_empty() {
        out.push(format!("## Steps\n{}\n\n", draft.steps.trim()));
    }
    if draft.attach.contains(&Attachment::Environment) {
        out.push(format!("## Environment\n```\n{}```\n", block.text()));
    }
    out.concat()
}

/// The address of the issue form with the title and the body filled in, the body cut by whole characters until its
/// encoded length fits the budget (a letter cut in half gives an address nothing can read).
#[must_use]
pub fn issue_url(draft: &ProblemDraft, block: &DiagnosticBlock, budget: UrlBudget) -> IssueUrl {
    let title: String = draft.what.trim().lines().next().unwrap_or_default().chars().take(TITLE_CHARS).collect();
    let mut body = report_text(draft, block);
    while encode(&body).len() > budget.encoded_chars {
        let keep = body.chars().count().saturating_sub(TRIM_STEP);
        if keep == 0 {
            body.clear();
            break;
        }
        body = body.chars().take(keep).collect();
    }
    IssueUrl(format!("{ISSUES_NEW}?template=bug.yml&title={}&what-happened={}", encode(&title), encode(&body)))
}

/// What the program holds to attach.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReportSources {
    /// A picture of the window, PNG.
    pub screenshot: Option<Vec<u8>>,
    /// The newest crash file.
    pub last_crash: Option<PathBuf>,
    /// The saved document.
    pub document: Option<PathBuf>,
}

/// The folder the files were gathered into, and what could not be gathered.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportFolder {
    /// The folder.
    pub folder: PathBuf,
    /// One phrase for every attachment ticked and not gathered. A report with three files of four beats none.
    pub missing: Vec<Phrase>,
}

/// The phrase of an attachment that could not be gathered.
fn missing(what: Attachment) -> Phrase {
    Phrase::new(match what {
        Attachment::Screenshot => key!("report-missing-screenshot"),
        Attachment::Environment => key!("report-missing-environment"),
        Attachment::LastCrash => key!("report-missing-crash"),
        Attachment::Document => key!("report-missing-document"),
    })
}

/// A file to copy into the report folder.
struct Gather<'a> {
    source: &'a Path,
    folder: &'a Path,
}

/// Copy a file into the folder under its own name.
fn copy_into(gather: &Gather<'_>) -> Result<(), Refusal> {
    let source = gather.source;
    let name = source.file_name().map_or_else(|| PathBuf::from("attachment"), PathBuf::from);
    let bytes = std::fs::read(source).map_err(|_| Refusal::failed_at(Phrase::new(key!("report-not-read")), source))?;
    write_atomically(&gather.folder.join(name), &bytes)
}

/// Gather the report and its attachments into `reports/report_<seconds>` of `home`.
///
/// # Errors
/// A refusal when nothing was typed about what happened, or when the folder or the report text cannot be written.
/// An attachment that fails is named in [`ReportFolder::missing`] instead.
pub fn collect_report(
    home: &Home,
    draft: &ProblemDraft,
    block: &DiagnosticBlock,
    sources: &ReportSources,
) -> Result<ReportFolder, Refusal> {
    if draft.what.trim().is_empty() {
        return Err(Refusal::new(Phrase::new(key!("report-need-what"))));
    }
    let folder = home.folder(Folder::Reports).join(format!("report_{}", UnixSecs::now().0));
    std::fs::create_dir_all(&folder)
        .map_err(|_| Refusal::failed_at(Phrase::new(key!("report-folder-not-made")), &folder))?;
    write_atomically(&folder.join("report.md"), report_text(draft, block).as_bytes())?;
    let mut missed = Vec::new();
    for attachment in &draft.attach {
        let gathered = match attachment {
            Attachment::Environment => write_atomically(&folder.join("environment.txt"), block.text().as_bytes()),
            Attachment::Screenshot => match &sources.screenshot {
                Some(png) => write_atomically(&folder.join("screenshot.png"), png),
                None => Err(Refusal::new(missing(*attachment))),
            },
            Attachment::LastCrash => match &sources.last_crash {
                Some(file) => copy_into(&Gather { source: file, folder: &folder }),
                None => Err(Refusal::new(missing(*attachment))),
            },
            Attachment::Document => match &sources.document {
                Some(file) => copy_into(&Gather { source: file, folder: &folder }),
                None => Err(Refusal::new(missing(*attachment))),
            },
        };
        if gathered.is_err() {
            missed.push(missing(*attachment));
        }
    }
    Ok(ReportFolder { folder, missing: missed })
}
