//! The articles are baked in by `include_dir!`, which does not tell cargo what it read: without this line an edit of
//! an article or a picture would not rebuild the crate, and the window would show the help of the previous build.

fn main() {
    println!("cargo:rerun-if-changed=../../docs/help");
}
