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
             SELECT $1, $2, $3, id, 0, 0 FROM users WHERE username = 'admin'",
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

#[tokio::test]
async fn bot_filter_preserves_totals_and_only_admins_receive_recent_ips() {
    use common::body_string;
    let app = TestApp::new().await;
    let admin = app.session_for("admin").await;
    let editor = app.session_for("editor").await;
    for (uri, method, agent) in [
        ("/archives/hello-inkwell", Method::GET, "Mozilla/5.0"),
        (
            "/api/public/articles/hello-inkwell/view",
            Method::POST,
            "Googlebot",
        ),
    ] {
        let response = app
            .send(
                Request::builder()
                    .uri(uri)
                    .method(method)
                    .header(header::USER_AGENT, agent)
                    .header("x-forwarded-for", "203.0.113.12")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
        assert!(response.status().is_success());
    }
    for (filter, total, ip) in [("readers", 1, "127.0.0.1"), ("bots", 1, ""), ("all", 2, "")] {
        let url = format!("/api/admin/analytics?traffic={filter}");
        let response = app.get(&url, Some(&admin)).await;
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let value: serde_json::Value = serde_json::from_str(&body_string(response).await).unwrap();
        assert_eq!(value["data"]["total"], total);
        assert_eq!(value["data"]["articles"][0]["views"], total);
        let visits = value["data"]["recent_visits"].as_array().unwrap();
        assert_eq!(visits.len(), total as usize);
        if filter == "readers" {
            assert_eq!(visits[0]["ip"], ip);
        }
        if filter == "bots" {
            assert_eq!(visits[0]["is_bot"], true);
            assert!(visits[0]["ip"].is_null());
        }
        let response = app.get(&url, Some(&editor)).await;
        let value: serde_json::Value = serde_json::from_str(&body_string(response).await).unwrap();
        assert_eq!(value["data"]["total"], total);
        assert!(value["data"]["recent_visits"].is_null());
    }
    sqlx::query("UPDATE recent_article_visits SET visited_at = 0")
        .execute(&app.pool)
        .await
        .unwrap();
    inkwell::repo::analytics::purge(&app.pool).await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM recent_article_visits")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let aggregate: i64 = sqlx::query_scalar("SELECT CAST(sum(views) AS BIGINT) FROM article_views")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(aggregate, 2);
}
