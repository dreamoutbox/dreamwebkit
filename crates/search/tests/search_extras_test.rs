#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use dreamwebkit_search::{
    BulkDocument, IndexDefinition, SearchConfig, SearchRequest, SearchService, SortField,
    SuggestRequest, TermsAggregation,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Product {
    id: i64,
    name: String,
    category: String,
    price_cents: i64,
    suggest: Vec<String>,
}

fn dev_service() -> SearchService {
    let url = env::var("ELASTICSEARCH_URL").unwrap_or_else(|_| "http://localhost:9200".to_owned());
    SearchService::new(&SearchConfig::new(url)).expect("build search service")
}

fn product_index_definition() -> IndexDefinition {
    IndexDefinition::with_mappings(json!({
        "properties": {
            "id": { "type": "long" },
            "name": { "type": "text" },
            "category": { "type": "keyword" },
            "price_cents": { "type": "long" },
            "suggest": { "type": "completion" }
        }
    }))
    .with_settings(json!({
        "number_of_shards": 1,
        "number_of_replicas": 0
    }))
}

#[tokio::test]
async fn index_lifecycle_document_crud_and_bulk_search_features() {
    let svc = dev_service();
    let index = format!("dwk_extras_{}", Uuid::new_v4().simple());

    // 1. Index management: exists -> create -> exists
    assert!(!svc.index_exists(&index).await.expect("check not exists"));
    svc.create_index(&index, Some(&product_index_definition()))
        .await
        .expect("create index");
    assert!(svc.index_exists(&index).await.expect("check exists"));

    // 2. Document CRUD: index, get, update, delete
    let laptop = Product {
        id: 1,
        name: "Rustbook Pro".to_owned(),
        category: "hardware".to_owned(),
        price_cents: 199_900,
        suggest: vec!["Rustbook Pro".to_owned()],
    };
    let assigned = svc
        .index_document(&index, Some("1"), &laptop)
        .await
        .expect("index doc");
    assert_eq!(assigned, "1");

    let fetched = svc
        .get_document::<Product>(&index, "1")
        .await
        .expect("get doc")
        .expect("doc found");
    assert_eq!(fetched, laptop);

    assert!(
        svc.get_document::<Product>(&index, "missing-id")
            .await
            .expect("get missing")
            .is_none()
    );

    svc.update_document(&index, "1", &json!({ "price_cents": 179_900 }))
        .await
        .expect("update doc");
    let updated = svc
        .get_document::<Product>(&index, "1")
        .await
        .expect("get updated")
        .expect("doc found");
    assert_eq!(updated.price_cents, 179_900);

    assert!(svc.delete_document(&index, "1").await.expect("delete doc"));
    assert!(
        !svc.delete_document(&index, "1")
            .await
            .expect("delete missing doc returns false")
    );

    // 3. Bulk index + refresh
    let docs = vec![
        BulkDocument::with_id(
            "10",
            Product {
                id: 10,
                name: "Mechanical Keyboard".to_owned(),
                category: "peripherals".to_owned(),
                price_cents: 15_000,
                suggest: vec!["Mechanical Keyboard".to_owned()],
            },
        ),
        BulkDocument::with_id(
            "20",
            Product {
                id: 20,
                name: "Ergonomic Mouse".to_owned(),
                category: "peripherals".to_owned(),
                price_cents: 9_000,
                suggest: vec!["Ergonomic Mouse".to_owned()],
            },
        ),
        BulkDocument::with_id(
            "30",
            Product {
                id: 30,
                name: "Memory Stick 64GB".to_owned(),
                category: "storage".to_owned(),
                price_cents: 4_500,
                suggest: vec!["Memory Stick 64GB".to_owned()],
            },
        ),
    ];

    let bulk_report = svc.bulk_index(&index, &docs).await.expect("bulk index");
    assert_eq!(bulk_report.indexed, 3);
    assert!(!bulk_report.has_errors());
    svc.refresh(&index).await.expect("refresh index");

    // 4. search_after cursor pagination (page size 2 -> 2 hits, then 1 hit)
    let page1 = svc
        .search::<Product>(
            &index,
            &SearchRequest {
                size: Some(2),
                sort: vec![SortField::asc("id")],
                terms_aggs: vec![TermsAggregation::new("by_category", "category").with_size(5)],
                ..SearchRequest::default()
            },
        )
        .await
        .expect("page 1 search");
    assert_eq!(page1.total, 3);
    assert_eq!(page1.hits.len(), 2);
    assert_eq!(page1.hits[0].source.id, 10);
    assert_eq!(page1.hits[1].source.id, 20);

    // 5. Terms aggregation counts verified
    let buckets = page1
        .aggregations
        .get("by_category")
        .expect("by_category agg present");
    assert_eq!(buckets.len(), 2);
    assert_eq!(buckets[0].key, "peripherals");
    assert_eq!(buckets[0].doc_count, 2);
    assert_eq!(buckets[1].key, "storage");
    assert_eq!(buckets[1].doc_count, 1);

    let cursor = page1
        .next_search_after()
        .expect("cursor present on sorted page");
    let page2 = svc
        .search::<Product>(
            &index,
            &SearchRequest {
                size: Some(2),
                sort: vec![SortField::asc("id")],
                search_after: cursor,
                ..SearchRequest::default()
            },
        )
        .await
        .expect("page 2 search");
    assert_eq!(page2.hits.len(), 1);
    assert_eq!(page2.hits[0].source.id, 30);

    // 6. Autocomplete / completion suggester
    let suggestions = svc
        .suggest(&index, &SuggestRequest::new("suggest", "Me").with_size(5))
        .await
        .expect("suggest prefix");
    let texts: Vec<&str> = suggestions.iter().map(|opt| opt.text.as_str()).collect();
    assert!(texts.contains(&"Mechanical Keyboard"));
    assert!(texts.contains(&"Memory Stick 64GB"));

    // Clean up index
    assert!(svc.delete_index(&index).await.expect("delete index"));
    assert!(
        !svc.delete_index(&index)
            .await
            .expect("deleting missing index returns false")
    );
}

