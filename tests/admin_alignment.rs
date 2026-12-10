mod common;

use axum::http::{StatusCode, header};
use common::TestApp;

#[tokio::test]
async fn publishing_options_round_trip_and_sort_independent_pages() {
    let app = TestApp::new().await;
    let admin = app.session_for("admin").await;
    for (title, order) in [("Ordered First", "-10"), ("Ordered Last", "10")] {
        let response = app
            .post_form(
                "/admin/pages",
                Some(&admin),
                &[
                    ("_csrf", &admin.csrf),
                    ("title", title),
                    ("body", "Content"),
                    ("published_at", "2020-05-01T08:00:00"),
                    ("action", "publish"),
                    ("page_order", order),
                    ("custom_fields", r#"{"subtitle":"Example"}"#),
                ],
            )
            .await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        let target = response.headers()[header::LOCATION].to_str().unwrap();
        let (status, page) = app.page(target, Some(&admin)).await;
        assert_eq!(status, 200);
        assert!(page.contains("2020-05-01T08:00:00"));
        assert!(page.contains("subtitle"));
    }
    let (_, index) = app.page("/admin/pages", Some(&admin)).await;
    assert!(index.find("Ordered First").unwrap() < index.find("Ordered Last").unwrap());
    let published_at: i64 =
        sqlx::query_scalar("SELECT published_at FROM contents WHERE title = 'Ordered First'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(
        published_at,
        chrono::DateTime::parse_from_rfc3339("2020-05-01T00:00:00Z")
            .unwrap()
            .timestamp()
    );
}

#[tokio::test]
async fn media_references_and_bulk_deletion_work_through_admin() {
    let app = TestApp::new().await;
    let editor = app.session_for("editor").await;
    for name in ["one.txt", "two.txt"] {
        let response = app
            .post_multipart(
                "/admin/media",
                Some(&editor),
                &[],
                &[
                    ("_csrf", None, editor.csrf.as_bytes()),
                    ("file", Some(name), b"attachment"),
                ],
            )
            .await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
    }
    let files: Vec<(i64, String)> = sqlx::query_as("SELECT id, storage_key FROM media ORDER BY id")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE contents SET body = $1 WHERE slug = 'hello-inkwell'")
        .bind(format!("[attachment](/media/{})", files[0].1))
        .execute(&app.pool)
        .await
        .unwrap();
    let (_, view) = app.page("/admin/media", Some(&editor)).await;
    assert!(view.contains("引用内容（1）"));
    let first = files[0].0.to_string();
    let second = files[1].0.to_string();
    let response = app
        .post_form(
            "/admin/media/bulk-delete",
            Some(&editor),
            &[("_csrf", &editor.csrf), ("id", &first), ("id", &second)],
        )
        .await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM media")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    for (_, key) in files {
        assert!(!app.data_dir().join("uploads").join(key).exists());
    }
}

#[tokio::test]
async fn role_changes_revoke_sessions_and_user_removal_preserves_content() {
    let app = TestApp::new().await;
    let admin = app.session_for("admin").await;
    let editor = app.session_for("editor").await;
    assert_eq!(
        app.get("/admin/users", Some(&editor)).await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.get("/admin/users", Some(&admin)).await.status(),
        StatusCode::OK
    );
    let id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE role = 'editor'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let response = app
        .post_form(
            "/admin/users",
            Some(&admin),
            &[
                ("_csrf", &admin.csrf),
                ("username", "reader"),
                ("display_name", "Reader"),
                ("role", "subscriber"),
                ("email", ""),
                ("password", "local-test-password"),
            ],
        )
        .await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    sqlx::query("UPDATE contents SET author_id = $1 WHERE slug = 'hello-inkwell'")
        .bind(id)
        .execute(&app.pool)
        .await
        .unwrap();
    let response = app
        .post_form(
            &format!("/admin/users/{id}"),
            Some(&admin),
            &[
                ("_csrf", &admin.csrf),
                ("display_name", "Reader"),
                ("role", "subscriber"),
                ("email", ""),
                ("password", ""),
            ],
        )
        .await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        app.get("/admin", Some(&editor)).await.status(),
        StatusCode::SEE_OTHER
    );
    let response = app
        .post_form(
            &format!("/admin/users/{id}/delete"),
            Some(&admin),
            &[("_csrf", &admin.csrf)],
        )
        .await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        app.get("/archives/hello-inkwell", None).await.status(),
        StatusCode::OK
    );
    let author: i64 =
        sqlx::query_scalar("SELECT author_id FROM contents WHERE slug = 'hello-inkwell'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_ne!(author, id);
}
