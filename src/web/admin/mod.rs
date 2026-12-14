use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;

use axum::extract::{ConnectInfo, DefaultBodyLimit, Multipart, Path, Query, State};
use axum::http::HeaderMap;
use axum::http::header::SET_COOKIE;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::auth::{
    AdminSession, AuthSession, LOGIN_CSRF_COOKIE, OptionalUser, check_login_password,
    clear_legacy_session_cookie, clear_login_csrf_cookie, clear_session_cookie, cookie_value,
    create_verified_session, delete_session, hash_password_async, login_csrf_cookie,
    session_cookie, verify_csrf,
};
use crate::error::{AppError, AppResult};
use crate::markdown;
use crate::models::{
    COMMENT_STATUSES, Pagination, REVIEW_STATUSES, annotation_status_label, comment_status_label,
    default_status, is_valid_status, kind_from_path, kind_label, kind_to_path, status_label,
    statuses_for_kind,
};
use crate::repo::annotation::{self, AnnotationInput};
use crate::repo::proposal;
use crate::repo::{comment, content, media, revision, stats, term, token, user};
use crate::settings::{self, SiteSettings};
use crate::state::AppState;
use crate::util::{
    client_ip, constant_time_eq, format_datetime, random_token, safe_next, user_agent,
};

use super::templates::{
    AdminListTemplate, AnnotateTemplate, AnnotationQueueView, AnnotationReplyView, AnnotationView,
    AnnotationsTemplate, CommentAdminView, CommentsTemplate, ContentFormView, DashboardTemplate,
    DiffLine, DiffTemplate, EditTemplate, LoginTemplate, MediaTemplate, MediaView,
    PasswordTemplate, ProfileTemplate, PromotedInfo, ProposalDiffTemplate, ProposalView,
    ReviewTemplate, ScopeOption, SettingsTemplate, SourceNoteInfo, StatusCount, TermsTemplate,
    TokenView, TokensTemplate, render, revision_view,
};
use super::views::{
    AdminCtx, actor_label, error_for, notice_for, status_options, visibility_options,
};
use similar::{ChangeTag, TextDiff};

mod analytics;
mod annotations;
mod comments;
mod contents;
mod forms;
mod media_library;
mod proposals;
mod review;
mod session;
mod site_settings;
mod terms;
mod tokens;
mod traffic;
mod users;

use annotations::*;
use comments::*;
use contents::*;
use forms::*;
use media_library::*;
use proposals::*;
use review::*;
use session::*;
use site_settings::*;
use terms::*;
use tokens::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/login", get(login_page).post(login_submit))
        .route("/api/admin/login-form", get(login_model))
        .route("/admin/logout", post(logout))
        .route("/admin", get(dashboard))
        .route("/api/admin/profile", get(profile_page))
        .route("/api/admin/password", get(password_page))
        .route("/api/admin/comments", get(comments_page))
        .route("/api/admin/terms", get(terms_page))
        .route("/api/admin/media", get(media_page))
        .route("/api/admin/backup", get(backup_page))
        .route("/api/admin/review", get(review_page))
        .route("/api/admin/annotations", get(annotations_page))
        .route(
            "/api/admin/content/{kind}/{id}/annotate",
            get(annotate_page),
        )
        .route(
            "/api/admin/content/{kind}/{id}/proposals/{proposal_id}",
            get(proposal_diff),
        )
        .route(
            "/api/admin/content/{kind}/{id}/revisions/{revision_id}",
            get(revision_diff),
        )
        .route("/api/admin/dashboard", get(dashboard))
        .route("/api/admin/tokens", get(tokens_page).post(token_create))
        .route("/api/admin/settings", get(settings_page))
        .route("/api/admin/users", get(users::users_page))
        .route("/api/admin/content/{kind}", get(content_list))
        .route("/api/admin/content/{kind}/new", get(content_new))
        .route("/api/admin/content/{kind}/{id}/edit", get(content_edit))
        .route("/admin/analytics", get(analytics::analytics_page))
        .route("/api/admin/analytics", get(analytics::analytics_json))
        .route("/api/admin/traffic", get(traffic::report))
        .route("/admin/traffic", post(traffic::edit))
        .route(
            "/admin/users",
            get(users::users_page).post(users::user_create),
        )
        .route("/admin/users/{id}", post(users::user_update))
        .route("/admin/users/{id}/{action}", post(users::user_action))
        .route("/admin/profile", get(profile_page).post(profile_submit))
        .route("/admin/password", get(password_page).post(password_submit))
        .route("/admin/review", get(review_page))
        .route("/admin/review/{id}", post(review_submit))
        .route("/admin/annotations", get(annotations_page))
        .route("/admin/annotations/{id}/reply", post(annotation_reply))
        .route("/admin/annotations/{id}/resolve", post(annotation_resolve))
        .route("/admin/annotations/{id}/reopen", post(annotation_reopen))
        .route("/admin/comments", get(comments_page))
        .route("/admin/comments/{id}/status", post(comment_status))
        .route("/admin/terms", get(terms_page).post(term_create))
        .route("/admin/terms/{id}", post(term_update))
        .route("/admin/terms/{id}/delete", post(term_delete))
        .route("/admin/backup", get(backup_page))
        .route("/admin/settings", get(settings_page).post(settings_submit))
        .route(
            "/admin/media",
            get(media_page)
                .post(media_upload)
                .layer(DefaultBodyLimit::max(
                    crate::config::MAX_UPLOAD_REQUEST_BYTES,
                )),
        )
        .route("/admin/media/bulk-delete", post(media_bulk_delete))
        .route("/admin/media/{id}/delete", post(media_delete))
        .route("/admin/tokens", get(tokens_page).post(token_create))
        .route("/admin/tokens/{id}/revoke", post(token_revoke))
        .route("/admin/preview", post(preview))
        .route("/admin/vditor/preview", post(vditor_preview))
        .route(
            "/admin/vditor/upload",
            post(vditor_upload).layer(DefaultBodyLimit::max(
                crate::config::MAX_UPLOAD_REQUEST_BYTES,
            )),
        )
        .route("/admin/notes/{id}/promote", post(note_promote))
        .route("/admin/{kind}", get(content_list).post(content_create))
        .route("/admin/{kind}/new", get(content_new))
        .route("/admin/{kind}/{id}/edit", get(content_edit))
        .route("/admin/{kind}/{id}/annotate", get(annotate_page))
        .route("/admin/{kind}/{id}/annotations", post(annotation_create))
        .route(
            "/admin/{kind}/{id}/revisions/{revision_id}",
            get(revision_diff),
        )
        .route(
            "/admin/{kind}/{id}/proposals/{proposal_id}",
            get(proposal_diff),
        )
        .route(
            "/admin/{kind}/{id}/proposals/{proposal_id}/apply",
            post(proposal_apply),
        )
        .route(
            "/admin/{kind}/{id}/proposals/{proposal_id}/reject",
            post(proposal_reject),
        )
        .route("/admin/{kind}/{id}", post(content_update))
        .route("/admin/{kind}/{id}/delete", post(content_delete))
        .route("/admin/{kind}/{id}/restore", post(content_restore))
        .route("/admin/{kind}/{id}/publish", post(content_publish))
}

