use askama::Template;
use chrono::{Days, Utc};

use super::*;
use crate::repo::analytics::{ArticleRank, SourceRank, report};

#[derive(Deserialize)]
pub(super) struct AnalyticsQuery {
    days: Option<u64>,
    article: Option<i64>,
}

struct ChartDay {
    label: String,
    views: i64,
}

#[derive(Template)]
#[template(path = "admin/analytics.html")]
struct AnalyticsTemplate {
    ctx: AdminCtx,
    days: u64,
    article: Option<i64>,
    article_title: String,
    total: i64,
    change: Option<String>,
    chart: Vec<ChartDay>,
    points: String,
    area: String,
    ceiling: i64,
    articles: Vec<ArticleRank>,
    sources: Vec<SourceRank>,
    article_peak: i64,
    source_peak: i64,
}

pub(super) async fn analytics_page(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Query(query): Query<AnalyticsQuery>,
) -> AppResult<Response> {
    let ctx = admin_ctx(&state, &session, "analytics", None, None).await?;
    let days = match query.days {
        Some(days @ (7 | 30 | 90)) => days,
        _ => 30,
    };
    let end = Utc::now().with_timezone(&ctx.site.timezone()).date_naive();
    let start = end - Days::new(days - 1);
    let previous_start = start - Days::new(days);
    let article_title = match query.article {
        Some(id) => sqlx::query_scalar::<_, String>(
            "SELECT title FROM contents WHERE id = ? AND kind = 'post'",
        )
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .unwrap_or_else(|| "未知文章".to_string()),
        None => String::new(),
    };
    let data = report(&state.db, previous_start, start, end, query.article).await?;
    let previous: i64 = data
        .daily
        .iter()
        .filter(|(day, _)| *day < start)
        .map(|(_, views)| views)
        .sum();
    let counts: HashMap<_, _> = data.daily.into_iter().collect();
    let chart: Vec<_> = (0..days)
        .map(|offset| {
            let day = start + Days::new(offset);
            ChartDay {
                label: day.format("%Y-%m-%d").to_string(),
                views: counts.get(&day).copied().unwrap_or_default(),
            }
        })
        .collect();
    let total = chart.iter().map(|day| day.views).sum::<i64>();
    let change = (previous > 0).then(|| {
        let percent = (total as f64 / previous as f64 - 1.0) * 100.0;
        format!("{percent:+.1}%")
    });
    let peak = chart.iter().map(|day| day.views).max().unwrap_or_default();
    let ceiling = ((peak.max(4) + 3) / 4) * 4;
    let points = chart
        .iter()
        .enumerate()
        .map(|(i, day)| {
            let x = (i as f64 + 0.5) * 900.0 / days as f64;
            let y = 220.0 * (1.0 - day.views as f64 / ceiling as f64);
            format!("{x:.2},{y:.2}")
        })
        .collect::<Vec<_>>()
        .join(" ");
    let inset = 450.0 / days as f64;
    let area = format!("{inset:.2},220 {points} {:.2},220", 900.0 - inset);
    let article_peak = data.articles.first().map_or(1, |row| row.views);
    let source_peak = data.sources.first().map_or(1, |row| row.views);
    Ok(render(AnalyticsTemplate {
        ctx,
        days,
        article: query.article,
        article_title,
        total,
        change,
        chart,
        points,
        area,
        ceiling,
        articles: data.articles,
        sources: data.sources,
        article_peak,
        source_peak,
    })?
    .into_response())
}
