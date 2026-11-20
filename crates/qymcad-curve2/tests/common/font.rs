//! The font the program carries, read from the folder of its assets for the probes of text.

/// The bytes of the font the program lays its texts in.
pub(crate) fn font() -> Vec<u8> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    std::fs::read(format!("{root}/assets/fonts/LiberationSans-Bold.ttf")).expect("the font of the program")
}
