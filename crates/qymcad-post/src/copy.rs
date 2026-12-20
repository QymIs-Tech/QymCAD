//! A RESOURCE FILE OF THIS CRATE WRITTEN AGAIN UNDER ANOTHER ID AND NAME, as [`qymcad_home::with_values`] puts the two
//! values in their places, everything else left as it stands. The one job owned here: what a copy is known by.

use qymcad_home::ResourceId;

/// What a copy of a resource file is known by.
#[derive(Clone, Copy, Debug)]
pub struct CopyAs<'a> {
    /// Its id.
    pub id: &'a ResourceId,
    /// The name it shows, as the person reads it.
    pub name: &'a str,
}
