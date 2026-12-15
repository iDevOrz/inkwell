use askama::Template;
use chrono::{Days, Utc};

use super::*;
use crate::repo::analytics::{
    ArticleRank, ClientRank, SourceRank, Traffic, Visit, VisitFilter, recent, report,
};

#[derive(Deserialize)]
pub(super) struct AnalyticsQuery {
    days: Option<u64>,
    #[serde(default)]
    traffic: Traffic,
    article: Option<i64>,
    tag: Option<i64>,
}

#[derive(serde::Serialize)]
struct ChartDay {
    label: String,
    views: i64,
    covered: bool,
    today: bool,
}

#[derive(serde::Serialize)]
struct TagOption {
    id: i64,
    name: String,
}

#[derive(Template)]
#[template(path = "admin/analytics.html")]
struct AnalyticsTemplate {
    ctx: AdminCtx,
    days: u64,
    traffic: &'static str,
    article: Option<i64>,
    article_title: String,
    tag: Option<i64>,
    tags: Vec<TagOption>,
    total: i64,
    active_articles: i64,
    attributed_views: i64,
    clients: Vec<ClientRank>,
    complete_change: Option<i64>,
    first_day: Option<String>,
    chart: Vec<ChartDay>,
    bars: Vec<ChartBar>,
    ceiling: i64,
    articles: Vec<ArticleRank>,
    sources: Vec<SourceRank>,
    article_peak: i64,
    source_peak: i64,
}

struct ChartBar {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    today: bool,
}

pub(super) async fn analytics_page(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Query(query): Query<AnalyticsQuery>,
) -> AppResult<Response> {
    let ctx = admin_ctx(&state, &session, "dashboard", None, None).await?;
    let data = load_analytics(&state, &ctx, query, false).await?;
    let AnalyticsData {
        days,
        traffic,
        article,
        article_title,
        tag,
        tags,
        total,
        active_articles,
        attributed_views,
        clients,
        complete_change,
        first_day,
        chart,
        articles,
        sources,
        ..
    } = data;
    let peak = chart.iter().map(|day| day.views).max().unwrap_or_default();
    let ceiling = ((peak.max(4) + 3) / 4) * 4;
    let step = 900.0 / days as f64;
    let bars = chart
        .iter()
        .enumerate()
        .filter(|(_, day)| day.covered && day.views > 0)
        .map(|(i, day)| {
            let height = day.views as f64 * 220.0 / ceiling as f64;
            ChartBar {
                x: (i as f64 + 0.15) * step,
                y: 220.0 - height,
                width: 0.7 * step,
                height,
                today: day.today,
            }
        })
        .collect();
    let article_peak = articles.first().map_or(1, |row| row.views);
    let source_peak = sources.first().map_or(1, |row| row.views);
    Ok(render(AnalyticsTemplate {
        ctx,
        days,
        traffic: traffic.filter(),
        article,
        article_title,
        tag,
        tags,
        total,
        active_articles,
        attributed_views,
        clients,
        complete_change,
        first_day,
        chart,
        bars,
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
    site_share: Option<(i64, i64)>,
    traffic: Traffic,
    timezone_offset: i32,
    recent_visits: Option<Vec<Visit>>,
    days: u64,
    article: Option<i64>,
    article_title: String,
    tag: Option<i64>,
    tags: Vec<TagOption>,
    total: i64,
    change: Option<String>,
    complete_change: Option<i64>,
    first_day: Option<String>,
    active_articles: i64,
    attributed_views: i64,
    clients: Vec<ClientRank>,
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
    let tags: Vec<_> = term::list(&state.db)
        .await?
        .into_iter()
        .map(|row| TagOption {
            id: row.term.id,
            name: row.term.name,
        })
        .collect();
    let tag = query.tag.filter(|id| tags.iter().any(|tag| tag.id == *id));
    let filter = VisitFilter {
        start,
        end,
        article: query.article,
        tag,
        traffic: query.traffic,
    };
    let data = report(&state.db, previous_start, &filter).await?;
    let previous = data
        .daily
        .iter()
        .filter(|(day, _)| *day < start)
        .map(|(_, views)| *views)
        .sum::<i64>();
    let complete_baseline_start = previous_start + Days::new(1);
    let complete_change = data
        .first_day
        .filter(|day| *day <= complete_baseline_start)
        .map(|_| {
            let sum_between = |from, until| {
                data.daily
                    .iter()
                    .filter(|(day, _)| *day >= from && *day < until)
                    .map(|(_, views)| *views)
                    .sum::<i64>()
            };
            sum_between(start, end) - sum_between(complete_baseline_start, start)
        });
    let counts: HashMap<_, _> = data.daily.into_iter().collect();
    let chart: Vec<_> = (0..days)
        .map(|offset| {
            let day = start + Days::new(offset);
            ChartDay {
                label: day.format("%Y-%m-%d").to_string(),
                views: counts.get(&day).copied().unwrap_or_default(),
                covered: data.first_day.is_some_and(|first| day >= first),
                today: day == end,
            }
        })
        .collect();
    let total = chart.iter().map(|day| day.views).sum::<i64>();
    // Keep the previous field available to already-deployed Next.js frontends.
    let change = (previous > 0).then(|| {
        let percent = (total as f64 / previous as f64 - 1.0) * 100.0;
        format!("{percent:+.1}%")
    });
    let recent_visits = if show_visits {
        Some(recent(&state.db, &filter).await?)
    } else {
        None
    };
    // Both counts must cover the same retained visits, even after a retention change.
    let site_share = if show_visits {
        Some(sqlx::query_as::<_,(i64,i64)>(
            "SELECT COUNT(CASE WHEN c.kind='post' AND ($3 IS NULL OR c.id=$3)
                 AND ($4 IS NULL OR EXISTS (SELECT 1 FROM content_terms t WHERE t.content_id=c.id AND t.term_id=$4))
                 THEN 1 END), COUNT(*)
             FROM site_visits v LEFT JOIN contents c ON c.id=v.content_id
             WHERE v.day BETWEEN $1 AND $2 AND ($5='all' OR v.bot=CASE WHEN $5='bots' THEN 1 ELSE 0 END)"
        ).bind(start.to_string()).bind(end.to_string()).bind(query.article).bind(tag)
        .bind(query.traffic.filter()).fetch_one(&state.db).await?)
    } else {
        None
    };
    Ok(AnalyticsData {
        site_share,
        traffic: query.traffic,
        timezone_offset: ctx.site.timezone_offset,
        recent_visits,
        days,
        article: query.article,
        article_title,
        tag,
        tags,
        total,
        change,
        complete_change,
        first_day: data.first_day.map(|day| day.to_string()),
        active_articles: data.active_articles,
        attributed_views: data.attributed_views,
        chart,
        articles: data.articles,
        sources: data.sources,
        clients: data.clients,
    })
}
