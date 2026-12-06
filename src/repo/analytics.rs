use chrono::NaiveDate;
use sqlx::{AnyPool, FromRow};

use crate::error::AppResult;

#[derive(FromRow, serde::Serialize)]
pub struct ArticleRank {
    pub id: i64,
    pub title: String,
    pub views: i64,
    #[serde(skip)]
    total_articles: i64,
}

#[derive(FromRow, serde::Serialize)]
pub struct SourceRank {
    pub source: String,
    pub views: i64,
    #[serde(skip)]
    attributed_views: i64,
}

#[derive(FromRow, serde::Serialize)]
pub struct ClientRank {
    pub dimension: String,
    pub label: String,
    pub views: i64,
}

pub struct Report {
    pub first_day: Option<NaiveDate>,
    pub active_articles: i64,
    pub attributed_views: i64,
    pub clients: Vec<ClientRank>,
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

impl Traffic {
    pub(crate) fn filter(self) -> &'static str {
        match self {
            Self::Readers => "readers",
            Self::All => "all",
            Self::Bots => "bots",
        }
    }
}

pub struct VisitFilter {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub article: Option<i64>,
    pub tag: Option<i64>,
    pub traffic: Traffic,
}

pub struct Client {
    browser: &'static str,
    platform: &'static str,
    device: &'static str,
    is_bot: bool,
}

impl Client {
    pub fn from_user_agent(agent: &str) -> Self {
        let agent = agent.to_ascii_lowercase();
        let is_bot = [
            "bot",
            "crawler",
            "spider",
            "slurp",
            "headlesschrome",
            "curl/",
            "wget/",
            "python-urllib/",
        ]
        .iter()
        .any(|marker| agent.contains(marker));
        let label = |variants: &[(&'static str, &[&str])]| {
            variants.iter().find_map(|(label, patterns)| {
                patterns
                    .iter()
                    .any(|pattern| agent.contains(pattern))
                    .then_some(*label)
            })
        };
        let browser = if is_bot {
            "疑似机器人"
        } else {
            label(&[
                ("微信", &["micromessenger"]),
                ("Edge", &["edg/", "edga/", "edgios/", "edge/"]),
                ("Opera", &["opr/", "opios/", "opera/"]),
                ("Samsung Internet", &["samsungbrowser/"]),
                ("Firefox", &["firefox/", "fxios/"]),
                ("Chrome", &["chrome/", "crios/"]),
                ("Chromium", &["chromium/"]),
                ("Safari", &["safari/"]),
            ])
            .unwrap_or("未知")
        };
        let platform = label(&[
            ("iOS / iPadOS", &["iphone", "ipad", "ipod"]),
            ("Android", &["android"]),
            ("Windows", &["windows"]),
            ("ChromeOS", &["cros"]),
            ("macOS", &["macintosh", "mac os x"]),
            ("Linux", &["linux"]),
        ])
        .unwrap_or("未知");
        let device = if is_bot {
            "未知"
        } else if agent.contains("ipad")
            || agent.contains("tablet")
            || (platform == "Android" && !agent.contains("mobile"))
        {
            "平板"
        } else if agent.contains("mobile") || platform == "iOS / iPadOS" {
            "手机"
        } else if platform != "未知" {
            "桌面"
        } else {
            "未知"
        };
        Self {
            browser,
            platform,
            device,
            is_bot,
        }
    }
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
    client: Client,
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
    .bind(i64::from(client.is_bot))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() > 0 {
        sqlx::query(
            "INSERT INTO recent_article_visits
             (visited_at, day, content_id, source, ip, is_bot, browser, platform, device)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(crate::util::now_ts())
        .bind(day.to_string())
        .bind(id)
        .bind(source)
        .bind(ip)
        .bind(i64::from(client.is_bot))
        .bind(client.browser)
        .bind(client.platform)
        .bind(client.device)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO article_client_views
             (day, content_id, browser, platform, device, views, bot_views)
             VALUES ($1, $2, $3, $4, $5, 1, $6)
             ON CONFLICT (day, content_id, browser, platform, device) DO UPDATE
             SET views = article_client_views.views + 1,
                 bot_views = article_client_views.bot_views + excluded.bot_views",
        )
        .bind(day.to_string())
        .bind(id)
        .bind(client.browser)
        .bind(client.platform)
        .bind(client.device)
        .bind(i64::from(client.is_bot))
        .execute(&mut *tx)
        .await?;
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
    pub browser: Option<String>,
    pub platform: Option<String>,
    pub device: Option<String>,
}

pub async fn recent(pool: &AnyPool, filter: &VisitFilter) -> AppResult<Vec<Visit>> {
    let bot = match filter.traffic {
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
        browser: Option<String>,
        platform: Option<String>,
        device: Option<String>,
    }

    let rows = sqlx::query_as::<_, VisitRow>(
        "SELECT v.id, v.visited_at, c.title, v.source, v.ip, v.is_bot, v.browser, v.platform, v.device
         FROM recent_article_visits v JOIN contents c ON c.id = v.content_id
         WHERE v.visited_at >= $1 AND v.day BETWEEN $2 AND $3
           AND ($4 IS NULL OR v.content_id = $4) AND ($5 IS NULL OR v.is_bot = $5)
           AND ($6 IS NULL OR EXISTS (SELECT 1 FROM content_terms ct
               WHERE ct.content_id = v.content_id AND ct.term_id = $6))
         ORDER BY v.visited_at DESC, v.id DESC LIMIT 50",
    )
    .bind(crate::util::now_ts() - RETENTION_SECONDS)
    .bind(filter.start.to_string())
    .bind(filter.end.to_string())
    .bind(filter.article)
    .bind(bot.map(i64::from))
    .bind(filter.tag)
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
            browser: row.browser,
            platform: row.platform,
            device: row.device,
        })
        .collect())
}

