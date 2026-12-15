//! Post, page and note editing, listing, publishing and live preview.

use super::*;

pub(super) async fn content_list(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path(kind_path): Path<String>,
    Query(query): Query<AdminListQuery>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> AppResult<Response> {
    let Some(kind) = kind_from_path(&kind_path) else {
        return Err(AppError::not_found("页面不存在"));
    };
    let status_filter = query
        .status
        .clone()
        .filter(|value| value == "all" || statuses_for_kind(kind).contains(&value.as_str()))
        .unwrap_or_else(|| "all".to_string());
    let search_query = query.q.clone().unwrap_or_default().trim().to_string();
    let page = query.page.unwrap_or(1).max(1);
    let ctx = admin_ctx(
        &state,
        &session,
        &kind_path,
        notice_for(query.notice.as_deref()),
        error_for(query.error.as_deref()),
    )
    .await?;
    let site = ctx.site.clone();
    let page_size = 20;

    let filter = content::ContentFilter {
        kind: Some(kind.to_string()),
        status: (status_filter != "all").then(|| status_filter.clone()),
        query: (!search_query.is_empty()).then(|| search_query.clone()),
        include_deleted: true,
        include_private: true,
        limit: page_size,
        offset: (page - 1).saturating_mul(page_size),
        order: if kind == "page" {
            content::ContentOrder::PageOrder
        } else {
            content::ContentOrder::UpdatedDesc
        },
        ..Default::default()
    };
    let (items, total) = content::list(&state.db, &filter, site.timezone_offset).await?;
    let counts = build_content_counts(&state.db, kind, &status_filter).await?;
    let suffix = list_query_suffix(&status_filter, &search_query);
    let pagination = Pagination::build(
        &format!("/admin/{kind_path}"),
        (!suffix.is_empty()).then_some(suffix.as_str()),
        page,
        total,
        page_size,
    );

    if uri.path().starts_with("/api/admin/content/") {
        let mut views = HashMap::new();
        if kind == "post" && !items.is_empty() {
            let end = chrono::Utc::now()
                .with_timezone(&site.timezone())
                .date_naive();
            let start = end - chrono::Days::new(29);
            let ids = items.iter().map(|i| i.content.id).collect::<Vec<_>>();
            let mut query = crate::db::QueryBuilder::new(
                "SELECT content_id, CAST(SUM(views-bot_views) AS BIGINT) FROM article_views WHERE day BETWEEN ",
            );
            query.push_bind(start.to_string());
            query.push(" AND ");
            query.push_bind(end.to_string());
            query.push(" AND content_id IN (");
            query.push_bind_list(&ids);
            query.push(") GROUP BY content_id");
            views.extend(
                query
                    .build_query_as::<(i64, i64)>()
                    .fetch_all(&state.db)
                    .await?,
            );
        }
        let items: Vec<_> = items
            .iter()
            .map(|item| {
                json!({
                    "id": item.content.id,
                    "reader_views_30d": views.get(&item.content.id).copied().unwrap_or_default(),
                    "title": item.content.title,
                    "slug": item.content.slug,
                    "status": item.content.status,
                    "status_label": item.content.status_label(),
                    "review_label": item.content.review_label(),
                    "private": item.content.visibility == "private",
                    "url": item.content.admin_url(),
                    "date": item.updated_label,
                    "promoted_id": item.promoted_id,
                })
            })
            .collect();
        return Ok(Json(json!({
            "site_title": ctx.site.title,
            "user": ctx.user,
            "csrf": ctx.csrf,
            "notice": ctx.notice,
            "error": ctx.error,
            "heading": kind_label(kind),
            "items": items,
            "pagination": pagination,
            "status": status_filter,
            "q": search_query,
            "counts": counts,
        }))
        .into_response());
    }

    Ok(render(AdminListTemplate {
        ctx,
        kind: kind.to_string(),
        heading: kind_label(kind).to_string(),
        items,
        pagination,
        status_filter,
        query: search_query,
        base_path: format!("/admin/{kind_path}"),
        counts,
    })?
    .into_response())
}

pub(super) async fn build_content_counts(
    pool: &sqlx::AnyPool,
    kind: &str,
    active: &str,
) -> AppResult<Vec<StatusCount>> {
    let counts = content::count_by_status(pool, kind).await?;
    let total: i64 = counts.values().sum();
    let mut result = vec![StatusCount {
        value: "all".to_string(),
        label: "全部".to_string(),
        count: total,
        active: active == "all",
    }];
    for status in statuses_for_kind(kind) {
        result.push(StatusCount {
            value: status.to_string(),
            label: status_label(status).to_string(),
            count: counts.get(*status).copied().unwrap_or(0),
            active: active == *status,
        });
    }
    Ok(result)
}

pub(super) fn list_query_suffix(status: &str, query: &str) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    if status != "all" {
        serializer.append_pair("status", status);
    }
    if !query.is_empty() {
        serializer.append_pair("q", query);
    }
    serializer.finish()
}

