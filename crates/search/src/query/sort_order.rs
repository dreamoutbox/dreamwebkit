use serde::{Deserialize, Serialize};

/// Sort direction for [`crate::SortField`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortOrder {
    /// Ascending order (`asc`).
    #[default]
    Asc,
    /// Descending order (`desc`).
    Desc,
}

impl SortOrder {
    /// Returns the Elasticsearch JSON sort direction string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
        }
    }
}
