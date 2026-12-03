use sqlx::AnyPool;

use crate::error::{AppError, AppResult};
use crate::models::User;
use crate::util::now_ts;

pub async fn count(pool: &AnyPool) -> AppResult<i64> {
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await?)
}

pub async fn find_by_username(pool: &AnyPool, username: &str) -> AppResult<Option<User>> {
    Ok(sqlx::query_as::<_, User>(
        "SELECT id, username, password_hash, display_name, email, role, created_at \
         FROM users WHERE username = $1",
    )
    .bind(username)
    .fetch_optional(pool)
    .await?)
}

pub async fn find_by_id(pool: &AnyPool, id: i64) -> AppResult<Option<User>> {
    Ok(sqlx::query_as::<_, User>(
        "SELECT id, username, password_hash, display_name, email, role, created_at \
         FROM users WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

pub async fn create(
    pool: &AnyPool,
    username: &str,
    password_hash: &str,
    display_name: &str,
    email: Option<&str>,
    role: &str,
) -> AppResult<i64> {
    let username = username.trim();
    if username.is_empty() {
        return Err(AppError::bad_request("用户名不能为空"));
    }
    let display_name = display_name.trim();
    let display_name = if display_name.is_empty() {
        username
    } else {
        display_name
    };

    let result = sqlx::query_scalar(
        "INSERT INTO users(username, password_hash, display_name, email, role, created_at) \
         VALUES($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(username)
    .bind(password_hash)
    .bind(display_name)
    .bind(email)
    .bind(role)
    .bind(now_ts())
    .fetch_one(pool)
    .await;

    match result {
        Ok(result) => Ok(result),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            Err(AppError::conflict("用户名已存在"))
        }
        Err(error) => Err(error.into()),
    }
}

pub async fn update_password(pool: &AnyPool, id: i64, password_hash: &str) -> AppResult<()> {
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
        .bind(password_hash)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub(crate) async fn change_password(
    pool: &AnyPool,
    user: &User,
    new_hash: &str,
    current_session_hash: &str,
) -> AppResult<bool> {
    let mut tx = crate::db::begin_write(pool).await?;
    let result =
        sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2 AND password_hash = $3")
            .bind(new_hash)
            .bind(user.id)
            .bind(&user.password_hash)
            .execute(&mut *tx)
            .await?;
    if result.rows_affected() == 0 {
        return Ok(false);
    }
    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND token_hash != $2")
        .bind(user.id)
        .bind(current_session_hash)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

pub(crate) async fn homepage(pool: &AnyPool, id: i64) -> AppResult<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT homepage FROM users WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await?,
    )
}

pub(crate) async fn update_profile(
    pool: &AnyPool,
    id: i64,
    display_name: &str,
    email: Option<&str>,
    homepage: Option<&str>,
) -> AppResult<()> {
    sqlx::query("UPDATE users SET display_name = $1, email = $2, homepage = $3 WHERE id = $4")
        .bind(display_name)
        .bind(email)
        .bind(homepage)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct ManagedUser {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub role: String,
}

pub async fn list_managed(pool: &AnyPool) -> AppResult<Vec<ManagedUser>> {
    Ok(sqlx::query_as(
        "SELECT id, username, display_name, email, role FROM users ORDER BY LOWER(username), id",
    )
    .fetch_all(pool)
    .await?)
}

pub enum UserChange<'a> {
    Update {
        display_name: &'a str,
        email: Option<&'a str>,
        role: &'a str,
        password_hash: Option<&'a str>,
    },
    Revoke,
    Delete,
}

pub async fn manage(pool: &AnyPool, actor: i64, id: i64, change: UserChange<'_>) -> AppResult<()> {
    let mut tx = crate::db::begin_write(pool).await?;
    let actor_role: Option<String> = sqlx::query_scalar("SELECT role FROM users WHERE id = $1")
        .bind(actor)
        .fetch_optional(&mut *tx)
        .await?;
    if actor_role.as_deref() != Some("admin") {
        return Err(AppError::forbidden("只有管理员可以执行此操作"));
    }
    let current: String = sqlx::query_scalar("SELECT role FROM users WHERE id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;
    let revoke = match change {
        UserChange::Update {
            display_name,
            email,
            role,
            password_hash,
        } => {
            if actor == id && (role != "admin" || password_hash.is_some()) {
                return Err(AppError::bad_request(
                    "当前账号须保留管理员角色，请在个人设置修改密码",
                ));
            }
            sqlx::query("UPDATE users SET display_name = $1, email = $2, role = $3, password_hash = COALESCE($4, password_hash) WHERE id = $5")
                .bind(display_name).bind(email).bind(role).bind(password_hash).bind(id)
                .execute(&mut *tx).await?;
            role != current || password_hash.is_some()
        }
        UserChange::Revoke => true,
        UserChange::Delete => {
            if actor == id {
                return Err(AppError::bad_request("不能删除当前账号"));
            }
            sqlx::query("UPDATE contents SET author_id = $1 WHERE author_id = $2")
                .bind(actor)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM users WHERE id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            false
        }
    };
    if revoke {
        sqlx::query("DELETE FROM sessions WHERE user_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn create_managed(
    pool: &AnyPool,
    actor: i64,
    username: &str,
    password_hash: &str,
    display_name: &str,
    email: Option<&str>,
    role: &str,
) -> AppResult<()> {
    let result = sqlx::query(
        "INSERT INTO users (username, password_hash, display_name, email, role, created_at)
         SELECT $1, $2, $3, $4, $5, $6 FROM users WHERE id = $7 AND role = 'admin'",
    )
    .bind(username)
    .bind(password_hash)
    .bind(display_name)
    .bind(email)
    .bind(role)
    .bind(now_ts())
    .bind(actor)
    .execute(pool)
    .await;
    match result {
        Ok(result) if result.rows_affected() == 1 => Ok(()),
        Ok(_) => Err(AppError::forbidden("只有管理员可以执行此操作")),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            Err(AppError::conflict("用户名已存在"))
        }
        Err(error) => Err(error.into()),
    }
}
