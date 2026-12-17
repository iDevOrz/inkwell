//! Short-lived visitor identifiers and a separate, anonymous hourly counter.
use super::analytics::Client;
use crate::{
    error::{AppError, AppResult},
    util::{now_ts, random_token, sha256_hex},
};
use chrono::Timelike;
use ipnet::IpNet;
use sqlx::{AnyPool, FromRow};
use std::{net::IpAddr, sync::LazyLock};

#[derive(FromRow, serde::Serialize)]
pub struct Policy {
    pub enabled: i64,
    pub geo: i64,
    pub geo_online: i64,
    pub keep_days: i64,
    pub exclusions: String,
    #[serde(skip)]
    salt: String,
}
pub async fn policy(db: &AnyPool) -> AppResult<Policy> {
    let select = || sqlx::query_as::<_, Policy>("SELECT * FROM traffic_policy WHERE id=1");
    if let Some(p) = select().fetch_optional(db).await? {
        return Ok(p);
    }
    sqlx::query("INSERT INTO traffic_policy(id,salt) VALUES(1,$1) ON CONFLICT(id) DO NOTHING")
        .bind(random_token(32))
        .execute(db)
        .await?;
    Ok(select().fetch_one(db).await?)
}

pub fn networks(text: &str) -> AppResult<Vec<IpNet>> {
    if text.len() > 4096 {
        return Err(AppError::bad_request("排除列表过长"));
    }
    text.lines()
        .map(|s| s.split('#').next().unwrap_or("").trim())
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse::<IpNet>()
                .or_else(|_| s.parse::<IpAddr>().map(IpNet::from))
                .map_err(|_| AppError::bad_request("请填写有效 IP 或 CIDR"))
        })
        .collect()
}

static GEO: LazyLock<Option<maxminddb::Reader<Vec<u8>>>> = LazyLock::new(|| {
    let dir =
        std::path::PathBuf::from(std::env::var_os("DATA_DIR").unwrap_or_else(|| "data".into()));
    let path = std::env::var_os("INKWELL_GEOIP_DB")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            ["GeoLite2-City.mmdb", "dbip-city-lite.mmdb"]
                .into_iter()
                .map(|name| dir.join(name))
                .find(|path| path.is_file())
        })?;
    maxminddb::Reader::open_readfile(path)
        .map_err(|error| tracing::warn!(%error,"GeoIP unavailable"))
        .ok()
});
pub fn geo_available() -> bool {
    GEO.is_some()
}
fn pick_geo_name(names: maxminddb::geoip2::Names<'_>) -> Option<&str> {
    names
        .simplified_chinese
        .or(names.english)
        .filter(|s| !s.is_empty())
}

pub(super) fn location(ip: IpAddr) -> String {
    let Some(city) = GEO
        .as_ref()
        .and_then(|db| db.lookup(ip).ok())
        .and_then(|res| res.decode::<maxminddb::geoip2::City>().ok().flatten())
    else {
        return String::new();
    };
    [
        pick_geo_name(city.country.names),
        city.subdivisions
            .into_iter()
            .next()
            .and_then(|s| pick_geo_name(s.names)),
        pick_geo_name(city.city.names),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" / ")
}
fn channel(s: &str) -> &'static str {
    if s == ":internal" {
        return "站内";
    }
    if s == ":unknown" {
        return "无来源";
    }
    if s.starts_with(":utm:") {
        return "UTM";
    }
    let belongs = |hosts: &[&str]| {
        hosts
            .iter()
            .any(|h| s == *h || s.strip_suffix(h).is_some_and(|p| p.ends_with('.')))
    };
    if belongs(&[
        "chatgpt.com",
        "chat.openai.com",
        "perplexity.ai",
        "gemini.google.com",
        "claude.ai",
        "deepseek.com",
        "doubao.com",
        "kimi.com",
    ]) {
        "AI 助手"
    } else if belongs(&[
        "google.com",
        "google.com.hk",
        "baidu.com",
        "bing.com",
        "duckduckgo.com",
        "sogou.com",
        "so.com",
        "yahoo.com",
    ]) {
        "搜索引擎"
    } else if belongs(&[
        "weibo.com",
        "zhihu.com",
        "x.com",
        "t.co",
        "reddit.com",
        "weixin.qq.com",
        "facebook.com",
        "bilibili.com",
    ]) {
        "社交媒体"
    } else {
        "外部网站"
    }
}