#[tokio::test]
async fn zero_downtime_reindex_and_alias_swap() {
    let svc = dev_service();
    let suffix = Uuid::new_v4().simple().to_string();
    let alias = format!("dwk_catalog_{suffix}");
    let v1 = format!("dwk_catalog_{suffix}_v1");
    let v2 = format!("dwk_catalog_{suffix}_v2");

    // Reindex v1
    let step_v1 = Arc::new(AtomicUsize::new(0));
    let report_v1 = svc
        .reindex_from_batches(&alias, &v1, Some(&product_index_definition()), || {
            let counter = step_v1.clone();
            async move {
                if counter.fetch_add(1, Ordering::SeqCst) > 0 {
                    return Ok(Vec::new());
                }
                Ok(vec![BulkDocument::with_id(
                    "1",
                    Product {
                        id: 1,
                        name: "Old Title".to_owned(),
                        category: "books".to_owned(),
                        price_cents: 1_000,
                        suggest: vec!["Old Title".to_owned()],
                    },
                )])
            }
        })
        .await
        .expect("reindex v1");
    assert_eq!(report_v1.total_indexed, 1);
    assert_eq!(report_v1.batches, 1);

    let res_v1 = svc
        .search::<Product>(&alias, &SearchRequest::default())
        .await
        .expect("search via alias v1");
    assert_eq!(res_v1.hits.len(), 1);
    assert_eq!(res_v1.hits[0].source.name, "Old Title");

    // Zero-downtime reindex v2 swaps alias atomically from v1 -> v2
    let step_v2 = Arc::new(AtomicUsize::new(0));
    let report_v2 = svc
        .reindex_from_batches(&alias, &v2, Some(&product_index_definition()), || {
            let counter = step_v2.clone();
            async move {
                if counter.fetch_add(1, Ordering::SeqCst) > 0 {
                    return Ok(Vec::new());
                }
                Ok(vec![
                    BulkDocument::with_id(
                        "1",
                        Product {
                            id: 1,
                            name: "New Title".to_owned(),
                            category: "books".to_owned(),
                            price_cents: 1_200,
                            suggest: vec!["New Title".to_owned()],
                        },
                    ),
                    BulkDocument::with_id(
                        "2",
                        Product {
                            id: 2,
                            name: "Second Book".to_owned(),
                            category: "books".to_owned(),
                            price_cents: 2_000,
                            suggest: vec!["Second Book".to_owned()],
                        },
                    ),
                ])
            }
        })
        .await
        .expect("reindex v2");
    assert_eq!(report_v2.total_indexed, 2);

    let res_v2 = svc
        .search::<Product>(
            &alias,
            &SearchRequest {
                sort: vec![SortField::asc("id")],
                ..SearchRequest::default()
            },
        )
        .await
        .expect("search via alias v2");
    assert_eq!(res_v2.total, 2);
    assert_eq!(res_v2.hits[0].source.name, "New Title");

    let backing = svc
        .get_alias_indices(&alias)
        .await
        .expect("get alias indices");
    assert_eq!(backing, vec![v2.clone()]);

    // Cleanup both backing indices.
    svc.delete_index(&v1).await.expect("delete v1");
    svc.delete_index(&v2).await.expect("delete v2");
}
