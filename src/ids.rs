//! Compact identifiers for compact engine objects.

use std::fmt;
use std::num::NonZeroU32;

/// Identifies a DOM node within the document that owns it.
///
/// The identifier is only meaningful for the document arena that created it.
/// The value is non-zero, so `Option<NodeId>` stays compact.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(NonZeroU32);

impl NodeId {
    /// Creates an identifier from a raw non-zero value.
    ///
    /// Returns `None` when `raw` is zero.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match NonZeroU32::new(raw) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// Returns the raw identifier value.
    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

impl fmt::Debug for NodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "NodeId({})", self.0)
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[cfg(test)]
mod tests {
    use super::NodeId;

    #[test]
    fn rejects_zero() {
        assert_eq!(NodeId::from_raw(0), None);
    }

    #[test]
    fn keeps_non_zero_value() {
        let id = NodeId::from_raw(7).expect("7 is a valid identifier");
        assert_eq!(id.get(), 7);
    }
}
