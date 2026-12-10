use sqlx::{Any, AnyPool, Transaction};

use crate::error::{AppError, AppResult};
use crate::models::{Term, TermWithCount};
use crate::util::{now_ts, slugify};

pub async fn list(pool: &AnyPool) -> AppResult<Vec<TermWithCount>> {
    let rows = sqlx::query_as::<_, TermWithCount>(
        "SELECT t.id, t.kind, t.name, t.slug, t.description, t.parent_id, t.created_at, \
                COUNT(ct.content_id) AS count \
         FROM terms t LEFT JOIN content_terms ct ON ct.term_id = t.id \
         WHERE t.kind = 'tag' GROUP BY t.id ORDER BY LOWER(t.name), t.id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn list_public(pool: &AnyPool) -> AppResult<Vec<TermWithCount>> {
    Ok(sqlx::query_as::<_, TermWithCount>(
        "SELECT t.id, t.kind, t.name, t.slug, t.description, t.parent_id, t.created_at, \
                COUNT(DISTINCT c.id) AS count \
         FROM terms t \
         JOIN content_terms ct ON ct.term_id = t.id \
         JOIN contents c ON c.id = ct.content_id \
         WHERE t.kind = 'tag' AND c.kind = 'post' AND c.status = 'published' \
           AND c.visibility = 'public' AND c.deleted_at IS NULL \
         GROUP BY t.id ORDER BY LOWER(t.name), t.id",
    )
    .fetch_all(pool)
    .await?)
}

pub async fn get_by_slug(pool: &AnyPool, slug: &str) -> AppResult<Option<Term>> {
    Ok(sqlx::query_as::<_, Term>(
        "SELECT id, kind, name, slug, description, parent_id, created_at \
         FROM terms WHERE kind = 'tag' AND slug = $1",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?)
}

pub async fn get_public_by_slug(pool: &AnyPool, slug: &str) -> AppResult<Option<Term>> {
    Ok(sqlx::query_as::<_, Term>(
        "SELECT t.id, t.kind, t.name, t.slug, t.description, t.parent_id, t.created_at \
         FROM terms t \
         WHERE t.kind = 'tag' AND t.slug = $1 AND EXISTS ( \
             SELECT 1 FROM content_terms ct \
             JOIN contents c ON c.id = ct.content_id \
             WHERE ct.term_id = t.id AND c.kind = 'post' AND c.status = 'published' \
               AND c.visibility = 'public' AND c.deleted_at IS NULL \
         )",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?)
}

pub async fn migrated_category_slug(pool: &AnyPool, slug: &str) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT tags.slug FROM category_tag_aliases aliases JOIN terms tags ON tags.id = aliases.tag_id
         WHERE aliases.legacy_slug = $1",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?)
}

pub async fn get_by_id(pool: &AnyPool, id: i64) -> AppResult<Option<Term>> {
    Ok(sqlx::query_as::<_, Term>(
        "SELECT id, kind, name, slug, description, parent_id, created_at FROM terms
         WHERE kind = 'tag' AND id = COALESCE(
             (SELECT tag_id FROM category_tag_aliases WHERE legacy_id = $1), $1
         )",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

pub async fn create(
    pool: &AnyPool,
    name: &str,
    slug: Option<&str>,
    description: Option<&str>,
) -> AppResult<Term> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::bad_request("名称不能为空"));
    }
    let slug = slug
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(slugify)
        .unwrap_or_else(|| slugify(name));

    let result = sqlx::query(
        "INSERT INTO terms(kind, name, slug, description, created_at) VALUES('tag', $1, $2, $3, $4)",
    )
    .bind(name)
    .bind(&slug)
    .bind(description)
    .bind(now_ts())
    .execute(pool)
    .await;

    match result {
        Ok(_) => get_by_slug(pool, &slug)
            .await?
            .ok_or_else(|| AppError::internal("创建标签后读取失败")),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            Err(AppError::conflict("该名称或缩略名已存在"))
        }
        Err(error) => Err(error.into()),
    }
}

pub(crate) async fn update(
    pool: &AnyPool,
    term: &Term,
    name: &str,
    slug: Option<&str>,
    description: Option<&str>,
) -> AppResult<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::bad_request("名称不能为空"));
    }
    let slug = slug
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .filter(|value| *value != term.slug)
        .map(slugify)
        .unwrap_or_else(|| term.slug.clone());
    if slug.is_empty() {
        return Err(AppError::bad_request("缩略名不能为空"));
    }
    let result =
        sqlx::query("UPDATE terms SET name = $1, slug = $2, description = $3 WHERE id = $4")
            .bind(name)
            .bind(slug)
            .bind(description.map(str::trim).filter(|value| !value.is_empty()))
            .bind(term.id)
            .execute(pool)
            .await;
    match result {
        Ok(result) if result.rows_affected() == 1 => Ok(()),
        Ok(_) => Err(AppError::not_found("标签不存在")),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            Err(AppError::conflict("该缩略名已存在"))
        }
        Err(error) => Err(error.into()),
    }
}

