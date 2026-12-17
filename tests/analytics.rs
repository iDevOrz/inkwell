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
    for (i, (method, slug, expected)) in [
        (Method::GET, "one", StatusCode::OK),
        (Method::GET, "one", StatusCode::OK),
        (Method::GET, "two", StatusCode::OK),
        (Method::HEAD, "one", StatusCode::OK),
        (Method::GET, "draft", StatusCode::NOT_FOUND),
    ]
    .into_iter()
    .enumerate()
    {
        let response = app
            .send(
                Request::builder()
                    .header(
                        header::COOKIE,
                        format!("iw_visitor=42dad050-bf34-4a57-96e2-{i:012}"),
                    )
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
        assert_eq!(
            value["data"]["site_share"],
            serde_json::json!([total, total])
        );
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
        assert!(value["data"]["site_share"].is_null());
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

#[tokio::test]
async fn tag_filter_keeps_attribution_devices_and_trusted_ips_in_scope() {
    use common::body_string;
    let app = TestApp::with_trusted_proxy().await;
    let article: i64 = sqlx::query_scalar("SELECT id FROM contents WHERE slug = 'hello-inkwell'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let tag = inkwell::repo::term::create(&app.pool, "Analytics test", None, None)
        .await
        .unwrap();
    sqlx::query("INSERT INTO content_terms (content_id, term_id) VALUES ($1, $2)")
        .bind(article)
        .bind(tag.id)
        .execute(&app.pool)
        .await
        .unwrap();
    let other = inkwell::repo::term::create(&app.pool, "Other tag", None, None)
        .await
        .unwrap();
    const DESKTOP: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";
    const TABLET: &str = "Mozilla/5.0 (Linux; Android 13; Tablet) Chrome/131.0.0.0 Safari/537.36";
    for (i, (query, referrer, agent)) in [
        (
            "?utm_source=Newsletter",
            "https://mail.example/read",
            DESKTOP,
        ),
        ("", "http://test.local/", TABLET),
        ("", "https://search.example/?private=1", DESKTOP),
        ("", "", DESKTOP),
    ]
    .into_iter()
    .enumerate()
    {
        let mut request = Request::builder()
            .header(
                header::COOKIE,
                format!("iw_visitor=42dad050-bf34-4a57-96e2-{i:012}"),
            )
            .method(Method::POST)
            .uri(format!("/api/public/articles/hello-inkwell/view{query}"))
            .header(header::USER_AGENT, agent)
            .header("x-forwarded-for", "2001:db8::9");
        if !referrer.is_empty() {
            request = request.header(header::REFERER, referrer);
        }
        assert_eq!(
            app.send(request.body(Body::empty()).unwrap())
                .await
                .status(),
            StatusCode::NO_CONTENT
        );
    }

    // Old source rows and their historical visits remain readable after migration.
    sqlx::query(
        "INSERT INTO article_views (day, content_id, source, views)
                 SELECT day, content_id, '', 1 FROM article_views
                 WHERE content_id = $1 LIMIT 1",
    )
    .bind(article)
    .execute(&app.pool)
    .await
    .unwrap();
    let admin = app.session_for("admin").await;
    let response = app
        .get(
            &format!("/api/admin/analytics?days=7&tag={}", tag.id),
            Some(&admin),
        )
        .await;
    let value: serde_json::Value = serde_json::from_str(&body_string(response).await).unwrap();
    let data = &value["data"];
    assert_eq!(data["total"], 5);
    assert_eq!(data["active_articles"], 1);
    assert_eq!(data["attributed_views"], 2);
    assert!(data["complete_change"].is_null());
    assert_eq!(data["chart"][0]["covered"], false);
    assert_eq!(data["chart"][6]["today"], true);
    assert_eq!(data["chart"][6]["covered"], true);
    let sources = data["sources"].as_array().unwrap();
    for source in [
        "",
        ":internal",
        ":unknown",
        "search.example",
        ":utm:newsletter",
    ] {
        assert!(
            sources
                .iter()
                .any(|row| row["source"] == source && row["views"] == 1)
        );
    }
    let clients = data["clients"].as_array().unwrap();
    assert!(
        clients.iter().any(|row| row["dimension"] == "browser"
            && row["label"] == "Edge"
            && row["views"] == 3)
    );
    assert!(
        clients
            .iter()
            .any(|row| row["dimension"] == "device" && row["label"] == "平板" && row["views"] == 1)
    );
    let visits = data["recent_visits"].as_array().unwrap();
    assert_eq!(visits.len(), 4);
    assert!(visits.iter().all(|row| row["ip"] == "2001:db8::9"));
    assert!(
        visits
            .iter()
            .any(|row| row["platform"] == "Android" && row["browser"] == "Chrome")
    );
    assert!(!value.to_string().contains("Mozilla/"));

    let (status, dashboard) = app
        .page(
            &format!("/admin/analytics?days=7&tag={}", tag.id),
            Some(&admin),
        )
        .await;
    assert_eq!(status, 200);
    assert!(dashboard.contains("浏览器与设备") && dashboard.contains("Edge"));
    assert!(dashboard.contains("历史来源未区分") && dashboard.contains("站内跳转"));

    let response = app
        .get(
            &format!("/api/admin/analytics?tag={}", other.id),
            Some(&admin),
        )
        .await;
    let value: serde_json::Value = serde_json::from_str(&body_string(response).await).unwrap();
    let data = &value["data"];
    assert_eq!(data["total"], 0);
    for key in ["articles", "sources", "clients", "recent_visits"] {
        assert_eq!(
            data[key].as_array().unwrap().len(),
            0,
            "{key} must respect the tag filter"
        );
    }
}
