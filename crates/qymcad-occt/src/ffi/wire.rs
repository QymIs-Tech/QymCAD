//! A code as it crosses the bridge: the conversion of a code enum to and from its number on the wire, and the `u32`
//! that carries it.

use core::fmt;
use core::marker::PhantomData;

/// The conversion of a code enum to and from its number on the wire.
pub(crate) trait CodeOf: Sized + Copy {
    /// The number of `self`.
    fn code(self) -> u32;
    /// The variant of `raw`, or `None` for a number that is no variant.
    fn from_code(raw: u32) -> Option<Self>;
}

/// A code as it crosses the bridge: a `u32` that decodes to `T` or to nothing. Read from memory the C++ side wrote, an
/// unknown number is `None`, never an invalid enum.
#[repr(transparent)]
pub(crate) struct Code<T> {
    /// The number.
    raw: u32,
    /// The enum it decodes to.
    of: PhantomData<T>,
}

impl<T: CodeOf> Code<T> {
    /// The code of `value`.
    pub(crate) fn of(value: T) -> Code<T> {
        Code { raw: value.code(), of: PhantomData }
    }

    /// The value, or `None` for a number that is no variant of `T` (a fault of the C++ side, said as `KernelFault`).
    pub(crate) fn get(self) -> Option<T> {
        T::from_code(self.raw)
    }

    /// The number, for a diagnostic.
    pub(crate) fn raw(self) -> u32 {
        self.raw
    }
}

impl<T> Clone for Code<T> {
    fn clone(&self) -> Code<T> {
        *self
    }
}

impl<T> Copy for Code<T> {}

impl<T> fmt::Debug for Code<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Code").field(&self.raw).finish()
    }
}
