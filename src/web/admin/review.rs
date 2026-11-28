//! The review queue and review verdicts.

use super::*;

pub(super) async fn review_page(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Query(query): Query<AdminListQuery>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> AppResult<Response> {
    let ctx = admin_ctx(
        &state,
        &session,
        "review",
        notice_for(query.notice.as_deref()),
        error_for(query.error.as_deref()),
    )
    .await?;
    let site = ctx.site.clone();
    let (reviews, _) = content::list(
        &state.db,
        &content::ContentFilter {
            review_status: Some("pending".to_string()),
            include_deleted: false,
            include_private: true,
            limit: 100,
            order: content::ContentOrder::UpdatedDesc,
            ..Default::default()
        },
        site.timezone_offset,
    )
    .await?;
    if uri.path() == "/api/admin/review" {
        let reviews: Vec<_> = reviews.iter().map(|item| json!({
            "id": item.content.id, "title": item.content.title, "url": format!("/admin/{}/{}/annotate", kind_to_path(&item.content.kind), item.content.id),
            "kind": item.content.kind, "date": item.updated_label, "excerpt": item.excerpt_text,
        })).collect();
        return Ok(frontend_response(&ctx, json!({ "reviews": reviews })));
    }
    let (comments, _) = comment::list_admin(&state.db, "pending", 50, 0).await?;
    let comments = comments
        .iter()
        .map(|row| CommentAdminView::from_row(row, site.timezone_offset))
        .collect();
    Ok(render(ReviewTemplate {
        ctx,
        reviews,
        comments,
    })?
    .into_response())
}

pub(super) async fn review_submit(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path(id): Path<i64>,
    Form(form): Form<ReviewForm>,
) -> AppResult<Response> {
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    let (verdict, publish) = match form.verdict.as_str() {
        "approved" => ("approved", form.publish.is_some()),
        "changes_requested" => ("changes_requested", false),
        "approve_and_publish" => ("approved", true),
        _ => return Err(AppError::bad_request("非法的审阅结论")),
    };
    let actor = format!("human:{}", session.user.id);
    let current = content::get_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("内容不存在"))?;
    if publish && current.kind != "note" {
        content::approve_and_publish(&state.db, id, form.notes.as_deref(), &actor).await?;
    } else {
        content::set_review(&state.db, id, verdict, form.notes.as_deref(), &actor, true).await?;
    }

    let path = if form.return_to_content.is_some() {
        format!(
            "/admin/{}/{id}/annotate?notice=review_saved#review-verdict",
            kind_to_path(&current.kind)
        )
    } else {
        "/admin/review?notice=review_saved".to_string()
    };
    Ok(Redirect::to(&path).into_response())
}
