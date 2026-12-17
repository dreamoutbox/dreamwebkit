#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
use std::path::PathBuf;

use dreamwebkit_search::{SearchConfig, SearchFilter, SearchRequest, SearchService, SortField};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Article {
    title: String,
    body: String,
    category: String,
    views: u64,
}

fn dev_service() -> SearchService {
    let url = env::var("ELASTICSEARCH_URL").unwrap_or_else(|_| "http://localhost:9200".to_owned());
    SearchService::new(&SearchConfig::new(url)).expect("build dev search service")
}

fn resolve_ca_path() -> PathBuf {
    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");

    if let Ok(path) = env::var("ELASTICSEARCH_CA_CERT") {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return candidate;
        }
        if candidate.is_relative() {
            let from_workspace = workspace_root.join(&candidate);
            if from_workspace.is_file() {
                return from_workspace;
            }
        }
    }

    let direct = PathBuf::from(".certs/elasticsearch/ca/ca.crt");
    if direct.is_file() {
        return direct;
    }

    workspace_root.join(".certs/elasticsearch/ca/ca.crt")
}

fn secure_service() -> SearchService {
    let url = env::var("ELASTICSEARCH_SECURE_URL")
        .unwrap_or_else(|_| "https://localhost:9201".to_owned());
    let password = env::var("ELASTIC_PASSWORD").unwrap_or_else(|_| "dream_elastic_pass".to_owned());
    let ca_path = resolve_ca_path();

    let config = SearchConfig::new(url)
        .with_basic_auth("elastic", password)
        .with_ca_cert_file(ca_path)
        .expect("load secure elasticsearch CA cert");

    SearchService::new(&config).expect("build secure search service")
}

async fn run_search_roundtrip(service: &SearchService, prefix: &str) {
    service.ping().await.expect("cluster ping succeeds");

    let index = format!("dwk_{prefix}_{}", Uuid::new_v4().simple());

    // Create index with explicit keyword mapping for category filtering.
    let mapping = json!({
        "mappings": {
            "properties": {
                "title": { "type": "text" },
                "body": { "type": "text" },
                "category": { "type": "keyword" },
                "views": { "type": "long" }
            }
        }
    });
    service
        .raw_request(Method::PUT, &format!("/{index}"), Some(&mapping))
        .await
        .expect("create index");

    let doc1 = json!(Article {
        title: "Rust Axum Guide".to_owned(),
        body: "Building reusable web kits with Axum and Postgres".to_owned(),
        category: "rust".to_owned(),
        views: 250,
    });
    let doc2 = json!(Article {
        title: "Rust Search Patterns".to_owned(),
        body: "Full-text search and filtering with Elasticsearch".to_owned(),
        category: "rust".to_owned(),
        views: 100,
    });
    let doc3 = json!(Article {
        title: "Go Stripe Patterns".to_owned(),
        body: "Webhook signatures and refunds".to_owned(),
        category: "go".to_owned(),
        views: 400,
    });

    service
        .raw_request(
            Method::PUT,
            &format!("/{index}/_doc/1?refresh=wait_for"),
            Some(&doc1),
        )
        .await
        .expect("index doc1");
    service
        .raw_request(
            Method::PUT,
            &format!("/{index}/_doc/2?refresh=wait_for"),
            Some(&doc2),
        )
        .await
        .expect("index doc2");
    service
        .raw_request(
            Method::PUT,
            &format!("/{index}/_doc/3?refresh=wait_for"),
            Some(&doc3),
        )
        .await
        .expect("index doc3");

    // Search with full-text + keyword filter + sort + highlight.
    let request = SearchRequest {
        text: Some("Rust".to_owned()),
        fields: vec!["title".to_owned(), "body".to_owned()],
        filters: vec![SearchFilter::term("category", "rust")],
        from: Some(0),
        size: Some(10),
        sort: vec![SortField::desc("views")],
        highlight_fields: vec!["title".to_owned()],
        ..SearchRequest::default()
    };

    let response = service
        .search::<Article>(&index, &request)
        .await
        .expect("typed search succeeds");

    assert_eq!(response.total, 2);
    assert_eq!(response.hits.len(), 2);
    assert_eq!(response.hits[0].id, "1");
    assert_eq!(response.hits[0].source.title, "Rust Axum Guide");
    assert!(response.hits[0].highlights.contains_key("title"));
    assert_eq!(response.hits[1].id, "2");

    // Clean up index.
    service
        .raw_request(Method::DELETE, &format!("/{index}"), None)
        .await
        .expect("delete test index");
}

#[tokio::test]
async fn search_works_against_dev_elasticsearch() {
    let service = dev_service();
    run_search_roundtrip(&service, "dev").await;
}

#[tokio::test]
async fn search_works_against_secure_tls_elasticsearch() {
    let service = secure_service();
    run_search_roundtrip(&service, "secure").await;
}
