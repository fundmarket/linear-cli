use serde::Serialize;
use serde::Serializer;

/// A nullable field in an update input.
///
/// GraphQL distinguishes an omitted field (leave unchanged) from an explicit
/// `null` (clear the value), which `Option` cannot express. Fields of this
/// type must be annotated with
/// `#[serde(skip_serializing_if = "Patch::is_keep")]` so that `Keep` is
/// omitted; `Clear` serializes as `null`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum Patch<T> {
    /// Leave the current value unchanged.
    #[default]
    Keep,
    /// Replace the current value.
    Set(T),
    /// Remove the current value.
    Clear,
}

impl<T> Patch<T> {
    pub fn is_keep(&self) -> bool {
        matches!(self, Self::Keep)
    }
}

impl<T: Serialize> Serialize for Patch<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Set(value) => value.serialize(serializer),
            Self::Keep | Self::Clear => serializer.serialize_none(),
        }
    }
}
