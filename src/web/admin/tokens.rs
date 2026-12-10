//! MCP token management (admin only).

use super::*;

pub(super) async fn tokens_page(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Query(query): Query<AdminListQuery>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> AppResult<Response> {
    session.require_admin()?;
    if uri.path() == "/api/admin/tokens" {
        let model = tokens_model(
            &state,
            &session,
            notice_for(query.notice.as_deref()),
            None,
            None,
            &["read", "write", "review"],
        )
        .await?;
        return Ok(frontend_response(
            &model.ctx,
            json!({ "tokens": model.tokens, "scopes": model.scopes }),
        ));
    }
    tokens_response(
        &state,
        &session,
        notice_for(query.notice.as_deref()),
        error_for(query.error.as_deref()),
        None,
        &["read", "write", "review"],
    )
    .await
}

pub(super) async fn tokens_response(
    state: &AppState,
    session: &AuthSession,
    notice: Option<String>,
    error: Option<String>,
    new_token: Option<String>,
    selected: &[&str],
) -> AppResult<Response> {
    let model = tokens_model(state, session, notice, error, new_token, selected).await?;
    Ok(render(model)?.into_response())
}

async fn tokens_model(
    state: &AppState,
    session: &AuthSession,
    notice: Option<String>,
    error: Option<String>,
    new_token: Option<String>,
    selected: &[&str],
) -> AppResult<TokensTemplate> {
    let ctx = admin_ctx(state, session, "tokens", notice, error.clone()).await?;
    let site = ctx.site.clone();
    let tokens = token::list(&state.db)
        .await?
        .iter()
        .map(|token| TokenView::from_token(token, site.timezone_offset))
        .collect();
    let scopes = token::SCOPES
        .iter()
        .map(|scope| ScopeOption {
            value: scope.to_string(),
            label: match *scope {
                "read" => "读取",
                "write" => "写入草稿/笔记",
                "publish" => "发布",
                "review" => "Review",
                "admin" => "全部权限",
                _ => scope,
            }
            .to_string(),
            checked: selected.contains(scope),
        })
        .collect();

    Ok(TokensTemplate {
        ctx,
        tokens,
        new_token,
        scopes,
        error,
    })
}

pub(super) async fn token_create(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
    Form(form): Form<TokenForm>,
) -> AppResult<Response> {
    session.require_admin()?;
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    let mut scopes = Vec::new();
    if form.scope_read.is_some() {
        scopes.push("read".to_string());
    }
    if form.scope_write.is_some() {
        scopes.push("write".to_string());
    }
    if form.scope_publish.is_some() {
        scopes.push("publish".to_string());
    }
    if form.scope_review.is_some() {
        scopes.push("review".to_string());
    }
    if form.scope_admin.is_some() {
        scopes.push("admin".to_string());
    }

    let result = token::create(&state.db, &form.name, &scopes).await;
    if uri.path() == "/api/admin/tokens" {
        return Ok(match result {
            Ok((_, plaintext)) => Json(json!({ "token": plaintext })).into_response(),
            Err(error) => {
                (error.status(), Json(json!({ "error": error.message() }))).into_response()
            }
        });
    }
    match result {
        Ok((_, plaintext)) => {
            let selected: Vec<&str> = scopes.iter().map(String::as_str).collect();
            tokens_response(
                &state,
                &session,
                notice_for(Some("token_created")),
                None,
                Some(plaintext),
                &selected,
            )
            .await
        }
        Err(error) => {
            tokens_response(
                &state,
                &session,
                None,
                Some(error.message()),
                None,
                &["read", "write", "review"],
            )
            .await
        }
    }
}

pub(super) async fn token_revoke(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path(id): Path<i64>,
    Form(form): Form<ActionForm>,
) -> AppResult<Response> {
    session.require_admin()?;
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    token::revoke(&state.db, id).await?;
    Ok(Redirect::to("/admin/tokens?notice=token_revoked").into_response())
}
