use sqlx::AnyPool;

use crate::error::AppResult;
use crate::models::Media;
use crate::util::now_ts;

#[derive(Debug, Clone)]
pub struct NewMedia {
    pub storage_key: String,
    pub original_name: String,
    pub mime: String,
    pub size: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub uploader_id: Option<i64>,
}

pub async fn insert(pool: &AnyPool, input: NewMedia) -> AppResult<i64> {
    let result = sqlx::query_scalar(
        "INSERT INTO media(storage_key, original_name, mime, size, width, height, uploader_id, created_at) \
         VALUES($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
    )
    .bind(input.storage_key)
    .bind(input.original_name)
    .bind(input.mime)
    .bind(input.size)
    .bind(input.width)
    .bind(input.height)
    .bind(input.uploader_id)
    .bind(now_ts())
    .fetch_one(pool)
    .await?;
    Ok(result)
}

pub async fn list(pool: &AnyPool, limit: i64) -> AppResult<Vec<Media>> {
    Ok(sqlx::query_as::<_, Media>(
        "SELECT id, storage_key, original_name, mime, size, width, height, uploader_id, created_at \
         FROM media ORDER BY created_at DESC, id DESC LIMIT $1",
    )
    .bind(limit.clamp(1, 500))
    .fetch_all(pool)
    .await?)
}

pub async fn get(pool: &AnyPool, id: i64) -> AppResult<Option<Media>> {
    Ok(sqlx::query_as::<_, Media>(
        "SELECT id, storage_key, original_name, mime, size, width, height, uploader_id, created_at \
         FROM media WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

pub async fn is_publicly_referenced(pool: &AnyPool, storage_key: &str) -> AppResult<bool> {
    let url_path = format!("/media/{storage_key}");
    let referenced: i64 = sqlx::query_scalar(
        "SELECT CASE WHEN EXISTS(SELECT 1 FROM contents c \
             WHERE c.kind IN ('post', 'page') AND c.status = 'published' \
               AND c.visibility = 'public' AND c.deleted_at IS NULL \
               AND replace(c.body, $1, '') <> c.body \
         ) THEN 1 ELSE 0 END",
    )
    .bind(url_path)
    .fetch_one(pool)
    .await?;
    Ok(referenced != 0)
}

pub async fn delete(pool: &AnyPool, id: i64) -> AppResult<()> {
    sqlx::query("DELETE FROM media WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow, Debug, Clone, serde::Serialize)]
pub struct MediaReference {
    pub media_id: i64,
    pub content_id: i64,
    pub title: String,
    pub kind: String,
}

impl MediaReference {
    pub fn url(&self) -> String {
        format!(
            "/admin/{}/{}/edit",
            crate::models::kind_to_path(&self.kind),
            self.content_id
        )
    }
}

pub async fn references(pool: &AnyPool, limit: i64) -> AppResult<Vec<MediaReference>> {
    Ok(sqlx::query_as(
        "WITH recent AS (
             SELECT id, storage_key FROM media ORDER BY created_at DESC, id DESC LIMIT $1
         )
         SELECT m.id AS media_id, c.id AS content_id, c.title, c.kind
         FROM recent m JOIN contents c
           ON replace(c.body, '/media/' || m.storage_key, '') <> c.body
         WHERE c.deleted_at IS NULL ORDER BY c.updated_at DESC, c.id DESC",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?)
}
