use serde::{Deserialize, Serialize};

/// Paginated list response returned by Stripe list endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripeList<T> {
    /// Items returned on this page.
    #[serde(default = "Vec::new")]
    pub data: Vec<T>,
    /// Whether additional pages exist after the last item in `data`.
    #[serde(default)]
    pub has_more: bool,
}

impl<T> Default for StripeList<T> {
    fn default() -> Self {
        Self {
            data: Vec::new(),
            has_more: false,
        }
    }
}

impl<T> StripeList<T> {
    /// Returns the number of items in this page.
    #[must_use]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns `true` when this page contains no items.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}
