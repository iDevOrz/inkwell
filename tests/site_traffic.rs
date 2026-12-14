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
