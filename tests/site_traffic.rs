mod common;
use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::TestApp;

async fn hit(app: &TestApp, path: &str, cookie: &str) {
    let resp = app
        .send(
            Request::post(format!("/api/public/site-view?path={path}"))
                .header("x-forwarded-for", "192.0.2.7")
                .header(header::REFERER, "https://chatgpt.com/share?secret=ignore")
                .header(header::USER_AGENT, "Chrome/122.0")
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn site_coverage_and_privacy() {
    let app = TestApp::with_trusted_proxy().await;
    hit(&app, "/", "").await;
    hit(&app, "/search", "").await;
    hit(&app, "/tags/rust", &app.session_for("admin").await.cookie).await;
    let (n, u, ch): (i64, i64, String) =
        sqlx::query_as("SELECT count(*), count(distinct visitor),max(channel) FROM site_visits")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!((n, u, ch), (2, 1, "AI 助手".into()));
    sqlx::query("UPDATE traffic_policy SET exclusions='192.0.2.0/24'")
        .execute(&app.pool)
        .await
        .unwrap();
    hit(&app, "/", "").await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT pv FROM traffic_hours")
            .fetch_one(&app.pool)
            .await
            .unwrap(),
        2
    );
    sqlx::query("UPDATE site_visits SET visited_at=visited_at-691200")
        .execute(&app.pool)
        .await
        .unwrap();
    inkwell::repo::analytics::purge(&app.pool).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM site_visits WHERE ip IS NULL")
            .fetch_one(&app.pool)
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        app.post_form("/api/public/site-view?path=/admin", None, &[])
            .await
            .status(),
        400
    );
}

#[tokio::test]
async fn admin_filters_exports_and_deletes() {
    let app = TestApp::with_trusted_proxy().await;
    let admin = app.session_for("admin").await;
    hit(&app, "/search", "").await;
    hit(&app, "/", "").await;
    assert_ne!(app.get("/api/admin/traffic", None).await.status(), 200);
    let (status, text) = app.page("/api/admin/traffic?q=search", Some(&admin)).await;
    assert_eq!(status, 200, "{text}");
    let data: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(data["totals"][4], 2);
    assert_eq!(data["unique"][0], 1);
    assert_eq!(data["unique"][1], 1);
    assert_eq!(data["rows"].as_array().unwrap().len(), 1);
    assert_eq!(data["rows"][0]["ip"], "192.0.2.7");
    assert!(data["policy"].get("salt").is_none());
    assert!(!text.contains("secret=ignore"));
    let id = data["rows"][0]["id"].to_string();
    let (_, csv) = app
        .page("/api/admin/traffic?export=csv", Some(&admin))
        .await;
    assert!(csv.contains("/search"));
    let action = "/admin/traffic";
    assert_ne!(
        app.post_form(
            action,
            Some(&admin),
            &[("csrf", "bad"), ("action", "delete"), ("ids", &id)]
        )
        .await
        .status(),
        303
    );
    assert_eq!(
        app.post_form(
            action,
            Some(&admin),
            &[("csrf", &admin.csrf), ("action", "delete"), ("ids", &id)]
        )
        .await
        .status(),
        303
    );
    assert_eq!(
        app.post_form(
            action,
            Some(&admin),
            &[
                ("csrf", &admin.csrf),
                ("action", "settings"),
                ("keep_days", "5")
            ]
        )
        .await
        .status(),
        303
    );
    hit(&app, "/", "").await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM site_visits")
            .fetch_one(&app.pool)
            .await
            .unwrap(),
        1
    );
}