pub async fn delete(pool: &AnyPool, id: i64) -> AppResult<()> {
    sqlx::query("DELETE FROM terms WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn find_or_create_tx(transaction: &mut Transaction<'_, Any>, name: &str) -> AppResult<i64> {
    let slug = slugify(name);
    if let Some(id) = sqlx::query_scalar(
        "SELECT id FROM terms WHERE kind = 'tag' AND (slug = $1 OR LOWER(name) = LOWER($2))
         ORDER BY CASE WHEN LOWER(name) = LOWER($2) THEN 0 ELSE 1 END, id LIMIT 1",
    )
    .bind(&slug)
    .bind(name)
    .fetch_optional(&mut **transaction)
    .await?
    {
        return Ok(id);
    }

    Ok(sqlx::query_scalar(
        "INSERT INTO terms(kind, name, slug, created_at) VALUES('tag', $1, $2, $3) RETURNING id",
    )
    .bind(name)
    .bind(&slug)
    .bind(now_ts())
    .fetch_one(&mut **transaction)
    .await?)
}

async fn attach_tag(
    transaction: &mut Transaction<'_, Any>,
    content_id: i64,
    tag_id: i64,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO content_terms(content_id, term_id) VALUES($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(content_id)
    .bind(tag_id)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Older clients can still send a category. Treat it as an additional tag,
/// resolving the old slug first so a collision doesn't attach another tag.
pub(crate) async fn set_tags_tx(
    transaction: &mut Transaction<'_, Any>,
    content_id: i64,
    tags: Option<&[String]>,
    legacy_category: Option<&str>,
) -> AppResult<()> {
    if let Some(tags) = tags {
        sqlx::query("DELETE FROM content_terms WHERE content_id = $1")
            .bind(content_id)
            .execute(&mut **transaction)
            .await?;

        for tag in tags
            .iter()
            .map(|tag| tag.trim())
            .filter(|tag| !tag.is_empty())
        {
            let tag_id = find_or_create_tx(transaction, tag).await?;
            attach_tag(transaction, content_id, tag_id).await?;
        }
    }

    if let Some(category) = legacy_category
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let old_slug = slugify(category);
        let migrated_id =
            sqlx::query_scalar("SELECT tag_id FROM category_tag_aliases WHERE legacy_slug = $1")
                .bind(&old_slug)
                .fetch_optional(&mut **transaction)
                .await?;
        let tag_id = match migrated_id {
            Some(id) => id,
            None => find_or_create_tx(transaction, category).await?,
        };
        attach_tag(transaction, content_id, tag_id).await?;
    }
    Ok(())
}

pub async fn terms_for_contents(
    pool: &AnyPool,
    content_ids: &[i64],
) -> AppResult<std::collections::HashMap<i64, Vec<Term>>> {
    if content_ids.is_empty() {
        return Ok(std::collections::HashMap::new());
    }

    let mut builder = crate::db::QueryBuilder::new(
        "SELECT ct.content_id, t.id, t.kind, t.name, t.slug, t.description, t.parent_id, t.created_at \
         FROM content_terms ct JOIN terms t ON t.id = ct.term_id WHERE ct.content_id IN (",
    );
    builder.push_bind_list(content_ids);
    builder.push(") AND t.kind = 'tag' ORDER BY t.name, t.id");

    #[derive(sqlx::FromRow)]
    struct Row {
        content_id: i64,
        id: i64,
        kind: String,
        name: String,
        slug: String,
        description: Option<String>,
        parent_id: Option<i64>,
        created_at: i64,
    }

    let rows = builder.build_query_as::<Row>().fetch_all(pool).await?;
    let mut result: std::collections::HashMap<i64, Vec<Term>> = std::collections::HashMap::new();
    for row in rows {
        result.entry(row.content_id).or_default().push(Term {
            id: row.id,
            kind: row.kind,
            name: row.name,
            slug: row.slug,
            description: row.description,
            parent_id: row.parent_id,
            created_at: row.created_at,
        });
    }
    Ok(result)
}
