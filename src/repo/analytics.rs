use chrono::NaiveDate;
use sqlx::{FromRow, SqlitePool};

use crate::error::AppResult;

#[derive(FromRow, serde::Serialize)]
pub struct ArticleRank {
    pub id: i64,
    pub title: String,
    pub views: i64,
}

#[derive(FromRow, serde::Serialize)]
pub struct SourceRank {
    pub source: String,
    pub views: i64,
}

pub struct Report {
    pub daily: Vec<(NaiveDate, i64)>,
    pub articles: Vec<ArticleRank>,
    pub sources: Vec<SourceRank>,
}

pub async fn record(pool: &SqlitePool, day: NaiveDate, id: i64, source: &str) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO article_views (day, content_id, source, views)
         SELECT ?, id, ?, 1 FROM contents
         WHERE id = ? AND kind = 'post' AND status = 'published'
           AND visibility = 'public' AND deleted_at IS NULL
         ON CONFLICT (day, content_id, source) DO UPDATE SET views = views + 1",
    )
    .bind(day)
    .bind(source)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn report(
    pool: &SqlitePool,
    previous_start: NaiveDate,
    start: NaiveDate,
    end: NaiveDate,
    article: Option<i64>,
) -> AppResult<Report> {
    let mut tx = pool.begin().await?;
    let daily = sqlx::query_as(
        "SELECT day, SUM(views) FROM article_views
         WHERE day BETWEEN ?1 AND ?2 AND (?3 IS NULL OR content_id = ?3)
         GROUP BY day ORDER BY day",
    )
    .bind(previous_start)
    .bind(end)
    .bind(article)
    .fetch_all(&mut *tx)
    .await?;
    let articles = sqlx::query_as(
        "SELECT c.id, c.title, SUM(v.views) AS views FROM article_views v
         JOIN contents c ON c.id = v.content_id
         WHERE v.day BETWEEN ? AND ?
         GROUP BY c.id ORDER BY views DESC, c.id LIMIT 10",
    )
    .bind(start)
    .bind(end)
    .fetch_all(&mut *tx)
    .await?;
    let sources = sqlx::query_as(
        "SELECT source, SUM(views) AS views FROM article_views
         WHERE day BETWEEN ?1 AND ?2 AND (?3 IS NULL OR content_id = ?3)
         GROUP BY source ORDER BY views DESC, source LIMIT 10",
    )
    .bind(start)
    .bind(end)
    .bind(article)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Report {
        daily,
        articles,
        sources,
    })
}
