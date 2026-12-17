//! Admin-only detail reports. Never expose the salt or the raw IP digest.
use super::*;
use crate::repo::traffic::{geo_available, networks, policy, purge};
use chrono::{Datelike, Days, NaiveDate, Utc};
use sqlx::FromRow;

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Filter {
    summary: bool,
    start: String,
    end: String,
    traffic: String,
    q: String,
    visitor: String,
    channel: String,
    region: String,
    page: Option<i64>,
    export: Option<String>,
}

#[derive(FromRow, serde::Serialize)]
struct Row {
    id: i64,
    visited_at: i64,
    path: String,
    title: String,
    ip: Option<String>,
    visitor: Option<String>,
    source: String,
    channel: String,
    region: String,
    bot: i64,
    browser: String,
    platform: String,
    device: String,
    agent: String,
    session_key: String,
    entry_source: String,
    keyword: String,
    reason: String,
    counted: i64,
}

fn csv(rows: &[Row], offset: i32) -> String {
    let mut out = String::from(
        "\u{feff}时间,页面,路径,IP,来源,渠道,地域,类型,浏览器,系统,设备,User-Agent,会话,入口,搜索词,判定\r\n",
    );
    for r in rows {
        let date = crate::util::format_date(r.visited_at, offset, "%Y-%m-%d %H:%M:%S");
        for (i, s) in [
            date.as_str(),
            &r.title,
            &r.path,
            r.ip.as_deref().unwrap_or(""),
            &r.source,
            &r.channel,
            &r.region,
            if r.bot == 1 { "机器人" } else { "常规" },
            &r.browser,
            &r.platform,
            &r.device,
            &r.agent,
            &r.session_key,
            &r.entry_source,
            &r.keyword,
            &r.reason,
        ]
        .iter()
        .enumerate()
        {
            if i > 0 {
                out.push(',')
            }
            out.push('"');
            if s.trim_start().starts_with(['=', '+', '-', '@']) || s.starts_with(['\t', '\n', '\r'])
            {
                out.push('\'')
            }
            out.push_str(&s.replace('"', "\"\""));
            out.push('"');
        }
        out.push_str("\r\n");
    }
    out
}