pub(super) async fn content_new(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path(kind_path): Path<String>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> AppResult<Response> {
    let Some(kind) = kind_from_path(&kind_path) else {
        return Err(AppError::not_found("页面不存在"));
    };
    let model = edit_model(
        &state,
        &session,
        kind,
        &kind_path,
        None,
        ContentFormView::empty(kind),
        None,
        None,
    )
    .await?;
    if uri.path().starts_with("/api/admin/") {
        return Ok(frontend_response(&model.ctx, editor_json(&model)));
    }
    Ok(render(model)?.into_response())
}

pub(super) async fn content_edit(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path((kind_path, id)): Path<(String, i64)>,
    Query(query): Query<AdminListQuery>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> AppResult<Response> {
    let Some(kind) = kind_from_path(&kind_path) else {
        return Err(AppError::not_found("页面不存在"));
    };
    let site = settings::load(&state.db, &state.config.site_url).await?;
    let view = content::get_view(&state.db, id, site.timezone_offset, true).await?;
    if view.content.kind != kind {
        return Err(AppError::not_found("内容不存在"));
    }
    let form = form_from_view(&view, site.timezone_offset);
    let model = edit_model(
        &state,
        &session,
        kind,
        &kind_path,
        Some(view),
        form,
        notice_for(query.notice.as_deref()),
        None,
    )
    .await?;
    if uri.path().starts_with("/api/admin/") {
        return Ok(frontend_response(&model.ctx, editor_json(&model)));
    }
    Ok(render(model)?.into_response())
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn edit_response(
    state: &AppState,
    session: &AuthSession,
    kind: &str,
    kind_path: &str,
    item: Option<crate::models::ContentView>,
    form: ContentFormView,
    notice: Option<String>,
    error: Option<String>,
) -> AppResult<Response> {
    let model = edit_model(state, session, kind, kind_path, item, form, notice, error).await?;
    Ok(render(model)?.into_response())
}

#[allow(clippy::too_many_arguments)]
async fn edit_model(
    state: &AppState,
    session: &AuthSession,
    kind: &str,
    kind_path: &str,
    item: Option<crate::models::ContentView>,
    form: ContentFormView,
    notice: Option<String>,
    error: Option<String>,
) -> AppResult<EditTemplate> {
    let ctx = admin_ctx(state, session, kind_path, notice, error.clone()).await?;
    let site = ctx.site.clone();
    let all_tags = term::list(&state.db)
        .await?
        .into_iter()
        .map(|term| term.term)
        .collect();

    let revisions = match &item {
        Some(item) => revision::list(&state.db, item.content.id, 10)
            .await?
            .iter()
            .map(|revision| revision_view(revision, site.timezone_offset))
            .collect(),
        None => Vec::new(),
    };

    let proposals = match &item {
        Some(item) => proposal::list_for_content(&state.db, item.content.id, None)
            .await?
            .iter()
            .map(|proposal| proposal_view(proposal, site.timezone_offset))
            .collect(),
        None => Vec::new(),
    };

    let promoted = match &item {
        Some(item) => match item.content.promoted_to_id {
            Some(post_id) => {
                content::get_by_id(&state.db, post_id)
                    .await?
                    .map(|post| PromotedInfo {
                        id: post.id,
                        title: post.title,
                        slug: post.slug,
                    })
            }
            None => None,
        },
        None => None,
    };

    let source_note = match &item {
        Some(item) => match item.content.source_note_id {
            Some(note_id) => {
                content::get_by_id(&state.db, note_id)
                    .await?
                    .map(|note| SourceNoteInfo {
                        id: note.id,
                        title: note.title,
                    })
            }
            None => None,
        },
        None => None,
    };

    let statuses = status_options(kind, &form.status);
    let visibilities = visibility_options(&form.visibility);
    let reviews = crate::web::views::review_options(&form.review_status);

    Ok(EditTemplate {
        ctx,
        kind: kind.to_string(),
        kind_label: kind_label(kind).to_string(),
        kind_path: kind_path.to_string(),
        content_id: item.as_ref().map(|item| item.content.id),
        is_new: item.is_none(),
        item,
        form,
        all_tags,
        statuses,
        visibilities,
        reviews,
        revisions,
        proposals,
        promoted,
        source_note,
        error,
    })
}

fn editor_json(model: &EditTemplate) -> serde_json::Value {
    let item = model.item.as_ref().map(|item| json!({
        "author": item.author_name, "created": item.created_label, "updated": item.updated_label,
        "published": item.published_label, "url": model.ctx.site.content_path(&item.content),
        "backlinks": item.backlinks.iter().map(|link| json!({
            "title": link.content.title, "href": link.content.admin_url()
        })).collect::<Vec<_>>(),
        "outgoing": item.outgoing.iter().map(|link| json!({
            "title": link.title, "href": link.target_admin_url
        })).collect::<Vec<_>>(),
    }));
    json!({
        "heading": model.kind_label, "id": model.content_id, "item": item, "form": model.form,
        "link_prefix": match model.kind_path.as_str() {
            "posts" => model.ctx.site.post_path(""),
            "pages" => "/pages/".to_string(),
            _ => String::new(),
        },
        "categories": [],
        "tags": model.all_tags.iter().map(|tag| json!({
            "id": tag.id, "name": tag.name, "input_value": format_tag_name(&tag.name),
        })).collect::<Vec<_>>(),
        "statuses": model.statuses, "visibilities": model.visibilities, "reviews": model.reviews,
        "revisions": model.revisions, "proposals": model.proposals, "promoted": model.promoted,
        "source_note": model.source_note,
    })
}

fn form_from_view(view: &crate::models::ContentView, timezone_offset: i32) -> ContentFormView {
    let metadata: serde_json::Value =
        serde_json::from_str(&view.content.metadata).unwrap_or_default();
    ContentFormView {
        title: view.content.title.clone(),
        slug: view.content.slug.clone(),
        body: view.content.body.clone(),
        expected_updated_at: Some(view.content.updated_at),
        published_at: view
            .content
            .published_at
            .map(|ts| crate::util::format_date(ts, timezone_offset, "%Y-%m-%dT%H:%M:%S"))
            .unwrap_or_default(),
        page_order: metadata["page_order"]
            .as_i64()
            .map(|n| n.to_string())
            .unwrap_or_default(),
        custom_fields: metadata["custom_fields"]
            .as_object()
            .map(|fields| serde_json::to_string_pretty(fields).unwrap_or_default())
            .unwrap_or_default(),
        excerpt: view.content.excerpt.clone().unwrap_or_default(),
        status: view.content.status.clone(),
        visibility: view.content.visibility.clone(),
        review_status: view.content.review_status.clone(),
        review_notes: view.content.review_notes.clone().unwrap_or_default(),
        allow_comments: view.content.allow_comments != 0,
        tags: view
            .tags
            .iter()
            .map(|term| format_tag_name(&term.name))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

pub(super) fn form_from_submission(form: &ContentForm, kind: &str) -> ContentFormView {
    ContentFormView {
        title: form.title.clone(),
        slug: form.slug.clone().unwrap_or_default(),
        body: form.body.clone(),
        expected_updated_at: form.expected_updated_at,
        published_at: form.published_at.clone().unwrap_or_default(),
        page_order: form.page_order.clone().unwrap_or_default(),
        custom_fields: form.custom_fields.clone().unwrap_or_default(),
        excerpt: form.excerpt.clone().unwrap_or_default(),
        status: form
            .status
            .clone()
            .filter(|value| is_valid_status(kind, value))
            .unwrap_or_else(|| default_status(kind).to_string()),
        visibility: form
            .visibility
            .clone()
            .unwrap_or_else(|| "public".to_string()),
        review_status: form
            .review_status
            .clone()
            .filter(|value| REVIEW_STATUSES.contains(&value.as_str()))
            .unwrap_or_else(|| "none".to_string()),
        review_notes: form.review_notes.clone().unwrap_or_default(),
        allow_comments: form.allow_comments.is_some(),
        tags: form.tags.clone().unwrap_or_default(),
    }
}

pub(super) fn resolved_status(kind: &str, form: &ContentForm) -> (String, String) {
    let action = form.action.as_deref().unwrap_or("save");
    let mut status = form
        .status
        .clone()
        .filter(|value| is_valid_status(kind, value))
        .unwrap_or_else(|| default_status(kind).to_string());
    let mut review_status = form
        .review_status
        .clone()
        .filter(|value| REVIEW_STATUSES.contains(&value.as_str()))
        .unwrap_or_else(|| "none".to_string());

    if action == "publish" && kind != "note" {
        status = "published".to_string();
        review_status = "approved".to_string();
    } else if action == "submit_review" {
        review_status = "pending".to_string();
    }

    (status, review_status)
}

fn format_tag_name(name: &str) -> String {
    if name.contains([',', '，', '"']) {
        format!("\"{}\"", name.replace('"', "\"\""))
    } else {
        name.to_string()
    }
}

pub(super) fn parse_tags(value: Option<&str>) -> Vec<String> {
    let mut names = Vec::new();
    let mut name = String::new();
    let mut quoted = false;
    let mut chars = value.unwrap_or("").chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                name.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if name.trim().is_empty() => quoted = true,
            ',' | '，' if !quoted => names.push(std::mem::take(&mut name)),
            _ => name.push(character),
        }
    }
    names.push(name);

    let mut seen = HashSet::new();
    names
        .into_iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && seen.insert(value.clone()))
        .collect()
}

async fn publishing_options(
    state: &AppState,
    kind: &str,
    form: &ContentForm,
) -> AppResult<content::PublishingOptions> {
    use chrono::{NaiveDateTime, TimeZone};

    let mut options = content::PublishingOptions::default();
    if let Some(value) = form
        .published_at
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        let value = NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S")
            .or_else(|_| NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M"))
            .map_err(|_| AppError::bad_request("发布日期格式无效"))?;
        let site = settings::load(&state.db, &state.config.site_url).await?;
        options.published_at = site
            .timezone()
            .from_local_datetime(&value)
            .single()
            .map(|date| date.timestamp());
        if options
            .published_at
            .is_some_and(|ts| ts > crate::util::now_ts())
        {
            return Err(AppError::bad_request("发布日期不能在未来"));
        }
    }
    if kind == "page"
        && let Some(value) = form.page_order.as_deref()
    {
        options.page_order = Some(if value.trim().is_empty() {
            0
        } else {
            value
                .trim()
                .parse()
                .map_err(|_| AppError::bad_request("页面排序必须为整数"))?
        });
    }
    if let Some(value) = form.custom_fields.as_deref().map(str::trim) {
        options.custom_fields = Some(if value.is_empty() {
            Default::default()
        } else {
            serde_json::from_str(value)
                .map_err(|_| AppError::bad_request("自定义字段必须是 JSON 对象"))?
        });
    }
    Ok(options)
}

pub(super) async fn content_create(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path(kind_path): Path<String>,
    Form(form): Form<ContentForm>,
) -> AppResult<Response> {
    let Some(kind) = kind_from_path(&kind_path) else {
        return Err(AppError::not_found("页面不存在"));
    };
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    let (status, review_status) = resolved_status(kind, &form);
    let form_view = form_from_submission(&form, kind);
    let input = content::ContentInput {
        kind: kind.to_string(),
        title: form.title.clone(),
        slug: form.slug.clone().filter(|value| !value.trim().is_empty()),
        body: form.body.clone(),
        excerpt: form
            .excerpt
            .clone()
            .filter(|value| !value.trim().is_empty()),
        status: Some(status.clone()),
        visibility: Some(
            form.visibility
                .clone()
                .unwrap_or_else(|| "public".to_string()),
        ),
        review_status: Some(review_status),
        review_notes: form
            .review_notes
            .clone()
            .filter(|value| !value.trim().is_empty()),
        allow_comments: Some(form.allow_comments.is_some()),
        category: form.category.clone(),
        tags: parse_tags(form.tags.as_deref()),
        author_id: session.user.id,
        actor: format!("human:{}", session.user.id),
        source_note_id: None,
    };

    let result = match publishing_options(&state, kind, &form).await {
        Ok(options) => content::create_with_options(&state.db, input, options).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(id) => Ok(
            Redirect::to(&format!("/admin/{kind_path}/{id}/edit?notice=created")).into_response(),
        ),
        Err(error) => {
            edit_response(
                &state,
                &session,
                kind,
                &kind_path,
                None,
                form_view,
                None,
                Some(error.message()),
            )
            .await
        }
    }
}

pub(super) async fn content_update(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path((kind_path, id)): Path<(String, i64)>,
    Form(form): Form<ContentForm>,
) -> AppResult<Response> {
    let Some(kind) = kind_from_path(&kind_path) else {
        return Err(AppError::not_found("页面不存在"));
    };
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    let current = content::get_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("内容不存在"))?;
    if current.kind != kind {
        return Err(AppError::not_found("内容不存在"));
    }

    let action = form.action.as_deref().unwrap_or("save");
    let (status, review_status) = resolved_status(kind, &form);
    let patch = content::ContentPatch {
        title: Some(form.title.clone()),
        slug: form.slug.clone().filter(|value| !value.trim().is_empty()),
        body: Some(form.body.clone()),
        excerpt: Some(form.excerpt.clone().unwrap_or_default()),
        status: Some(status),
        visibility: Some(
            form.visibility
                .clone()
                .unwrap_or_else(|| "public".to_string()),
        ),
        review_status: Some(review_status),
        review_notes: Some(form.review_notes.clone().unwrap_or_default()),
        allow_comments: Some(form.allow_comments.is_some()),
        category: form.category.clone(),
        tags: Some(parse_tags(form.tags.as_deref())),
        actor: format!("human:{}", session.user.id),
        expected_updated_at: form.expected_updated_at,
        revision_note: Some(
            if action == "publish" {
                "发布"
            } else if action == "submit_review" {
                "提交 review"
            } else {
                "更新"
            }
            .to_string(),
        ),
    };

    let result = match publishing_options(&state, kind, &form).await {
        Ok(options) => content::update_with_options(&state.db, id, patch, options).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(updated) => {
            let notice = if action == "publish" && updated.status == "published" {
                "published"
            } else {
                "saved"
            };
            Ok(
                Redirect::to(&format!("/admin/{kind_path}/{id}/edit?notice={notice}"))
                    .into_response(),
            )
        }
        Err(error) => {
            let site = settings::load(&state.db, &state.config.site_url).await?;
            let view = content::get_view(&state.db, id, site.timezone_offset, true).await?;
            edit_response(
                &state,
                &session,
                kind,
                &kind_path,
                Some(view),
                form_from_submission(&form, kind),
                None,
                Some(error.message()),
            )
            .await
        }
    }
}

pub(super) async fn content_delete(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path((kind_path, id)): Path<(String, i64)>,
    Form(form): Form<ActionForm>,
) -> AppResult<Response> {
    let Some(kind) = kind_from_path(&kind_path) else {
        return Err(AppError::not_found("页面不存在"));
    };
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    let current = content::get_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("内容不存在"))?;
    if current.kind != kind {
        return Err(AppError::not_found("内容不存在"));
    }

    if form.permanent.as_deref() == Some("1") && current.status == "trash" {
        content::delete_permanent(&state.db, id).await?;
        Ok(Redirect::to(&format!("/admin/{kind_path}?notice=permanently_deleted")).into_response())
    } else {
        content::trash(&state.db, id, &format!("human:{}", session.user.id)).await?;
        Ok(Redirect::to(&format!("/admin/{kind_path}?notice=deleted")).into_response())
    }
}

