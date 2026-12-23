//! The built-in templates of operations are baked in by `include_dir!`, which does not tell cargo what it read: without
//! this line an edit of a file in `templates` would not rebuild the crate, and the program would offer the templates of
//! the build before.

fn main() {
    println!("cargo:rerun-if-changed=templates");
}
