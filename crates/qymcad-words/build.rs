//! The catalogue is baked in by `include_dir!`, which does not tell cargo what it read: without this line an edit of a
//! `.ftl` file would not rebuild the crate, and the program would speak the words of the previous build.

fn main() {
    println!("cargo:rerun-if-changed=../../i18n");
}
