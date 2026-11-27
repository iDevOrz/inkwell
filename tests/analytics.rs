mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use common::TestApp;

#[tokio::test]
async fn public_article_views_are_aggregated_and_filterable() {
    let app = TestApp::new().await;
    for (slug, title, status) in [
        ("one", "First article", "published"),
        ("two", "Second article", "published"),
        ("draft", "Draft article", "draft"),
    ] {
        sqlx::query(
            "INSERT INTO contents (slug, title, status, author_id, created_at, updated_at)
             SELECT ?, ?, ?, id, 0, 0 FROM users WHERE username = 'admin'",
        )
        .bind(slug)
        .bind(title)
        .bind(status)
        .execute(&app.pool)
        .await
        .unwrap();
    }
    let admin = app.session_for("admin").await;
    for (method, slug, expected) in [
        (Method::GET, "one", StatusCode::OK),
        (Method::GET, "one", StatusCode::OK),
        (Method::GET, "two", StatusCode::OK),
        (Method::HEAD, "one", StatusCode::OK),
        (Method::GET, "draft", StatusCode::NOT_FOUND),
    ] {
        let response = app
            .send(
                Request::builder()
                    .method(method)
                    .uri(format!("/archives/{slug}"))
                    .header(header::REFERER, "https://news.example/path?private=1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
        assert_eq!(response.status(), expected);
    }
    assert_eq!(
        app.get("/archives/one", Some(&admin)).await.status(),
        StatusCode::OK
    );
    let rows: Vec<(String, i64)> =
        sqlx::query_as("SELECT source, views FROM article_views ORDER BY views DESC")
            .fetch_all(&app.pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        [
            ("news.example".to_string(), 2),
            ("news.example".to_string(), 1)
        ]
    );

    assert_eq!(
        app.get("/admin/analytics", None).await.status(),
        StatusCode::SEE_OTHER
    );
    let (status, html) = app.page("/admin/analytics", Some(&admin)).await;
    assert_eq!(status, 200);
    assert!(html.contains("analytics-total\">3</p>"));
    let first: i64 = sqlx::query_scalar("SELECT id FROM contents WHERE slug = 'one'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let (status, html) = app
        .page(
            &format!("/admin/analytics?days=7&article={first}"),
            Some(&admin),
        )
        .await;
    assert_eq!(status, 200);
    assert!(html.contains("analytics-total\">2</p>"));
    assert!(html.contains("First article"));
}
