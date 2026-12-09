//! Field wrappers for input, patches and secrets.

/// A field of a patch: left as it is, or set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Patch<T> {
    /// Not changed.
    #[default]
    Missing,
    /// Set to this value.
    Set(T),
}

/// A field of an insert: the column's default, or this value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OrDefault<T> {
    /// The column's default.
    #[default]
    Default,
    /// This value.
    Set(T),
}

/// A value that's written but never read back, such as a password hash.
/// It has no `Debug`, so it can't be logged by accident.
pub struct WriteOnly<T>(T);

impl<T> WriteOnly<T> {
    /// A value to write.
    pub const fn new(value: T) -> Self {
        WriteOnly(value)
    }

    /// The value, for the statement that writes it. Not public API.
    #[doc(hidden)]
    pub fn for_write(&self) -> &T {
        &self.0
    }
}