pub(super) async fn report(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Query(f): Query<Filter>,
) -> AppResult<Response> {
    session.require_admin()?;
    let ctx = admin_ctx(&state, &session, "analytics", None, None).await?;
    let db = &state.db;
    let settings = policy(db).await?;
    let now = Utc::now().with_timezone(&ctx.site.timezone());
    let today = now.date_naive();
    let end = f
        .end
        .parse::<NaiveDate>()
        .ok()
        .filter(|day| day.year() >= 1970)
        .unwrap_or(today)
        .min(today);
    let start = f
        .start
        .parse::<NaiveDate>()
        .unwrap_or(end - Days::new(6))
        .min(end)
        .max(end - Days::new(89));
    let (start, end) = (start.to_string(), end.to_string());
    let bot: i64 = match f.traffic.as_str() {
        "bots" => 1,
        "all" => -1,
        _ => 0,
    };
    let page = f.page.unwrap_or(1).clamp(1, 1_000_000);
    let pattern = |s: &str| {
        format!(
            "%{}%",
            s.trim()
                .chars()
                .take(150)
                .collect::<String>()
                .replace('!', "!!")
                .replace('%', "!%")
                .replace('_', "!_")
        )
    };
    let export = f.export.as_deref() == Some("csv");
    let cutoff = now.timestamp() - settings.keep_days * 86400;
    let ip_cutoff = now.timestamp() - 7 * 86400;
    let rows = if f.summary {
        Vec::new()
    } else {
        sqlx::query_as::<_,Row>("SELECT v.id,v.visited_at,v.path,COALESCE(c.title,'') AS title,
        CASE WHEN v.visited_at >= $4 THEN v.ip ELSE NULL END AS ip,v.visitor,v.source,v.channel,v.region,v.bot,v.browser,v.platform,v.device,v.agent,v.session_key,v.entry_source,v.keyword,v.reason,v.counted
        FROM site_visits v LEFT JOIN contents c ON v.content_id=c.id
        WHERE v.day BETWEEN $1 AND $2 AND (v.bot=$3 OR $3=-1) AND v.visited_at >= $5
        AND ($6='' OR v.visitor=$6) AND ($7='' OR v.channel=$7) AND v.region LIKE $8 ESCAPE '!'
        AND ($9='%%' OR lower(v.path || ' ' || COALESCE(c.title,'') || ' ' || v.source || ' ' || v.browser || ' ' || v.platform || ' ' || v.device || ' ' || v.keyword || ' ' || v.entry_source || ' ' || v.reason || ' ' || v.agent || ' ' ||
          CASE WHEN v.visited_at >= $4 THEN COALESCE(v.ip,'') ELSE '' END) LIKE lower($9) ESCAPE '!')
        ORDER BY v.id DESC LIMIT $10 OFFSET $11")
        .bind(&start).bind(&end).bind(bot).bind(ip_cutoff).bind(cutoff).bind(&f.visitor).bind(&f.channel).bind(pattern(&f.region)).bind(pattern(&f.q))
        .bind(if export{5000i64}else{51}).bind(if export{0}else{(page-1)*50}).fetch_all(db).await?
    };
    if export {
        return Ok((
            [
                ("content-type", "text/csv; charset=utf-8"),
                ("content-disposition", "attachment; filename=visits.csv"),
                ("cache-control", "private, no-store"),
            ],
            csv(&rows, ctx.site.timezone_offset),
        )
            .into_response());
    }
    let totals: (i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT
        CAST(COALESCE(SUM(CASE WHEN day=$1 THEN pv ELSE 0 END),0) AS BIGINT),
        CAST(COALESCE(SUM(CASE WHEN day=$2 THEN pv ELSE 0 END),0) AS BIGINT),
        CAST(COALESCE(SUM(CASE WHEN day>=$3 THEN pv ELSE 0 END),0) AS BIGINT),
        CAST(COALESCE(SUM(pv),0) AS BIGINT),
        CAST(COALESCE(SUM(CASE WHEN day BETWEEN $4 AND $5 THEN pv ELSE 0 END),0) AS BIGINT)
        FROM traffic_hours WHERE bot=$6 OR $6=-1",
    )
    .bind(today.to_string())
    .bind((today - Days::new(1)).to_string())
    .bind(today.with_day(1).unwrap_or(today).to_string())
    .bind(&start)
    .bind(&end)
    .bind(bot)
    .fetch_one(db)
    .await?;
    let unique:(i64,i64,i64,i64)=sqlx::query_as("SELECT COUNT(DISTINCT visitor),COUNT(DISTINCT ip_key),COUNT(visitor),COUNT(ip_key) FROM site_visits
        WHERE day BETWEEN $1 AND $2 AND (bot=$3 OR $3=-1) AND counted=1 AND visited_at>=$4")
        .bind(&start).bind(&end).bind(bot).bind(cutoff).fetch_one(db).await?;
    let trend:Vec<(String,i64,i64,i64,i64)>=sqlx::query_as("WITH totals AS (
        SELECT day,CASE WHEN $1=$2 THEN hour ELSE -1 END AS slot,CAST(SUM(pv) AS BIGINT) AS pv
        FROM traffic_hours WHERE day BETWEEN $1 AND $2 AND (bot=$3 OR $3=-1) GROUP BY 1,2),
        detail AS (SELECT day,CASE WHEN $1=$2 THEN hour ELSE -1 END AS slot,COUNT(DISTINCT visitor) AS uv,COUNT(DISTINCT ip_key) AS ips
        FROM site_visits WHERE day BETWEEN $1 AND $2 AND (bot=$3 OR $3=-1) AND counted=1 AND visited_at>=$4 GROUP BY 1,2)
        SELECT t.day,t.slot,t.pv,COALESCE(d.uv,0),COALESCE(d.ips,0) FROM totals t LEFT JOIN detail d ON d.day=t.day AND d.slot=t.slot ORDER BY 1,2")
        .bind(&start).bind(&end).bind(bot).bind(cutoff).fetch_all(db).await?;
    let ranks:Vec<(String,String,i64)>=sqlx::query_as("WITH visits AS (
        SELECT channel,region,source,path,keyword,entry_source,session_key FROM site_visits WHERE day BETWEEN $1 AND $2 AND (bot=$3 OR $3=-1) AND counted=1 AND visited_at>=$4),
        grouped AS (SELECT 'channel' AS kind,channel AS label,COUNT(*) AS n FROM visits GROUP BY channel
        UNION ALL SELECT 'region',region,COUNT(*) FROM visits WHERE region<>'' GROUP BY region
        UNION ALL SELECT 'source',source,COUNT(*) FROM visits GROUP BY source
        UNION ALL SELECT 'keyword',keyword,COUNT(*) FROM visits WHERE keyword<>'' GROUP BY keyword
        UNION ALL SELECT 'entry',entry_source,COUNT(DISTINCT session_key) FROM visits WHERE entry_source<>'' GROUP BY entry_source
        UNION ALL SELECT 'path',path,COUNT(*) FROM visits GROUP BY path),
        ranked AS (SELECT *,ROW_NUMBER() OVER(PARTITION BY kind ORDER BY n DESC,label) AS pos FROM grouped)
        SELECT kind,label,n FROM ranked WHERE pos<=10 ORDER BY kind,pos")
        .bind(&start).bind(&end).bind(bot).bind(cutoff).fetch_all(db).await?;
    Ok(([("cache-control","private, no-store")],Json(json!({
        "site_title":ctx.site.title,"user":ctx.user,"csrf":ctx.csrf,"policy":settings,"geo_available":geo_available(),
        "today":today,"start":start,"end":end,"offset":ctx.site.timezone_offset,"page":page,"more":rows.len()>50,
        "rows":rows.into_iter().take(50).collect::<Vec<_>>(),"totals":totals,"unique":unique,"trend":trend,"ranks":ranks
    }))).into_response())
}

#[derive(Deserialize)]
pub(super) struct Edit {
    csrf: String,
    action: String,
    enabled: Option<String>,
    geo: Option<String>,
    geo_online: Option<String>,
    keep_days: Option<i64>,
    exclusions: Option<String>,
    ids: Option<String>,
}

pub(super) async fn edit(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
    Form(form): Form<Edit>,
) -> AppResult<Response> {
    session.require_admin()?;
    verify_csrf(&session, &form.csrf)?;
    let db = &state.db;
    match form.action.as_str() {
        "settings" => {
            let days = form
                .keep_days
                .filter(|d| (1..=90).contains(d))
                .ok_or_else(|| AppError::bad_request("保留天数应在 1 至 90 之间"))?;
            let exclusions = form.exclusions.unwrap_or_default();
            networks(&exclusions)?;
            policy(db).await?;
            sqlx::query(
                "UPDATE traffic_policy SET enabled=$1,geo=$2,keep_days=$3,exclusions=$4,geo_online=$5 WHERE id=1",
            )
            .bind(i64::from(form.enabled.is_some()))
            .bind(i64::from(form.geo.is_some()))
            .bind(days)
            .bind(exclusions)
            .bind(i64::from(form.geo.is_some() && form.geo_online.is_some()))
            .execute(db)
            .await?;
            if form.geo_online.is_none() || form.geo.is_none() || form.enabled.is_none() {
                sqlx::query("DELETE FROM geo_cache").execute(db).await?;
            }
            purge(db).await?;
        }
        "delete" => {
            let ids = form.ids.unwrap_or_default();
            let values = ids
                .split(',')
                .map(str::parse::<i64>)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| AppError::bad_request("无效记录"))?;
            if values.len() > 50 {
                return Err(AppError::bad_request("一次最多删除 50 条"));
            }
            let mut tx = crate::db::begin_write(db).await?;
            for id in values {
                sqlx::query("DELETE FROM recent_article_visits WHERE id=(SELECT article_visit FROM site_visits WHERE id=$1)").bind(id).execute(&mut *tx).await?;
                sqlx::query("DELETE FROM site_visits WHERE id=$1")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            }
            tx.commit().await?;
        }
        _ => return Err(AppError::bad_request("未知操作")),
    }
    Ok(Redirect::to("/admin").into_response())
}
