use chrono::NaiveDate;
use sqlx::{AnyPool, FromRow};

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

pub async fn purge(pool: &AnyPool) -> AppResult<()> {
    sqlx::query("DELETE FROM recent_article_visits WHERE visited_at < $1")
        .bind(crate::util::now_ts() - RETENTION_SECONDS)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn record(
    pool: &AnyPool,
    day: NaiveDate,
    id: i64,
    source: &str,
    ip: Option<&str>,
    is_bot: bool,
) -> AppResult<()> {
    let mut tx = crate::db::begin_write(pool).await?;
    let result = sqlx::query(
        "INSERT INTO article_views (day, content_id, source, views, bot_views)
         SELECT $1, id, $2, 1, $3 FROM contents
         WHERE id = $4 AND kind = 'post' AND status = 'published'
           AND visibility = 'public' AND deleted_at IS NULL
         ON CONFLICT (day, content_id, source) DO UPDATE SET
             views = article_views.views + 1, bot_views = article_views.bot_views + excluded.bot_views",
    )
    .bind(day.to_string())
    .bind(source)
    .bind(i64::from(is_bot))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() > 0 {
        sqlx::query("INSERT INTO recent_article_visits (visited_at, day, content_id, source, ip, is_bot) VALUES ($1, $2, $3, $4, $5, $6)")
            .bind(crate::util::now_ts()).bind(day.to_string()).bind(id).bind(source).bind(ip).bind(i64::from(is_bot))
            .execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

#[derive(serde::Serialize)]
pub struct Visit {
    pub id: i64,
    pub visited_at: i64,
    pub title: String,
    pub source: String,
    pub ip: Option<String>,
    pub is_bot: bool,
}

pub async fn recent(
    pool: &AnyPool,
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
    #[derive(FromRow)]
    struct VisitRow {
        id: i64,
        visited_at: i64,
        title: String,
        source: String,
        ip: Option<String>,
        is_bot: i64,
    }

    let rows = sqlx::query_as::<_, VisitRow>(
        "SELECT v.id, v.visited_at, c.title, v.source, v.ip, v.is_bot
         FROM recent_article_visits v JOIN contents c ON c.id = v.content_id
         WHERE v.visited_at >= $1 AND v.day BETWEEN $2 AND $3
           AND ($4 IS NULL OR v.content_id = $4) AND ($5 IS NULL OR v.is_bot = $5)
         ORDER BY v.visited_at DESC, v.id DESC LIMIT 50",
    )
    .bind(crate::util::now_ts() - RETENTION_SECONDS)
    .bind(start.to_string())
    .bind(end.to_string())
    .bind(article)
    .bind(bot.map(i64::from))
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Visit {
            id: row.id,
            visited_at: row.visited_at,
            title: row.title,
            source: row.source,
            ip: row.ip,
            is_bot: row.is_bot != 0,
        })
        .collect())
}

pub async fn report(
    pool: &AnyPool,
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
    let daily: Vec<(String, i64)> = sqlx::query_as(
        "SELECT day, CAST(SUM(CASE $4 WHEN 'bots' THEN bot_views WHEN 'readers' THEN views - bot_views ELSE views END) AS BIGINT) FROM article_views
         WHERE day BETWEEN $1 AND $2 AND ($3 IS NULL OR content_id = $3)
         GROUP BY day ORDER BY day",
    )
    .bind(previous_start.to_string())
    .bind(end.to_string())
    .bind(article)
    .bind(filter)
    .fetch_all(&mut *tx)
    .await?;
    let articles = sqlx::query_as(
        "WITH traffic AS (
             SELECT content_id, CASE $3 WHEN 'bots' THEN bot_views
                 WHEN 'readers' THEN views - bot_views ELSE views END AS visits
             FROM article_views WHERE day BETWEEN $1 AND $2
         )
         SELECT c.id, c.title, CAST(SUM(t.visits) AS BIGINT) AS views
         FROM traffic t JOIN contents c ON c.id = t.content_id
         GROUP BY c.id HAVING SUM(t.visits) > 0 ORDER BY views DESC, c.id LIMIT 10",
    )
    .bind(start.to_string())
    .bind(end.to_string())
    .bind(filter)
    .fetch_all(&mut *tx)
    .await?;
    let sources = sqlx::query_as(
        "SELECT source, CAST(SUM(CASE $4 WHEN 'bots' THEN bot_views WHEN 'readers' THEN views - bot_views ELSE views END) AS BIGINT) AS views FROM article_views
         WHERE day BETWEEN $1 AND $2 AND ($3 IS NULL OR content_id = $3)
         GROUP BY source HAVING CAST(SUM(CASE $4 WHEN 'bots' THEN bot_views WHEN 'readers' THEN views - bot_views ELSE views END) AS BIGINT) > 0 ORDER BY views DESC, source LIMIT 10",
    )
    .bind(start.to_string())
    .bind(end.to_string())
    .bind(article)
    .bind(filter)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Report {
        daily: daily
            .into_iter()
            .map(|(day, views)| {
                day.parse()
                    .map(|day| (day, views))
                    .map_err(|_| crate::error::AppError::internal("访问统计日期无效"))
            })
            .collect::<AppResult<_>>()?,
        articles,
        sources,
    })
}
