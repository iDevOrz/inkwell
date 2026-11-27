//! Single post and page views.

use super::*;
use axum::http::{Method, header::REFERER};
use url::Url;

fn source_domain(headers: &HeaderMap, site_url: &str) -> String {
    let Some(source) = headers
        .get(REFERER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| Url::parse(value).ok())
        .filter(|url| matches!(url.scheme(), "http" | "https"))
    else {
        return String::new();
    };

    let site = Url::parse(site_url).ok();
    let site_host = site.as_ref().and_then(Url::host_str);
    source
        .host_str()
        .filter(|host| Some(*host) != site_host && host.len() <= 253)
        .unwrap_or_default()
        .to_string()
}

/// Drafts and private content are visible only to back-office roles.
pub(super) fn can_view(content: &Content, session: Option<&AuthSession>) -> bool {
    content.is_public() || session.is_some_and(AuthSession::can_manage_content)
}

pub async fn post(
    State(state): State<AppState>,
    OptionalUser(session): OptionalUser,
    Path(slug): Path<String>,
    Query(query): Query<ListQuery>,
    method: Method,
    headers: HeaderMap,
) -> AppResult<Response> {
    let (notice, error) = query_messages(&query);
    let Some(content_row) = content::get_by_slug(&state.db, &slug).await? else {
        return not_found_page(&state, session.as_ref(), &format!("/archives/{slug}")).await;
    };
    if content_row.kind != "post" || !can_view(&content_row, session.as_ref()) {
        return not_found_page(&state, session.as_ref(), &format!("/archives/{slug}")).await;
    }

    let ctx = PublicCtx::load(
        &state,
        session.as_ref(),
        &format!("/archives/{slug}"),
        notice,
        error,
    )
    .await?;
    let site = ctx.site.clone();
    let post = content::get_view(
        &state.db,
        content_row.id,
        site.timezone_offset,
        session
            .as_ref()
            .is_some_and(AuthSession::can_manage_content),
    )
    .await?;

    let comment_rows = comment::list_for_content(&state.db, post.content.id, "approved").await?;
    let comment_count = comment_rows.len() as i64;
    let comment_tree = comment::build_tree(comment_rows);
    let comments = flatten_comments(comment_tree, 0, site.timezone_offset);

    let reply_to = query.reply.and_then(|reply_id| {
        comments
            .iter()
            .find(|item| item.comment.id == reply_id)
            .cloned()
    });
    let parent_id = reply_to.as_ref().map(|item| item.comment.id).unwrap_or(0);

    let comment_form = CommentFormView {
        content_id: post.content.id,
        parent_id,
        author: String::new(),
        email: String::new(),
        url: String::new(),
        body: String::new(),
        reply_author: reply_to.as_ref().map(|item| item.comment.author.clone()),
    };

    let (older, newer) = content::adjacent_posts(&state.db, &post.content).await?;
    let prev = older.map(|(title, slug)| PostLink { title, slug });
    let next = newer.map(|(title, slug)| PostLink { title, slug });

    let template = PostTemplate {
        ctx,
        post,
        comments,
        comment_count,
        comment_form,
        reply_to,
        canonical: format!("{}{}", site.site_url, site.post_path(&slug)),
        prev,
        next,
    };
    let response = render(template)?.into_response();
    if method == Method::GET
        && content_row.is_public()
        && !session
            .as_ref()
            .is_some_and(AuthSession::can_manage_content)
    {
        let day = chrono::Utc::now()
            .with_timezone(&site.timezone())
            .date_naive();
        let source = source_domain(&headers, &site.site_url);
        if let Err(error) =
            crate::repo::analytics::record(&state.db, day, content_row.id, &source).await
        {
            tracing::warn!(%error, "article view aggregation failed");
        }
    }
    Ok(response)
}

pub async fn page(
    State(state): State<AppState>,
    OptionalUser(session): OptionalUser,
    Path(slug): Path<String>,
) -> AppResult<Response> {
    let Some(content_row) = content::get_by_slug(&state.db, &slug).await? else {
        return not_found_page(&state, session.as_ref(), &format!("/pages/{slug}")).await;
    };
    if content_row.kind != "page" || !can_view(&content_row, session.as_ref()) {
        return not_found_page(&state, session.as_ref(), &format!("/pages/{slug}")).await;
    }

    let ctx = PublicCtx::load(
        &state,
        session.as_ref(),
        &format!("/pages/{slug}"),
        None,
        None,
    )
    .await?;
    let site = ctx.site.clone();
    let page = content::get_view(
        &state.db,
        content_row.id,
        site.timezone_offset,
        session
            .as_ref()
            .is_some_and(AuthSession::can_manage_content),
    )
    .await?;
    let template = PageTemplate {
        ctx,
        page,
        canonical: format!("{}/pages/{}", site.site_url, slug),
    };
    Ok(render(template)?.into_response())
}
