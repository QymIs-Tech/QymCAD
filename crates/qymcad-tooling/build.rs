//! The built-in libraries are baked in by `include_dir!`, which does not tell cargo what it read: without this line an
//! edit of a file in `libraries` would not rebuild the crate, and the program would offer the cutters of the previous
//! build.

fn main() {
    println!("cargo:rerun-if-changed=libraries");
}
