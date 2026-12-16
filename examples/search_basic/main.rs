use std::env;

use anyhow::Result;
use dreamwebkit::search::{
    BulkDocument, IndexDefinition, SearchConfig, SearchFilter, SearchRequest, SearchService,
    SortField, SuggestRequest, TermsAggregation,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
struct Book {
    title: String,
    genre: String,
    rating: f64,
    suggest: Vec<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let url = env::var("ELASTICSEARCH_URL").unwrap_or_else(|_| "http://localhost:9200".to_owned());
    let search = SearchService::new(&SearchConfig::new(url))?;
    search.ping().await?;

    let index = format!("example_books_{}", Uuid::new_v4().simple());
    let definition = IndexDefinition::with_mappings(json!({
        "properties": {
            "title": { "type": "text" },
            "genre": { "type": "keyword" },
            "rating": { "type": "double" },
            "suggest": { "type": "completion" }
        }
    }));
    search.create_index(&index, Some(&definition)).await?;

    let docs = vec![
        BulkDocument::with_id(
            "1",
            Book {
                title: "Rust in Production".to_owned(),
                genre: "programming".to_owned(),
                rating: 4.9,
                suggest: vec!["Rust in Production".to_owned()],
            },
        ),
        BulkDocument::with_id(
            "2",
            Book {
                title: "Rust Web Services with Axum".to_owned(),
                genre: "programming".to_owned(),
                rating: 4.8,
                suggest: vec!["Rust Web Services with Axum".to_owned()],
            },
        ),
    ];
    search.bulk_index(&index, &docs).await?;
    search.refresh(&index).await?;

    let response = search
        .search::<Book>(
            &index,
            &SearchRequest {
                text: Some("Rust".to_owned()),
                fields: vec!["title".to_owned()],
                filters: vec![SearchFilter::term("genre", "programming")],
                sort: vec![SortField::desc("rating")],
                highlight_fields: vec!["title".to_owned()],
                terms_aggs: vec![TermsAggregation::new("genres", "genre")],
                ..SearchRequest::default()
            },
        )
        .await?;
    tracing::info!(
        total = response.total,
        hits = response.hits.len(),
        aggs = ?response.aggregations,
        "search_basic query completed"
    );

    let suggestions = search
        .suggest(&index, &SuggestRequest::new("suggest", "Ru").with_size(5))
        .await?;
    tracing::info!(?suggestions, "autocomplete suggestions");

    search.delete_index(&index).await?;
    Ok(())
}
