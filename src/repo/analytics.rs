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

#[derive(Clone, Copy, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Traffic {
    #[default]
    Readers,
    All,
    Bots,
}

pub const RETENTION_SECONDS: i64 = 7 * 86_400;

pub async fn purge(pool: &SqlitePool) -> AppResult<()> {
    sqlx::query("DELETE FROM recent_article_visits WHERE visited_at < ?")
        .bind(crate::util::now_ts() - RETENTION_SECONDS)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn record(
    pool: &SqlitePool,
    day: NaiveDate,
    id: i64,
    source: &str,
    ip: Option<&str>,
    is_bot: bool,
) -> AppResult<()> {
    let mut tx = crate::db::begin_write(pool).await?;
    let result = sqlx::query(
        "INSERT INTO article_views (day, content_id, source, views, bot_views)
         SELECT ?, id, ?, 1, ? FROM contents
         WHERE id = ? AND kind = 'post' AND status = 'published'
           AND visibility = 'public' AND deleted_at IS NULL
         ON CONFLICT (day, content_id, source) DO UPDATE SET
             views = views + 1, bot_views = bot_views + excluded.bot_views",
    )
    .bind(day)
    .bind(source)
    .bind(is_bot)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() > 0 {
        sqlx::query("INSERT INTO recent_article_visits (visited_at, day, content_id, source, ip, is_bot) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(crate::util::now_ts()).bind(day).bind(id).bind(source).bind(ip).bind(is_bot)
            .execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

#[derive(FromRow, serde::Serialize)]
pub struct Visit {
    pub id: i64,
    pub visited_at: i64,
    pub title: String,
    pub source: String,
    pub ip: Option<String>,
    pub is_bot: bool,
}

pub async fn recent(
    pool: &SqlitePool,
    start: NaiveDate,
    end: NaiveDate,
    article: Option<i64>,
    traffic: Traffic,
) -> AppResult<Vec<Visit>> {
    let bot = match traffic {
        Traffic::Readers => Some(false),
        Traffic::Bots => Some(true),
        Traffic::All => None,
    };
    Ok(sqlx::query_as(
        "SELECT v.id, v.visited_at, c.title, v.source, v.ip, v.is_bot
         FROM recent_article_visits v JOIN contents c ON c.id = v.content_id
         WHERE v.visited_at >= ?1 AND v.day BETWEEN ?2 AND ?3
           AND (?4 IS NULL OR v.content_id = ?4) AND (?5 IS NULL OR v.is_bot = ?5)
         ORDER BY v.visited_at DESC, v.id DESC LIMIT 50",
    )
    .bind(crate::util::now_ts() - RETENTION_SECONDS)
    .bind(start)
    .bind(end)
    .bind(article)
    .bind(bot)
    .fetch_all(pool)
    .await?)
}

pub async fn report(
    pool: &SqlitePool,
    previous_start: NaiveDate,
    start: NaiveDate,
    end: NaiveDate,
    article: Option<i64>,
    traffic: Traffic,
) -> AppResult<Report> {
    let mut tx = pool.begin().await?;
    let filter = match traffic {
        Traffic::Readers => "readers",
        Traffic::All => "all",
        Traffic::Bots => "bots",
    };
    let daily = sqlx::query_as(
        "SELECT day, SUM(CASE ?4 WHEN 'bots' THEN bot_views WHEN 'readers' THEN views - bot_views ELSE views END) FROM article_views
         WHERE day BETWEEN ?1 AND ?2 AND (?3 IS NULL OR content_id = ?3)
         GROUP BY day ORDER BY day",
    )
    .bind(previous_start)
    .bind(end)
    .bind(article)
    .bind(filter)
    .fetch_all(&mut *tx)
    .await?;
    let articles = sqlx::query_as(
        "SELECT c.id, c.title, SUM(v.views) AS views FROM article_views v
         JOIN contents c ON c.id = v.content_id
         WHERE v.day BETWEEN ? AND ?
         GROUP BY c.id HAVING SUM(CASE ?3 WHEN 'bots' THEN bot_views WHEN 'readers' THEN views - bot_views ELSE views END) > 0 ORDER BY views DESC, c.id LIMIT 10",
    )
    .bind(start)
    .bind(end)
    .bind(filter)
    .fetch_all(&mut *tx)
    .await?;
    let sources = sqlx::query_as(
        "SELECT source, SUM(CASE ?4 WHEN 'bots' THEN bot_views WHEN 'readers' THEN views - bot_views ELSE views END) AS views FROM article_views
         WHERE day BETWEEN ?1 AND ?2 AND (?3 IS NULL OR content_id = ?3)
         GROUP BY source HAVING SUM(CASE ?4 WHEN 'bots' THEN bot_views WHEN 'readers' THEN views - bot_views ELSE views END) > 0 ORDER BY views DESC, source LIMIT 10",
    )
    .bind(start)
    .bind(end)
    .bind(article)
    .bind(filter)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Report {
        daily,
        articles,
        sources,
    })
}
