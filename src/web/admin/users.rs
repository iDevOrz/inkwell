use askama::Template;

use super::*;
use crate::repo::user::{ManagedUser, UserChange};

const ROLES: [(&str, &str); 3] = [
    ("subscriber", "订阅者"),
    ("editor", "编辑"),
    ("admin", "管理员"),
];

#[derive(Template)]
#[template(path = "admin/users.html")]
struct UsersTemplate {
    ctx: AdminCtx,
    users: Vec<ManagedUser>,
    roles: [(&'static str, &'static str); 3],
}

#[derive(Deserialize)]
pub(super) struct UserForm {
    #[serde(rename = "_csrf")]
    csrf: String,
    username: Option<String>,
    display_name: String,
    email: String,
    role: String,
    password: String,
}

pub(super) async fn users_page(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Query(query): Query<AdminListQuery>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> AppResult<Response> {
    session.require_admin()?;
    if uri.path() == "/api/admin/users" {
        let ctx = admin_ctx(
            &state,
            &session,
            "users",
            notice_for(query.notice.as_deref()),
            None,
        )
        .await?;
        let users = user::list_managed(&state.db).await?;
        return Ok(Json(json!({
            "site_title": ctx.site.title, "user": ctx.user, "csrf": ctx.csrf,
            "notice": ctx.notice, "users": users, "roles": ROLES,
        }))
        .into_response());
    }
    users_response(&state, &session, notice_for(query.notice.as_deref()), None).await
}

async fn users_response(
    state: &AppState,
    session: &AuthSession,
    notice: Option<String>,
    error: Option<String>,
) -> AppResult<Response> {
    let ctx = admin_ctx(state, session, "users", notice, error).await?;
    let users = user::list_managed(&state.db).await?;
    Ok(render(UsersTemplate {
        ctx,
        users,
        roles: ROLES,
    })?
    .into_response())
}

fn field(value: &str, limit: usize) -> bool {
    !value.is_empty() && value.chars().count() <= limit && !value.chars().any(char::is_control)
}

async fn save_user(
    state: &AppState,
    session: &AuthSession,
    id: Option<i64>,
    form: UserForm,
) -> AppResult<()> {
    let username = form.username.as_deref().unwrap_or("").trim();
    let display_name = form.display_name.trim();
    let email = form.email.trim();
    let email = (!email.is_empty()).then_some(email);
    if !field(display_name, 128) || (id.is_none() && !field(username, 128)) {
        return Err(AppError::bad_request("请填写有效的用户名和昵称"));
    }
    if email.is_some_and(|value| !field(value, 254) || !value.contains('@')) {
        return Err(AppError::bad_request("请输入有效的电子邮箱"));
    }
    if !ROLES.iter().any(|(role, _)| *role == form.role) {
        return Err(AppError::bad_request("无效的用户角色"));
    }
    let password = if id.is_some() && form.password.is_empty() {
        None
    } else {
        if form.password.chars().count() < 8 || form.password.len() > 1024 {
            return Err(AppError::bad_request(
                "密码至少需要 8 个字符，最多 1024 字节",
            ));
        }
        Some(hash_password_async(form.password).await?)
    };
    if let Some(id) = id {
        user::manage(
            &state.db,
            session.user.id,
            id,
            UserChange::Update {
                display_name,
                email,
                role: &form.role,
                password_hash: password.as_deref(),
            },
        )
        .await
    } else {
        user::create_managed(
            &state.db,
            session.user.id,
            username,
            password.as_deref().unwrap_or_default(),
            display_name,
            email,
            &form.role,
        )
        .await
    }
}

pub(super) async fn user_create(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Form(form): Form<UserForm>,
) -> AppResult<Response> {
    session.require_admin()?;
    verify_csrf(&session, &form.csrf)?;
    match save_user(&state, &session, None, form).await {
        Ok(()) => Ok(Redirect::to("/admin/users?notice=created").into_response()),
        Err(error) => users_response(&state, &session, None, Some(error.message())).await,
    }
}

pub(super) async fn user_update(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path(id): Path<i64>,
    Form(form): Form<UserForm>,
) -> AppResult<Response> {
    session.require_admin()?;
    verify_csrf(&session, &form.csrf)?;
    match save_user(&state, &session, Some(id), form).await {
        Ok(()) => Ok(Redirect::to("/admin/users?notice=saved").into_response()),
        Err(error) => users_response(&state, &session, None, Some(error.message())).await,
    }
}

pub(super) async fn user_action(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Path((id, action)): Path<(i64, String)>,
    Form(form): Form<ActionForm>,
) -> AppResult<Response> {
    session.require_admin()?;
    verify_csrf(&session, form.csrf.as_deref().unwrap_or(""))?;
    let (change, notice) = match action.as_str() {
        "delete" => (UserChange::Delete, "deleted"),
        "revoke" => (UserChange::Revoke, "sessions_revoked"),
        _ => return Err(AppError::not_found("未知的用户操作")),
    };
    user::manage(&state.db, session.user.id, id, change).await?;
    Ok(Redirect::to(&format!("/admin/users?notice={notice}")).into_response())
}
