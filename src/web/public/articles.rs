//! Single post and page views.

use super::*;
use axum::{
    extract::RawQuery,
    http::{Method, header::REFERER},
};
use url::Url;

fn visit_source(headers: &HeaderMap, site_url: &str, query: Option<&str>) -> String {
    let utm = url::form_urlencoded::parse(query.unwrap_or_default().as_bytes())
        .find_map(|(key, value)| (key == "utm_source").then_some(value));
    if let Some(source) = utm
        && !source.is_empty()
        && source.len() <= 80
        && source
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    {
        return format!(":utm:{}", source.to_ascii_lowercase());
    }
    let Some(source) = headers
        .get(REFERER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| Url::parse(value).ok())
        .filter(|url| matches!(url.scheme(), "http" | "https"))
    else {
        return ":unknown".to_string();
    };
    let site = Url::parse(site_url).ok();
    match source.host_str() {
        Some(host) if Some(host) == site.as_ref().and_then(Url::host_str) => {
            ":internal".to_string()
        }
        Some(host) if host.len() <= 253 => host.to_string(),
        _ => ":unknown".to_string(),
    }
}

/// Drafts and private content are visible only to back-office roles.
pub(super) fn can_view(content: &Content, session: Option<&AuthSession>) -> bool {
    content.is_public() || session.is_some_and(AuthSession::can_manage_content)
}

