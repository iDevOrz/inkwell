mod common;

use axum::http::{StatusCode, header};
use common::{TestApp, body_string};

#[tokio::test]
async fn article_read_model_only_exposes_unpublished_content_to_staff() {
    let app = TestApp::new().await;
    let path = "/api/public/articles/hello-inkwell";
    let public = app.get(path, None).await;
    assert_eq!(public.status(), StatusCode::OK);
    let value: serde_json::Value = serde_json::from_str(&body_string(public).await).unwrap();
    assert_eq!(
        value["canonical"],
        "http://test.local/archives/hello-inkwell"
    );
    assert_eq!(value["is_public"], true);
    assert!(value["html"].as_str().is_some_and(|html| !html.is_empty()));

    sqlx::query("UPDATE contents SET status = 'draft' WHERE slug = 'hello-inkwell'")
        .execute(&app.pool)
        .await
        .unwrap();
    let reader = app.session_for("subscriber").await;
    let editor = app.session_for("editor").await;
    for session in [None, Some(&reader)] {
        assert_eq!(app.get(path, session).await.status(), StatusCode::NOT_FOUND);
    }
    let response = app.get(path, Some(&editor)).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let value: serde_json::Value = serde_json::from_str(&body_string(response).await).unwrap();
    assert_eq!(value["is_public"], false);
}

#[tokio::test]
async fn admin_read_models_require_staff_and_disable_caching() {
    let app = TestApp::new().await;
    let reader = app.session_for("subscriber").await;
    let editor = app.session_for("editor").await;
    for path in [
        "/api/admin/analytics",
        "/api/admin/dashboard",
        "/api/admin/content/posts",
    ] {
        let response = app.get(path, None).await;
        assert!(matches!(
            response.status(),
            StatusCode::SEE_OTHER | StatusCode::UNAUTHORIZED
        ));
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            app.get(path, Some(&reader)).await.status(),
            StatusCode::FORBIDDEN
        );
        let response = app.get(path, Some(&editor)).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    }
}

#[tokio::test]
async fn proposal_diff_read_model_emits_equal_del_and_add_lines() {
    let app = TestApp::new().await;
    let editor = app.session_for("editor").await;
    let created = app
        .tool(
            "content_create",
            serde_json::json!({
                "kind": "post",
                "title": "Diff contract",
                "body": "first\nold line\nlast",
                "status": "draft",
            }),
        )
        .await;
    let post_id = created["structuredContent"]["id"].as_i64().unwrap();
    let proposal = app
        .tool(
            "proposal_create",
            serde_json::json!({
                "content_id": post_id,
                "body": "first\nnew line\nlast",
            }),
        )
        .await;
    let proposal_id = proposal["structuredContent"]["id"].as_i64().unwrap();

    let response = app
        .get(
            &format!("/api/admin/content/posts/{post_id}/proposals/{proposal_id}"),
            Some(&editor),
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body: serde_json::Value = serde_json::from_str(&body_string(response).await).unwrap();
    let kinds: Vec<&str> = body["data"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, vec!["equal", "del", "add", "equal"]);
}
