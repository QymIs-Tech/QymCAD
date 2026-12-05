//! The help the program ships is complete in every language: the same articles as English and no other, every picture
//! a PNG big enough to be made out, every web link encrypted, and the registered sections in their reading order.

use std::collections::BTreeSet;

use qymcad_help::{ArticleId, HelpIndex, HelpLanguage, Image, Link, Presence, SectionId};
use qymcad_phrase::LanguageCode;

use crate::{every_article, sections, spans_of};

/// The smallest picture an article may show, by each side: a shot of a side panel is 300 x 420, a scene is wide.
const LEAST: PictureSize = PictureSize { width: 240, height: 200 };

/// The smallest area of a picture, pixels: 240 x 400, so a picture small on both sides at once is refused.
const LEAST_AREA: u64 = 96_000;

/// The ids of the articles written in `language` itself, the English ones it falls back to left out.
fn own_ids(help: &HelpIndex, language: &HelpLanguage) -> BTreeSet<ArticleId> {
    help.every_article(language)
        .into_iter()
        .filter(|entry| entry.presence == Presence::Own)
        .map(|entry| entry.id)
        .collect()
}

/// Every language of the shipped help holds the English set of articles, no fewer and no more: a missing translation
/// is seen at the build, not when the article reaches the site; an article English lacks has no reference to be read
/// against.
#[test]
fn every_language_holds_the_english_articles_and_no_other() {
    let help = HelpIndex::embedded();
    let english = help.language(&[LanguageCode::english()]);
    let reference = own_ids(&help, &english);
    let mut wrong: Vec<String> = Vec::new();
    for language in help.languages() {
        let own = own_ids(&help, &language);
        for id in reference.difference(&own) {
            wrong.push(format!("{}: lacks {}", language.as_str(), id.as_str()));
        }
        for id in own.difference(&reference) {
            wrong.push(format!("{}: has {}, which English lacks", language.as_str(), id.as_str()));
        }
    }
    assert!(wrong.is_empty(), "{} articles:\n{}", wrong.len(), wrong.join("\n"));
}

/// Every picture and every frame of every animation the help holds is a PNG of a size that can be made out: each side
/// at least 240 x 200 and the area at least 96 000 pixels. "The file exists" lets a truncated write, an empty file or
/// a placeholder through, and the window shows an empty space.
#[test]
fn every_picture_of_the_help_is_a_png_big_enough_to_be_made_out() {
    let help = HelpIndex::embedded();
    let paths = help.images();
    assert!(paths.len() > 10, "suspiciously few pictures in the help: {}", paths.len());
    let mut wrong: Vec<String> = Vec::new();
    for path in &paths {
        let files: Vec<&[u8]> = match help.image(path) {
            Some(Image::Still { bytes }) => vec![bytes],
            Some(Image::Frames { frames }) => frames,
            None => {
                wrong.push(format!("{}: listed, and neither a picture nor a folder of frames", path.as_str()));
                continue;
            }
        };
        for (frame, bytes) in files.iter().enumerate() {
            let Some(size) = png_size(bytes) else {
                wrong.push(format!("{} (frame {frame}): not a PNG", path.as_str()));
                continue;
            };
            let area = u64::from(size.width) * u64::from(size.height);
            if size.width < LEAST.width || size.height < LEAST.height || area < LEAST_AREA {
                wrong.push(format!("{} (frame {frame}): {}x{} is too small", path.as_str(), size.width, size.height));
            }
        }
    }
    assert!(wrong.is_empty(), "{} pictures:\n{}", wrong.len(), wrong.join("\n"));
}

/// No article of any language links to the web unencrypted: the help does not teach a habit the program would refuse
/// itself.
#[test]
fn no_article_links_to_the_web_unencrypted() {
    let help = HelpIndex::embedded();
    let mut wrong: Vec<String> = Vec::new();
    for text in every_article(&help) {
        let blocks = qymcad_help::parse(&text.markdown);
        for span in spans_of(&blocks) {
            if let Some(Link::Web(target)) = &span.link
                && !target.starts_with("https://")
            {
                wrong.push(format!("{}: the link {target} is not https", text.place()));
            }
        }
    }
    assert!(wrong.is_empty(), "{} links:\n{}", wrong.len(), wrong.join("\n"));
}

/// The contents run the registered sections in their reading order, whatever the order of the folder names and of the
/// list they were registered in: the lessons first, the groundwork second, then sketch, part and assembly.
#[test]
fn the_contents_run_the_sections_in_their_registered_order() {
    let help = HelpIndex::embedded();
    let english = help.language(&[LanguageCode::english()]);
    let wanted: Vec<String> =
        ["start", "general", "sketch", "part", "assembly", "machining"].map(str::to_owned).to_vec();
    let forward = sections();
    let mut backward = sections();
    backward.reverse();
    for registered in [forward, backward] {
        let shown: Vec<String> = help
            .contents(&english, &registered)
            .sections
            .iter()
            .map(|section| SectionId::as_str(&section.id).to_owned())
            .collect();
        assert_eq!(shown, wanted, "the contents follow the order field, not the list or the alphabet");
    }
}

/// The width and the height of a picture, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PictureSize {
    /// Pixels across.
    width: u32,
    /// Pixels down.
    height: u32,
}

/// The eight bytes every PNG file opens with.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];

/// The size a PNG file declares in its first chunk: the signature (8 bytes), the chunk length (4) and `IHDR` (4),
/// then the width and the height as big-endian `u32` at bytes 16..20 and 20..24. None for bytes that are not a PNG
/// opening with `IHDR`: a truncated write, an empty file, a placeholder of another format.
fn png_size(bytes: &[u8]) -> Option<PictureSize> {
    if bytes.get(..8)? != PNG_SIGNATURE || bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    let word = |from: usize| -> Option<u32> {
        let four: [u8; 4] = bytes.get(from..from + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(four))
    };
    Some(PictureSize { width: word(16)?, height: word(20)? })
}
