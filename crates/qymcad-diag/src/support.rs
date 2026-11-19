//! THE WAYS TO SUPPORT THE AUTHOR: a resource baked into the binary, `assets/support/support.ron` naming each way - the
//! words of its link (a name in no language: the name of a service), its address, and the picture of its QR code
//! lying beside it. The window that shows them reads only this list, so a way is added or changed in the folder, not
//! in the code. Each picture is made from its address with one version of the code (328 px) and read back before it
//! is put in the folder.

use include_dir::{Dir, include_dir};
use serde::Deserialize;

/// The folder of the resource.
static SUPPORT: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../assets/support");

/// The list of the ways inside the folder.
const LIST: &str = "support.ron";

/// ONE WAY TO SUPPORT: the words of its link, its address, the file of its QR code in the folder.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SupportWay {
    /// The words of the link: the name of the service.
    pub label: String,
    /// The address the link and the code lead to.
    pub url: String,
    /// The file of the picture of its QR code, in the folder of the resource.
    pub qr: String,
}

impl SupportWay {
    /// The bytes of the picture of its QR code (a PNG); none when the folder lacks it.
    #[must_use]
    pub fn picture(&self) -> Option<&'static [u8]> {
        SUPPORT.get_file(&self.qr).map(include_dir::File::contents)
    }
}

/// The ways, in the order of the list; none when the list does not read.
#[must_use]
pub fn support_ways() -> Vec<SupportWay> {
    SUPPORT
        .get_file(LIST)
        .and_then(include_dir::File::contents_utf8)
        .and_then(|text| ron::from_str(text).ok())
        .unwrap_or_default()
}
