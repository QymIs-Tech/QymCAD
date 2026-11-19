//! The built-in library parts are baked in by `include_dir!`, which does not tell cargo what it read: without this
//! line an edit of a file in `library/parts` would not rebuild the crate, and the program would show the files of the
//! previous build.

fn main() {
    println!("cargo:rerun-if-changed=library/parts");
}
