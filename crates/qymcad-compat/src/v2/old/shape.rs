//! The groups of numbers schema 2 wrote without names - `[f64; 3]`, `(u32, [u8; 3])`, `[Option<f64>; 3]` - read into
//! structs with named places. The file writes them as tuples; [`positional`] makes a struct that reads one in the order
//! of its fields, so the reader of a coordinate says `x` and never `.0`.

/// A struct with named fields read from a tuple of the file, in the order the fields are listed.
macro_rules! positional {
    ($(#[$meta:meta])* $name:ident { $($(#[$fmeta:meta])* $field:ident : $ty:ty),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq)]
        pub(crate) struct $name {
            $($(#[$fmeta])* pub(crate) $field: $ty),+
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(reader: D) -> Result<$name, D::Error> {
                /// The visitor of the tuple.
                struct Places;

                impl<'de> serde::de::Visitor<'de> for Places {
                    type Value = $name;

                    fn expecting(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                        f.write_str(concat!("a tuple read as ", stringify!($name)))
                    }

                    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<$name, A::Error> {
                        $(
                            let Some($field) = seq.next_element::<$ty>()? else {
                                return Err(serde::de::Error::invalid_length(PLACES.len(), &self));
                            };
                        )+
                        Ok($name { $($field),+ })
                    }
                }

                /// The places of the tuple.
                const PLACES: &[&str] = &[$(stringify!($field)),+];
                reader.deserialize_tuple(PLACES.len(), Places)
            }
        }
    };
}

pub(crate) use positional;

positional!(
    /// Three coordinates: a point, a direction, a normal.
    #[derive(Default)]
    Xyz { x: f64, y: f64, z: f64 }
);

positional!(
    /// Two numbers along the axes of a plane: a shift, a tangent, the places of a touching.
    #[derive(Default)]
    Uv { u: f64, v: f64 }
);

positional!(
    /// Two record ids that travel together: the ends of a diagonal, the axis guides of a sketch.
    #[derive(Default)]
    IdPair { first: u64, second: u64 }
);

positional!(
    /// Four record ids in order: the corners of a rectangle.
    IdFour { first: u64, second: u64, third: u64, fourth: u64 }
);

positional!(
    /// Two descriptors of names in no order: the faces of an edge, the faces at its ends.
    #[derive(Default)]
    DescPair { first: u32, second: u32 }
);

positional!(
    /// Three descriptors of names: the edges of a vertex.
    DescThree { first: u32, second: u32, third: u32 }
);

positional!(
    /// A colour of the file: red, green, blue.
    Rgb3 { r: u8, g: u8, b: u8 }
);

positional!(
    /// Three optional numbers, one per slot of a joint: the angle, the offset, the second offset.
    #[derive(Default)]
    SlotThree { first: Option<f64>, second: Option<f64>, third: Option<f64> }
);

impl Xyz {
    /// Whether every coordinate is zero: the unset fingerprint of a reference.
    pub(crate) fn is_zero(&self) -> bool {
        self.x == 0.0 && self.y == 0.0 && self.z == 0.0
    }
}

impl SlotThree {
    /// The three in slot order.
    pub(crate) fn all(&self) -> [Option<f64>; 3] {
        [self.first, self.second, self.third]
    }
}
