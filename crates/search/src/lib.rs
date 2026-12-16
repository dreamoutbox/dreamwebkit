//! Elasticsearch indexing, search, and cluster helpers.

mod client;
mod config;
mod error;
mod query;

pub use client::SearchService;
pub use config::{SearchAuth, SearchConfig};
pub use error::SearchError;
pub use query::{SearchFilter, SearchHit, SearchRequest, SearchResponse, SortField, SortOrder};