fn parse_day(day: String) -> AppResult<NaiveDate> {
    day.parse()
        .map_err(|_| crate::error::AppError::internal("访问统计日期无效"))
}

impl SourceRank {
    pub fn label(&self) -> &str {
        source_label(&self.source)
    }
}

fn source_label(source: &str) -> &str {
    match source {
        "" => "历史来源未区分",
        ":internal" => "站内跳转",
        ":unknown" => "无来源信息",
        source => source.strip_prefix(":utm:").unwrap_or(source),
    }
}

pub async fn report(
    pool: &AnyPool,
    previous_start: NaiveDate,
    filter: &VisitFilter,
) -> AppResult<Report> {
    let mut tx = pool.begin().await?;
    let traffic = filter.traffic.filter();
    let first_day: Option<String> = sqlx::query_scalar("SELECT MIN(day) FROM article_views")
        .fetch_one(&mut *tx)
        .await?;
    let daily: Vec<(String, i64)> = sqlx::query_as(
        "SELECT v.day, CAST(SUM(CASE $4 WHEN 'bots' THEN v.bot_views
                  WHEN 'readers' THEN v.views - v.bot_views ELSE v.views END) AS BIGINT)
         FROM article_views v WHERE v.day BETWEEN $1 AND $2 AND ($3 IS NULL OR v.content_id = $3)
           AND ($5 IS NULL OR EXISTS (SELECT 1 FROM content_terms ct
               WHERE ct.content_id = v.content_id AND ct.term_id = $5))
         GROUP BY v.day ORDER BY v.day",
    )
    .bind(previous_start.to_string())
    .bind(filter.end.to_string())
    .bind(filter.article)
    .bind(traffic)
    .bind(filter.tag)
    .fetch_all(&mut *tx)
    .await?;
    let articles: Vec<ArticleRank> = sqlx::query_as(
        "WITH traffic AS (
             SELECT v.content_id, CASE $3 WHEN 'bots' THEN v.bot_views
                 WHEN 'readers' THEN v.views - v.bot_views ELSE v.views END AS visits
             FROM article_views v WHERE v.day BETWEEN $1 AND $2
               AND ($4 IS NULL OR v.content_id = $4)
               AND ($5 IS NULL OR EXISTS (SELECT 1 FROM content_terms ct
                   WHERE ct.content_id = v.content_id AND ct.term_id = $5))
         )
         SELECT c.id, c.title, CAST(SUM(t.visits) AS BIGINT) AS views,
                COUNT(*) OVER () AS total_articles
         FROM traffic t JOIN contents c ON c.id = t.content_id
         GROUP BY c.id, c.title HAVING SUM(t.visits) > 0 ORDER BY views DESC, c.id LIMIT 10",
    )
    .bind(filter.start.to_string())
    .bind(filter.end.to_string())
    .bind(traffic)
    .bind(filter.article)
    .bind(filter.tag)
    .fetch_all(&mut *tx)
    .await?;
    let sources: Vec<SourceRank> = sqlx::query_as(
        "WITH ranked AS (
            SELECT v.source, CAST(SUM(CASE $4 WHEN 'bots' THEN v.bot_views
                WHEN 'readers' THEN v.views - v.bot_views ELSE v.views END) AS BIGINT) AS views
            FROM article_views v WHERE v.day BETWEEN $1 AND $2 AND ($3 IS NULL OR v.content_id = $3)
              AND ($5 IS NULL OR EXISTS (SELECT 1 FROM content_terms ct
                  WHERE ct.content_id = v.content_id AND ct.term_id = $5))
            GROUP BY v.source
         )
         SELECT source, views, CAST(SUM(CASE WHEN source NOT IN ('', ':internal', ':unknown')
                     THEN views ELSE 0 END) OVER () AS BIGINT) AS attributed_views
         FROM ranked WHERE views > 0 ORDER BY views DESC, source LIMIT 10",
    )
    .bind(filter.start.to_string())
    .bind(filter.end.to_string())
    .bind(filter.article)
    .bind(traffic)
    .bind(filter.tag)
    .fetch_all(&mut *tx)
    .await?;
    let clients = sqlx::query_as(
        "WITH selected AS (
             SELECT v.browser, v.platform, v.device, CASE $4 WHEN 'bots' THEN v.bot_views
                WHEN 'readers' THEN v.views - v.bot_views ELSE v.views END AS views
             FROM article_client_views v WHERE v.day BETWEEN $1 AND $2
               AND ($3 IS NULL OR v.content_id = $3)
               AND ($5 IS NULL OR EXISTS (SELECT 1 FROM content_terms ct
                   WHERE ct.content_id = v.content_id AND ct.term_id = $5))
         ), categories AS (
             SELECT 'browser' AS dimension, browser AS label, views FROM selected
             UNION ALL SELECT 'platform', platform, views FROM selected
             UNION ALL SELECT 'device', device, views FROM selected
         )
         SELECT dimension, label, CAST(SUM(views) AS BIGINT) AS views FROM categories
         GROUP BY dimension, label HAVING SUM(views) > 0 ORDER BY views DESC, label",
    )
    .bind(filter.start.to_string())
    .bind(filter.end.to_string())
    .bind(filter.article)
    .bind(traffic)
    .bind(filter.tag)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Report {
        first_day: first_day.map(parse_day).transpose()?,
        active_articles: articles.first().map_or(0, |row| row.total_articles),
        attributed_views: sources.first().map_or(0, |row| row.attributed_views),
        daily: daily
            .into_iter()
            .map(|(day, views)| Ok((parse_day(day)?, views)))
            .collect::<AppResult<_>>()?,
        articles,
        sources,
        clients,
    })
}
