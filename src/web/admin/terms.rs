//! Tag management.

use super::*;
use crate::web::templates::TagEditor;

pub(super) async fn terms_page(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Query(query): Query<AdminListQuery>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> AppResult<Response> {
    let editing = match query.edit {
        Some(id) => Some(
            term::get_by_id(&state.db, id)
                .await?
                .ok_or_else(|| AppError::not_found("标签不存在"))?,
        ),
        None => None,
    };
    let editor = editing
        .as_ref()
        .map(|tag| TagEditor {
            id: Some(tag.id),
            name: tag.name.clone(),
            slug: tag.slug.clone(),
            description: tag.description.clone(),
        })
        .or_else(|| (query.status.as_deref() == Some("new")).then(TagEditor::default));
    let notice = notice_for(query.notice.as_deref());
    let error = error_for(query.error.as_deref());

    if uri.path() == "/api/admin/terms" {
        let ctx = admin_ctx(&state, &session, "terms", notice, error).await?;
        let terms = term::list(&state.db).await?;
        return Ok(frontend_response(
            &ctx,
            json!({ "terms": terms, "editor": editor, "kind": "tag", "editing": editing }),
        ));
    }
    terms_response(&state, &session, editor, notice, error).await
}

async fn terms_response(
    state: &AppState,
    session: &AuthSession,
    editor: Option<TagEditor>,
    notice: Option<String>,
    error: Option<String>,
) -> AppResult<Response> {
    let (page_error, editor_error) = if editor.is_some() {
        (None, error)
    } else {
        (error, None)
    };
    let ctx = admin_ctx(state, session, "terms", notice, page_error).await?;
    let terms = term::list(&state.db).await?;
    Ok(render(TermsTemplate {
        ctx,
        terms,
        editor,
        editor_error,
    })?
    .into_response())
}

pub(super) async fn term_create(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Form(form): Form<TermForm>,
) -> AppResult<Response> {
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    let result = term::create(
        &state.db,
        &form.name,
        form.slug.as_deref(),
        form.description.as_deref(),
    )
    .await;
    match result {
        Ok(_) => Ok(Redirect::to("/admin/terms?notice=created").into_response()),
        Err(error) => {
            terms_response(
                &state,
                &session,
                Some(form.into_editor(None)),
                None,
                Some(error.message()),
            )
            .await
        }
    }
}

pub(super) async fn term_update(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path(id): Path<i64>,
    Form(form): Form<TermForm>,
) -> AppResult<Response> {
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    let existing = term::get_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found("标签不存在"))?;
    let result = term::update(
        &state.db,
        &existing,
        &form.name,
        form.slug.as_deref(),
        form.description.as_deref(),
    )
    .await;
    match result {
        Ok(()) => Ok(Redirect::to("/admin/terms?notice=saved").into_response()),
        Err(error) => {
            terms_response(
                &state,
                &session,
                Some(form.into_editor(Some(existing.id))),
                None,
                Some(error.message()),
            )
            .await
        }
    }
}

pub(super) async fn term_delete(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path(id): Path<i64>,
    Form(form): Form<ActionForm>,
) -> AppResult<Response> {
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    if let Some(tag) = term::get_by_id(&state.db, id).await? {
        term::delete(&state.db, tag.id).await?;
    }
    Ok(Redirect::to("/admin/terms?notice=deleted").into_response())
}

impl TermForm {
    fn into_editor(self, id: Option<i64>) -> TagEditor {
        TagEditor {
            id,
            name: self.name,
            slug: self.slug.unwrap_or_default(),
            description: self.description,
        }
    }
}
