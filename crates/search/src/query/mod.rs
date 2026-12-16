//! Typed Elasticsearch search request, filter, sort, aggregation, and suggest structures.

mod aggregation_bucket;
mod search_filter;
mod search_hit;
mod search_request;
mod search_response;
mod sort_field;
mod sort_order;
mod suggest_option;
mod suggest_request;
mod terms_aggregation;

pub use aggregation_bucket::AggregationBucket;
pub use search_filter::SearchFilter;
pub use search_hit::SearchHit;
pub use search_request::SearchRequest;
pub use search_response::SearchResponse;
pub use sort_field::SortField;
pub use sort_order::SortOrder;
pub use suggest_option::SuggestOption;
pub use suggest_request::SuggestRequest;
pub use terms_aggregation::TermsAggregation;
