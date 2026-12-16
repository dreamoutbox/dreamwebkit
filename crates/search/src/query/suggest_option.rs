/// Single autocomplete suggestion returned by [`crate::SearchService::suggest`].
#[derive(Debug, Clone, PartialEq)]
pub struct SuggestOption {
    /// Suggested completion text.
    pub text: String,
    /// Relevance score assigned by the completion suggester.
    pub score: f64,
    /// Backing document ID (`_id`).
    pub id: String,
}