pub struct Event<'a> {
    pub path: &'a str,
    pub content: Option<i64>,
    pub article: bool,
    pub key: Option<&'a str>,
    pub pending: bool,
    pub keyword: &'a str,
    pub source: &'a str,
    pub agent: &'a str,
    pub ip: Option<&'a str>,
    pub cookie: Option<String>,
    pub timezone: chrono::FixedOffset,
}
#[derive(FromRow)]
struct PreviousEvent {
    id: i64,
    path: String,
    source: String,
    visitor: Option<String>,
    reason: String,
}

pub async fn collect(db: &AnyPool, e: Event<'_>) -> AppResult<()> {
    let p = policy(db).await?;
    let ip =
        e.ip.and_then(|s| s.parse::<IpAddr>().ok())
            .map(|v| v.to_canonical());
    if p.enabled == 0
        || ip.is_some_and(|i| {
            networks(&p.exclusions).is_ok_and(|nets| nets.iter().any(|n| n.contains(&i)))
        })
    {
        return Ok(());
    }
    let mut client = Client::from_user_agent(e.agent);
    let hash = |v: String| sha256_hex(&format!("{}:{v}", p.salt));
    let visitor = e
        .cookie
        .filter(|s| s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
        .map(|v| hash(format!("cookie:{v}")))
        .or_else(|| ip.map(|i| hash(format!("fallback:{i}:{}", e.agent))));
    let ip_key = ip.map(|i| hash(format!("ip:{i}")));
    let mut region = ip.filter(|_| p.geo != 0).map(location).unwrap_or_default();
    let now = chrono::Utc::now().with_timezone(&e.timezone);
    let day = now.date_naive();
    let hour = i64::from(now.hour());
    let mut tx = crate::db::begin_write(db).await?;
    let ts = now.timestamp();
    let mut source = e.source.to_owned();
    let keyword = e.keyword;
    let mut session = random_token(16);
    let mut entry = source.clone();
    let mut reason = if client.is_bot { "UA 机器人" } else { "" };
    let mut duplicate = false;
    let mut pending_id = None;
    if let Some(key) = e.key {
        let existing = sqlx::query_as::<_, PreviousEvent>(
            "SELECT id,path,source,visitor,reason FROM site_visits WHERE event_key=$1",
        )
        .bind(key)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(raw) = existing {
            if e.pending || raw.reason != "未确认" || raw.visitor != visitor || raw.path != e.path
            {
                return Ok(());
            }
            source = raw.source;
            pending_id = Some(raw.id);
        }
    }
    if let Some(who) = visitor.as_deref() {
        if pending_id.is_none() && let Some((sid,first))=sqlx::query_as::<_,(String,String)>(
            "SELECT session_key,entry_source FROM site_visits WHERE visitor=$1 AND visited_at>$2 AND session_key<>'' ORDER BY visited_at DESC,id DESC LIMIT 1")
            .bind(who).bind(ts-1800).fetch_optional(&mut *tx).await? {
            session=sid; entry=first;
        }
        let (burst,pages,repeated):(i64,i64,i64)=sqlx::query_as(
            "SELECT COUNT(CASE WHEN visited_at>$2 THEN 1 END),COUNT(DISTINCT CASE WHEN visited_at>$3 AND path<>$4 THEN path END),COUNT(CASE WHEN path=$4 AND counted=1 AND bot=0 THEN 1 END) FROM site_visits WHERE visitor=$1 AND visited_at>$5 AND id<>$6")
            .bind(who).bind(ts-2).bind(ts-10).bind(e.path).bind(ts-30).bind(pending_id.unwrap_or(-1)).fetch_one(&mut *tx).await?;
        if !client.is_bot && (burst >= 4 || pages >= 9) {
            client.is_bot = true;
            reason = if burst >= 4 {
                "2 秒内至少 5 次请求"
            } else {
                "10 秒内至少 10 个页面"
            };
        }
        duplicate = repeated > 0 && !client.is_bot;
    }
    let counted = client.is_bot || (!e.pending && !duplicate);
    if !client.is_bot {
        reason = if e.pending {
            "未确认"
        } else if duplicate {
            "30 秒内重复"
        } else if e.key.is_some() {
            "已确认"
        } else {
            "服务端"
        };
    }
    let bot = i64::from(client.is_bot);
    let source = source.as_str();
    let mut article_visit = None;
    if counted {
        if e.article
            && let Some(id) = e.content
        {
            article_visit =
                super::analytics::record(&mut tx, day, id, source, e.ip, &client).await?;
            if article_visit.is_none() {
                return Ok(());
            }
        }
        sqlx::query(
            "INSERT INTO traffic_hours(day,hour,bot,pv) VALUES ($1,$2,$3,1)
        ON CONFLICT(day,hour,bot) DO UPDATE SET pv=traffic_hours.pv+1",
        )
        .bind(day.to_string())
        .bind(hour)
        .bind(bot)
        .execute(&mut *tx)
        .await?;
    }
    // Confirm in place so log IDs, original arrival times and geography stay stable.
    if let Some(id) = pending_id {
        sqlx::query(
            "UPDATE site_visits SET counted=$1,reason=$2,bot=$3,article_visit=$4 WHERE id=$5",
        )
        .bind(i64::from(counted))
        .bind(reason)
        .bind(bot)
        .bind(article_visit)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(());
    }
    if p.geo != 0
        && p.geo_online != 0
        && region.is_empty()
        && let (Some(addr), Some(key)) = (ip, ip_key.as_deref())
        && super::geo::public(addr)
    {
        region = super::geo::cached_or_queue(&mut tx, key, now.timestamp()).await?;
    }
    sqlx::query("INSERT INTO site_visits(visited_at,day,hour,path,content_id,article_visit,visitor,ip_key,ip,source,channel,region,bot,browser,platform,device,agent,event_key,session_key,entry_source,keyword,reason,counted)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23)")
        .bind(now.timestamp()).bind(day.to_string()).bind(hour).bind(e.path).bind(e.content).bind(article_visit)
        .bind(visitor).bind(ip_key).bind(ip.map(|i|i.to_string())).bind(source)
        .bind(channel(source)).bind(region).bind(bot).bind(client.browser).bind(client.platform).bind(client.device).bind(e.agent).bind(e.key).bind(session).bind(entry).bind(keyword).bind(reason).bind(i64::from(counted))
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn purge(db: &AnyPool) -> AppResult<()> {
    let days = policy(db).await?.keep_days;
    let mut tx = crate::db::begin_write(db).await?;
    let cutoff = now_ts() - days * 86400;
    sqlx::query("DELETE FROM geo_cache WHERE (region<>'' AND expires <= $1) OR (region='' AND NOT EXISTS (SELECT 1 FROM site_visits WHERE site_visits.ip_key=geo_cache.ip_key AND region='' AND ip IS NOT NULL AND visited_at >= $2))")
        .bind(now_ts()).bind(cutoff.max(now_ts()-7*86400)).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM geo_usage WHERE day < $1")
        .bind(now_ts() / 86400 - 1)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM recent_article_visits WHERE visited_at < $1")
        .bind(cutoff.max(now_ts() - 7 * 86400))
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE site_visits SET ip=NULL WHERE visited_at < $1 AND ip IS NOT NULL")
        .bind(now_ts() - 7 * 86400)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM site_visits WHERE visited_at < $1")
        .bind(cutoff)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
