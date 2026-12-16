//! Elasticsearch indexing, search, and cluster helpers.

mod client;
mod config;
mod document;
mod error;
mod index;
mod query;

pub use client::SearchService;
pub use config::{SearchAuth, SearchConfig};
pub use document::{BulkDocument, BulkIndexReport, ReindexReport};
pub use error::SearchError;
pub use index::{AliasAction, IndexDefinition};
pub use query::{
    AggregationBucket, SearchFilter, SearchHit, SearchRequest, SearchResponse, SortField,
    SortOrder, SuggestOption, SuggestRequest, TermsAggregation,
};