pub(super) async fn content_restore(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path((kind_path, id)): Path<(String, i64)>,
    Form(form): Form<ActionForm>,
) -> AppResult<Response> {
    let Some(kind) = kind_from_path(&kind_path) else {
        return Err(AppError::not_found("页面不存在"));
    };
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    let current = content::get_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("内容不存在"))?;
    if current.kind != kind {
        return Err(AppError::not_found("内容不存在"));
    }
    content::restore(&state.db, id, &format!("human:{}", session.user.id)).await?;
    Ok(Redirect::to(&format!("/admin/{kind_path}?notice=restored")).into_response())
}

pub(super) async fn content_publish(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path((kind_path, id)): Path<(String, i64)>,
    Form(form): Form<ActionForm>,
) -> AppResult<Response> {
    let Some(kind) = kind_from_path(&kind_path) else {
        return Err(AppError::not_found("页面不存在"));
    };
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    let current = content::get_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("内容不存在"))?;
    if current.kind != kind {
        return Err(AppError::not_found("内容不存在"));
    }
    content::publish(&state.db, id, &format!("human:{}", session.user.id)).await?;
    Ok(Redirect::to(&format!("/admin/{kind_path}/{id}/edit?notice=published")).into_response())
}

pub(super) async fn note_promote(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path(id): Path<i64>,
    Form(form): Form<PromoteForm>,
) -> AppResult<Response> {
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    let note = content::get_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("笔记不存在"))?;
    if note.kind != "note" {
        return Err(AppError::bad_request("只有笔记可以转为文章"));
    }

    let status = if form.status.as_deref() == Some("published") {
        "published"
    } else {
        "draft"
    };
    let result = content::promote_note(
        &state.db,
        id,
        content::PromoteOptions {
            title: form.title.filter(|value| !value.trim().is_empty()),
            slug: form.slug.filter(|value| !value.trim().is_empty()),
            status: status.to_string(),
            sync: form.sync.is_some(),
            can_publish: true,
            actor: format!("human:{}", session.user.id),
        },
    )
    .await?;

    let notice = if result.created { "promoted" } else { "synced" };
    Ok(Redirect::to(&format!("/admin/posts/{}/edit?notice={notice}", result.id)).into_response())
}

pub(super) async fn preview(
    AdminSession(session): AdminSession,
    headers: HeaderMap,
    Json(request): Json<PreviewRequest>,
) -> AppResult<Html<String>> {
    let token = headers
        .get("x-csrf-token")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    verify_csrf(&session, token)?;
    let html = markdown::render_markdown(&request.body, &HashMap::new());
    Ok(Html(html))
}