async fn admin_ctx(
    state: &AppState,
    session: &AuthSession,
    active: &str,
    notice: Option<String>,
    error: Option<String>,
) -> AppResult<AdminCtx> {
    AdminCtx::load(state, session, active, notice, error).await
}

async fn dashboard(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> AppResult<Response> {
    let ctx = admin_ctx(&state, &session, "dashboard", None, None).await?;
    let stats = stats::load(&state.db).await?;
    let (reviews, _) = content::list(
        &state.db,
        &content::ContentFilter {
            review_status: Some("pending".to_string()),
            include_deleted: false,
            include_private: true,
            limit: 5,
            order: content::ContentOrder::UpdatedDesc,
            ..Default::default()
        },
        ctx.site.timezone_offset,
    )
    .await?;
    let (comments, _) = comment::list_admin(&state.db, "pending", 5, 0).await?;
    let comments: Vec<_> = comments
        .iter()
        .map(|row| CommentAdminView::from_row(row, ctx.site.timezone_offset))
        .collect();
    let (recent_posts, _) = content::list(
        &state.db,
        &content::ContentFilter {
            kind: Some("post".to_string()),
            include_deleted: false,
            include_private: true,
            limit: 5,
            order: content::ContentOrder::UpdatedDesc,
            ..Default::default()
        },
        ctx.site.timezone_offset,
    )
    .await?;

    if uri.path() == "/api/admin/dashboard" {
        let summaries = |items: &[crate::models::ContentSummary]| -> Vec<_> {
            items
                .iter()
                .map(|item| {
                    json!({
                        "id": item.content.id,
                        "title": item.content.title,
                        "url": item.content.admin_url(),
                        "status": item.content.status_label(),
                        "date": item.updated_label,
                    })
                })
                .collect()
        };
        let comments: Vec<_> = comments
            .iter()
            .map(|item: &CommentAdminView| {
                json!({
                    "id": item.id,
                    "author": item.author,
                    "body": item.body,
                    "title": item.content_title,
                    "url": item.content_admin_url,
                    "date": item.created_label,
                })
            })
            .collect();
        return Ok(Json(json!({
            "site_title": ctx.site.title,
            "user": ctx.user,
            "csrf": ctx.csrf,
            "stats": stats,
            "reviews": summaries(&reviews),
            "recent_posts": summaries(&recent_posts),
            "comments": comments,
        }))
        .into_response());
    }

    Ok(render(DashboardTemplate {
        ctx,
        stats,
        reviews,
        comments,
        recent_posts,
    })?
    .into_response())
}

fn frontend_response(ctx: &AdminCtx, data: serde_json::Value) -> Response {
    Json(json!({
        "site_title": ctx.site.title, "user": ctx.user, "csrf": ctx.csrf,
        "notice": ctx.notice, "error": ctx.error, "data": data,
    }))
    .into_response()
}