pub async fn post(
    State(state): State<AppState>,
    OptionalUser(session): OptionalUser,
    Path(slug): Path<String>,
    (Query(query), RawQuery(raw_query)): (Query<ListQuery>, RawQuery),
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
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
        let ip = client_ip(&headers, peer, state.config.trust_proxy_headers);
        record_article_view(
            &state,
            &site,
            &content_row,
            &headers,
            raw_query.as_deref(),
            Some(&ip),
        )
        .await;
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

/// Read model shared by the React article and independent page routes.
pub async fn article_json(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    OptionalUser(session): OptionalUser,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> AppResult<Response> {
    let is_post = uri.path().starts_with("/api/public/articles/");
    let kind = if is_post { "post" } else { "page" };
    let content_row = content::get_by_slug(&state.db, &slug)
        .await?
        .filter(|row| row.kind == kind && can_view(row, session.as_ref()))
        .ok_or_else(|| AppError::not_found("文章不存在"))?;
    let site = crate::settings::load(&state.db, &state.config.site_url).await?;
    let staff = session
        .as_ref()
        .is_some_and(AuthSession::can_manage_content);
    let post = content::get_view(&state.db, content_row.id, site.timezone_offset, staff).await?;
    if post.content.kind != kind || !can_view(&post.content, session.as_ref()) {
        return Err(AppError::not_found("文章不存在"));
    }
    let headings: Vec<_> = post.headings.iter().map(|heading| {
        serde_json::json!({ "id": heading.id, "label": heading.label, "level": heading.level })
    }).collect();
    let comments = if is_post {
        comment::list_for_content(&state.db, post.content.id, "approved").await?
    } else {
        Vec::new()
    };
    let comments: Vec<_> = flatten_comments(comment::build_tree(comments), 0, site.timezone_offset)
        .into_iter()
        .map(|item| {
            serde_json::json!({
                "id": item.comment.id,
                "author": item.comment.author,
                "body": item.comment.body,
                "date": item.created_label,
                "depth": item.depth,
            })
        })
        .collect();
    let (older, newer) = if is_post {
        content::adjacent_posts(&state.db, &post.content).await?
    } else {
        (None, None)
    };
    let path = if is_post {
        site.post_path(&post.content.slug)
    } else {
        format!("/pages/{}", path_segment(&post.content.slug))
    };
    let article_link = |(title, slug): (String, String)| serde_json::json!({ "title": title, "path": site.post_path(&slug) });
    Ok(axum::Json(serde_json::json!({
        "id": post.content.id,
        "title": post.content.title,
        "description": post.excerpt_text,
        "canonical": format!("{}{}", site.site_url, path),
        "path": path,
        "is_public": post.content.is_public(),
        "is_post": is_post,
        "html": post.html,
        "site_title": site.title,
        "site_description": site.description,
        "year": site.copyright_year(),
        "avatar_url": site.avatar_url,
        "icp_number": site.icp_number,
        "footer_text": site.footer_text,
        "published_label": post.published_label,
        "reading_minutes": post.reading_minutes,
        // Older frontend images read this field during a rolling deployment.
        "categories": [],
        "tags": post.tags,
        "has_mermaid": post.has_mermaid,
        "headings": headings,
        "comments": comments,
        "allow_comments": is_post && post.content.is_public() && site.allows_comments(&post.content),
        "require_email": site.comments_require_email,
        "require_url": site.comments_require_url,
        "older": older.map(article_link),
        "newer": newer.map(article_link),
    }))
    .into_response())
}

pub async fn article_view(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    OptionalUser(session): OptionalUser,
    RawQuery(raw_query): RawQuery,
    headers: HeaderMap,
) -> AppResult<StatusCode> {
    if session
        .as_ref()
        .is_some_and(AuthSession::can_manage_content)
    {
        return Ok(StatusCode::NO_CONTENT);
    }
    if let Some(row) = content::get_by_slug(&state.db, &slug).await?
        && row.kind == "post"
        && row.is_public()
    {
        let site = crate::settings::load(&state.db, &state.config.site_url).await?;
        let ip = if state.config.trust_proxy_headers {
            crate::util::forwarded_client_ip(&headers)
        } else {
            None
        };
        record_article_view(
            &state,
            &site,
            &row,
            &headers,
            raw_query.as_deref(),
            ip.as_deref(),
        )
        .await;
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn record_article_view(
    state: &AppState,
    site: &crate::settings::SiteSettings,
    row: &Content,
    headers: &HeaderMap,
    query: Option<&str>,
    ip: Option<&str>,
) {
    track(
        state,
        site,
        headers,
        query,
        ip,
        &site.content_path(row),
        Some(row),
    )
    .await;
}

async fn track(
    state: &AppState,
    site: &crate::settings::SiteSettings,
    headers: &HeaderMap,
    query: Option<&str>,
    ip: Option<&str>,
    path: &str,
    content: Option<&Content>,
) {
    let source = visit_source(headers, &site.site_url, query);
    let agent = user_agent(headers).unwrap_or_default();
    let key = headers
        .get("x-iw-event")
        .and_then(|v| v.to_str().ok())
        .filter(|k| k.len() == 36 && k.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'));
    let keyword = search_term(headers);
    let event = crate::repo::traffic::Event {
        key,
        keyword: &keyword,
        pending: key.is_some() && headers.contains_key("x-iw-pending"),
        path,
        content: content.map(|r| r.id),
        article: content.is_some_and(|r| r.kind == "post"),
        source: &source,
        agent: &agent,
        ip,
        cookie: crate::auth::cookie_value(headers, "iw_visitor"),
        timezone: site.timezone(),
    };
    if let Err(error) = crate::repo::traffic::collect(&state.db, event).await {
        tracing::warn!(%error,"traffic aggregation failed");
    }
}

#[derive(Deserialize)]
pub struct SiteView {
    path: String,
}

pub async fn site_view(
    State(state): State<AppState>,
    OptionalUser(session): OptionalUser,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    Query(view): Query<SiteView>,
) -> AppResult<StatusCode> {
    if session
        .as_ref()
        .is_some_and(AuthSession::can_manage_content)
    {
        return Ok(StatusCode::NO_CONTENT);
    }
    let path = &view.path;
    if path.len() > 512
        || path.contains(['?', '#', '\\', '%'])
        || path.chars().any(char::is_control)
        || path.split('/').any(|s| matches!(s, "." | ".."))
    {
        return Err(AppError::bad_request("无效路径"));
    }
    let parts = path.split('/').collect::<Vec<_>>();
    let page = match parts.as_slice() {
        ["", ""] | ["", "search"] | ["", "timeline", "all"] => None,
        ["", "tags", tag] if !tag.is_empty() => {
            if term::get_public_by_slug(&state.db, tag).await?.is_none() {
                return Ok(StatusCode::NO_CONTENT);
            }
            None
        }
        ["", "archive", year, month]
            if year.len() == 4
                && year.parse::<u16>().is_ok()
                && month.parse::<u8>().is_ok_and(|m| (1..=12).contains(&m)) =>
        {
            None
        }
        ["", "pages", slug] => {
            let Some(row) = content::get_by_slug(&state.db, slug)
                .await?
                .filter(|r| r.kind == "page" && r.is_public())
            else {
                return Ok(StatusCode::NO_CONTENT);
            };
            Some(row)
        }
        _ => return Err(AppError::bad_request("无效路径")),
    };
    let site = crate::settings::load(&state.db, &state.config.site_url).await?;
    let ip = state
        .config
        .trust_proxy_headers
        .then(|| crate::util::forwarded_client_ip(&headers))
        .flatten();
    track(
        &state,
        &site,
        &headers,
        query.as_deref(),
        ip.as_deref(),
        path,
        page.as_ref(),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

fn search_term(headers: &HeaderMap) -> String {
    let Some(url) = headers
        .get(REFERER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| Url::parse(v).ok())
        .filter(|u| matches!(u.scheme(), "http" | "https"))
    else {
        return String::new();
    };
    let host = url.host_str().unwrap_or_default();
    let domains = [
        ("baidu.com", "wd,word"),
        ("google.com", "q"),
        ("google.com.hk", "q"),
        ("bing.com", "q"),
        ("sogou.com", "query"),
        ("so.com", "q"),
        ("duckduckgo.com", "q"),
    ];
    let Some((_, keys)) = domains
        .iter()
        .find(|(h, _)| host == *h || host.strip_suffix(*h).is_some_and(|s| s.ends_with('.')))
    else {
        return String::new();
    };
    url.query_pairs()
        .find(|(k, _)| keys.split(',').any(|v| v == k))
        .map(|(_, v)| {
            v.trim()
                .chars()
                .filter(|c| !c.is_control())
                .take(100)
                .collect()
        })
        .unwrap_or_default()
}
