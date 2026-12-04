use askama::Template;
use chrono::{Days, Utc};

use super::*;
use crate::repo::analytics::{ArticleRank, SourceRank, Traffic, Visit, recent, report};

#[derive(Deserialize)]
pub(super) struct AnalyticsQuery {
    days: Option<u64>,
    #[serde(default)]
    traffic: Traffic,
    article: Option<i64>,
}

#[derive(serde::Serialize)]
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
    let data = load_analytics(&state, &ctx, query, false).await?;
    let AnalyticsData {
        days,
        article,
        article_title,
        total,
        change,
        chart,
        articles,
        sources,
        ..
    } = data;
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
    let article_peak = articles.first().map_or(1, |row| row.views);
    let source_peak = sources.first().map_or(1, |row| row.views);
    Ok(render(AnalyticsTemplate {
        ctx,
        days,
        article,
        article_title,
        total,
        change,
        chart,
        points,
        area,
        ceiling,
        articles,
        sources,
        article_peak,
        source_peak,
    })?
    .into_response())
}

#[derive(serde::Serialize)]
struct AnalyticsData {
    traffic: Traffic,
    timezone_offset: i32,
    recent_visits: Option<Vec<Visit>>,
    days: u64,
    article: Option<i64>,
    article_title: String,
    total: i64,
    change: Option<String>,
    chart: Vec<ChartDay>,
    articles: Vec<ArticleRank>,
    sources: Vec<SourceRank>,
}

pub(super) async fn analytics_json(
    State(state): State<AppState>,
    OptionalUser(session): OptionalUser,
    Query(query): Query<AnalyticsQuery>,
) -> AppResult<Response> {
    let session = session.ok_or_else(|| AppError::unauthorized("请先登录"))?;
    if !session.can_manage_content() {
        return Err(AppError::forbidden("当前账号没有后台权限"));
    }
    let ctx = admin_ctx(&state, &session, "analytics", None, None).await?;
    let data = load_analytics(&state, &ctx, query, session.is_admin()).await?;
    Ok(Json(
        json!({ "data": data, "site_title": ctx.site.title, "user": ctx.user, "csrf": ctx.csrf }),
    )
    .into_response())
}

async fn load_analytics(
    state: &AppState,
    ctx: &AdminCtx,
    query: AnalyticsQuery,
    show_visits: bool,
) -> AppResult<AnalyticsData> {
    let days = query
        .days
        .filter(|days| matches!(days, 7 | 30 | 90))
        .unwrap_or(30);
    let end = Utc::now().with_timezone(&ctx.site.timezone()).date_naive();
    let start = end - Days::new(days - 1);
    let previous_start = start - Days::new(days);
    let article_title = match query.article {
        Some(id) => sqlx::query_scalar::<_, String>(
            "SELECT title FROM contents WHERE id = $1 AND kind = 'post'",
        )
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .unwrap_or_else(|| "未知文章".to_string()),
        None => String::new(),
    };
    let data = report(
        &state.db,
        previous_start,
        start,
        end,
        query.article,
        query.traffic,
    )
    .await?;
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
    let recent_visits = if show_visits {
        Some(recent(&state.db, start, end, query.article, query.traffic).await?)
    } else {
        None
    };
    Ok(AnalyticsData {
        traffic: query.traffic,
        timezone_offset: ctx.site.timezone_offset,
        recent_visits,
        days,
        article: query.article,
        article_title,
        total,
        change,
        chart,
        articles: data.articles,
        sources: data.sources,
    })
}
