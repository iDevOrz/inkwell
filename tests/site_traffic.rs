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
    hit(&app, "/search", &app.session_for("admin").await.cookie).await;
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
        sqlx::query_scalar::<_, i64>("SELECT CAST(SUM(pv) AS BIGINT) FROM traffic_hours")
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
    let (_, summary) = app
        .page("/api/admin/traffic?summary=true", Some(&admin))
        .await;
    let overview: serde_json::Value = serde_json::from_str(&summary).unwrap();
    assert_eq!(overview["start"], data["start"]);
    assert_eq!(overview["totals"][4], 2);
    assert_eq!(overview["rows"], serde_json::json!([]));
    assert!(!summary.contains("192.0.2.7"));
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

#[tokio::test]
async fn cookie_deduplication_paging_and_role_checks() {
    let app = TestApp::with_trusted_proxy().await;
    let admin = app.session_for("admin").await;
    let editor = app.session_for("editor").await;
    assert_eq!(
        app.get("/api/admin/traffic?export=csv", Some(&editor))
            .await
            .status(),
        403
    );
    for i in 0..51 {
        let cookie = format!("iw_visitor=42dad050-bf34-4a57-96e2-{:012}", i % 2);
        hit(&app, "/", &cookie).await;
    }
    hit(&app, "/tags/does-not-exist", "").await;
    let (_, body) = app
        .page(
            "/api/admin/traffic?traffic=all&page=2&channel=AI%20%E5%8A%A9%E6%89%8B",
            Some(&admin),
        )
        .await;
    let data: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(data["rows"].as_array().unwrap().len(), 1);
    assert_eq!(data["unique"][0], 2);
    assert_eq!(data["unique"][1], 1);
    assert_eq!(data["more"], false);
    let today = data["today"].as_str().unwrap();
    let (_, body) = app
        .page(
            &format!("/api/admin/traffic?start={today}&end={today}"),
            Some(&admin),
        )
        .await;
    let report: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(
        report["trend"][0][1]
            .as_i64()
            .is_some_and(|h| (0..24).contains(&h))
    );
    let res = app
        .post_form(
            "/admin/traffic",
            Some(&admin),
            &[
                ("csrf", &admin.csrf),
                ("action", "settings"),
                ("keep_days", "30"),
                ("exclusions", "not-an-ip"),
            ],
        )
        .await;
    assert_eq!(res.status(), 400);
}

#[tokio::test]
async fn raw_events_confirmation_sessions_and_bursts() {
    let app = TestApp::with_trusted_proxy().await;
    for (id, pending) in [(1, true), (1, false), (1, false), (2, false)] {
        let mut req = Request::post("/api/public/site-view?path=/")
            .header("x-forwarded-for", "192.0.2.7")
            .header(header::USER_AGENT, "Chrome/122.0")
            .header("x-iw-event", format!("42dad050-bf34-4a57-96e2-{id:012}"));
        if pending {
            req = req.header("x-iw-pending", "1").header(
                header::REFERER,
                "https://www.baidu.com/s?wd=rust+blog&token=private",
            );
        }
        assert_eq!(
            app.send(req.body(Body::empty()).unwrap()).await.status(),
            204
        );
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM site_visits WHERE counted=1")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(n, i64::from(!pending));
    }
    hit(&app, "/search", "").await;
    let row:(i64,i64,String,String)=sqlx::query_as("SELECT count(*),count(distinct session_key),min(entry_source),max(keyword) FROM site_visits").fetch_one(&app.pool).await.unwrap();
    assert_eq!(row, (3, 1, "www.baidu.com".into(), "rust blog".into()));
    for _ in 0..5 {
        hit(&app, "/", "").await;
    }
    let bot: i64 = sqlx::query_scalar("SELECT bot FROM site_visits ORDER BY id DESC LIMIT 1")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(bot, 1);
    sqlx::query("UPDATE site_visits SET visited_at=visited_at-1801")
        .execute(&app.pool)
        .await
        .unwrap();
    hit(&app, "/", "").await;
    let n: i64 = sqlx::query_scalar("SELECT count(distinct session_key) FROM site_visits")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(n, 2);
}

#[tokio::test]
async fn same_page_counts_again_after_window_and_does_not_store_arbitrary_queries() {
    let app = TestApp::with_trusted_proxy().await;
    for age in [0, 0, 30] {
        if age == 30 {
            sqlx::query("UPDATE site_visits SET visited_at=visited_at-30")
                .execute(&app.pool)
                .await
                .unwrap();
        }
        let res = app
            .send(
                Request::post("/api/public/site-view?path=/")
                    .header("x-forwarded-for", "192.0.2.9")
                    .header(header::REFERER, "https://fakegoogle.com/?q=private")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
        assert_eq!(res.status(), 204);
    }
    let rows: Vec<(i64, String)> =
        sqlx::query_as("SELECT counted,keyword FROM site_visits ORDER BY id")
            .fetch_all(&app.pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![(1, String::new()), (0, String::new()), (1, String::new())]
    );
}
