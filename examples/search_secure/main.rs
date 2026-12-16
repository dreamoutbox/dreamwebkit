use std::env;

use anyhow::Result;
use dreamwebkit::search::{SearchConfig, SearchRequest, SearchService};
use serde::{Deserialize, Serialize};
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
struct Note {
    title: String,
    body: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let url = env::var("ELASTICSEARCH_SECURE_URL")
        .unwrap_or_else(|_| "https://localhost:9201".to_owned());
    let password = env::var("ELASTIC_PASSWORD").unwrap_or_else(|_| "dream_elastic_pass".to_owned());
    let ca_cert = env::var("ELASTICSEARCH_CA_CERT")
        .unwrap_or_else(|_| ".certs/elasticsearch/ca/ca.crt".to_owned());

    let config = SearchConfig::new(url)
        .with_basic_auth("elastic", password)
        .with_ca_cert_file(ca_cert)?;

    let search = SearchService::new(&config)?;
    search.ping().await?;

    let index = format!("example_secure_{}", Uuid::new_v4().simple());
    search.create_index(&index, None).await?;
    search
        .index_document(
            &index,
            Some("1"),
            &Note {
                title: "TLS Verified".to_owned(),
                body: "Connected to Elasticsearch 9 with HTTPS and Basic Auth.".to_owned(),
            },
        )
        .await?;
    search.refresh(&index).await?;

    let results = search
        .search::<Note>(&index, &SearchRequest::with_text("HTTPS"))
        .await?;
    tracing::info!(
        total = results.total,
        first = ?results.hits.first().map(|h| &h.source),
        "search_secure roundtrip succeeded"
    );

    search.delete_index(&index).await?;
    Ok(())
}
