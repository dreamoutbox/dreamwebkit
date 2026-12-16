use serde::{Deserialize, Serialize};

/// Internal envelope allowing negative caching of `Option::None` values.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum CachedEntry<T> {
    Hit(T),
    Miss,
}
