//! Persistent, opt-in GeoIP misses. Raw addresses stay in short-lived visit rows.
use super::traffic;
use crate::{error::AppResult, util::now_ts};
use sqlx::{Any, AnyPool, Transaction};
use std::{net::IpAddr, time::Duration};
use tokio::time::sleep;

const DAY: i64 = 86400;
const LIMIT: i64 = 900;

pub(super) fn public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !v.is_private()
                && !v.is_documentation()
                && !v.is_loopback()
                && !v.is_link_local()
                && a != 0
                && a < 224
                && !(a == 100 && (64..128).contains(&b))
                && !(a == 198 && matches!(b, 18 | 19))
                && !(a == 192 && ((b == 0 && c == 0) || (b == 88 && c == 99)))
        }
        IpAddr::V6(v) => {
            let [a, b, ..] = v.segments();
            (0x2000..0x4000).contains(&a)
                && a != 0x2002
                && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
                && !(a == 0x3fff && b <= 0xfff)
        }
    }
}

pub(super) async fn cached_or_queue(
    tx: &mut Transaction<'_, Any>,
    key: &str,
    now: i64,
) -> AppResult<String> {
    let cached: Option<(String, i64)> =
        sqlx::query_as("SELECT region,expires FROM geo_cache WHERE ip_key=$1")
            .bind(key)
            .fetch_optional(&mut **tx)
            .await?;
    if let Some((region, expires)) = cached
        && (region.is_empty() || expires > now)
    {
        return Ok(region);
    }
    sqlx::query("INSERT INTO geo_cache(ip_key,expires) VALUES($1,$2) ON CONFLICT(ip_key) DO UPDATE SET region='',expires=$2,attempts=0")
        .bind(key).bind(now).execute(&mut **tx).await?;
    Ok(String::new())
}

#[derive(serde::Deserialize)]
struct Answer {
    success: bool,
    ip: IpAddr,
    country: Option<String>,
    region: Option<String>,
    city: Option<String>,
}
fn parse(bytes: &[u8], ip: IpAddr) -> Option<String> {
    let a: Answer = serde_json::from_slice(bytes).ok()?;
    if !a.success || a.ip != ip {
        return None;
    }
    let mut parts = Vec::new();
    for s in [a.country, a.region, a.city].into_iter().flatten() {
        let s = s.trim();
        if s.chars().any(char::is_control) || s.len() > 160 {
            return None;
        }
        if !s.is_empty() && !parts.contains(&s.to_owned()) {
            parts.push(s.to_owned())
        }
    }
    (!parts.is_empty()).then(|| parts.join(" / "))
}

async fn fetch(client: &reqwest::Client, ip: IpAddr) -> Option<String> {
    let mut res = client
        .get(format!(
            "https://ipwho.is/{ip}?lang=zh-CN&fields=success,ip,country,region,city"
        ))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.ok()? {
        if bytes.len() + chunk.len() > 8192 {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    parse(&bytes, ip)
}

// Reserve one attempt across replicas. Never keep a DB transaction open during HTTP.
async fn claim(db: &AnyPool, now: i64) -> AppResult<Option<(String, IpAddr)>> {
    let p = traffic::policy(db).await?;
    if p.enabled == 0 || p.geo == 0 || p.geo_online == 0 {
        return Ok(None);
    }
    let job:Option<(String,String)>=sqlx::query_as(
        "SELECT g.ip_key,v.ip FROM geo_cache g JOIN site_visits v ON v.ip_key=g.ip_key
         WHERE g.region='' AND g.expires<=$1 AND v.region='' AND v.ip IS NOT NULL AND v.visited_at>=$2
         ORDER BY g.expires LIMIT 1")
        .bind(now).bind(now-p.keep_days.min(7)*DAY).fetch_optional(db).await?;
    let Some((key, raw)) = job else {
        return Ok(None);
    };
    let nets = traffic::networks(&p.exclusions)?;
    let Some(ip) = raw
        .parse()
        .ok()
        .filter(|i| public(*i) && !nets.iter().any(|n| n.contains(i)))
    else {
        sqlx::query("DELETE FROM geo_cache WHERE ip_key=$1")
            .bind(key)
            .execute(db)
            .await?;
        return Ok(None);
    };
    let mut tx = crate::db::begin_write(db).await?;
    let claimed=sqlx::query("UPDATE geo_cache SET attempts=attempts+1,expires=$1+CASE WHEN attempts=0 THEN 60 WHEN attempts=1 THEN 600 ELSE 86400 END
        WHERE ip_key=$2 AND region='' AND expires<=$1 AND EXISTS(SELECT 1 FROM traffic_policy WHERE enabled=1 AND geo=1 AND geo_online=1)")
        .bind(now).bind(&key).execute(&mut *tx).await?;
    if claimed.rows_affected() == 0 {
        return Ok(None);
    }
    let quota=sqlx::query("INSERT INTO geo_usage(day,requests) VALUES($1,1) ON CONFLICT(day) DO UPDATE SET requests=geo_usage.requests+1 WHERE geo_usage.requests<$2")
        .bind(now/DAY).bind(LIMIT).execute(&mut *tx).await?;
    if quota.rows_affected() == 0 {
        return Ok(None);
    }
    tx.commit().await?;
    Ok(Some((key, ip)))
}

async fn save(db: &AnyPool, key: &str, region: &str, now: i64) -> AppResult<()> {
    let mut tx = crate::db::begin_write(db).await?;
    let saved=sqlx::query("UPDATE geo_cache SET region=$1,expires=$2 WHERE ip_key=$3 AND EXISTS(SELECT 1 FROM traffic_policy WHERE enabled=1 AND geo=1 AND geo_online=1)")
        .bind(region).bind(now+30*DAY).bind(key).execute(&mut *tx).await?;
    if saved.rows_affected() > 0 {
        sqlx::query(
            "UPDATE site_visits SET region=$1 WHERE ip_key=$2 AND region='' AND ip IS NOT NULL",
        )
        .bind(region)
        .bind(key)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub(crate) async fn worker(db: AnyPool) {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
    else {
        tracing::warn!("GeoIP HTTPS unavailable");
        return;
    };
    loop {
        sleep(Duration::from_secs(5)).await;
        match claim(&db, now_ts()).await {
            Ok(Some((key, ip))) => {
                if let Some(region) = fetch(&client, ip).await
                    && let Err(error) = save(&db, &key, &region, now_ts()).await
                {
                    tracing::warn!(%error,"GeoIP cache write failed");
                }
            }
            Ok(None) => sleep(Duration::from_secs(15)).await,
            Err(error) => {
                tracing::warn!(%error,"GeoIP queue unavailable");
                sleep(Duration::from_secs(60)).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_addresses_and_matching_answers() {
        for raw in [
            "::1",
            "::ffff:127.0.0.1",
            "fe80::4",
            "fc00::4",
            "10.1.2.3",
            "100.64.0.1",
            "192.0.2.1",
            "224.0.0.2",
            "2001:db8::1",
        ] {
            assert!(!public(raw.parse().unwrap()));
        }
        assert!(public("2400:3200::1".parse().unwrap()));
        let body =
            r#"{"ip":"223.5.5.5","success":true,"country":"中国","region":"浙江省","city":"杭州"}"#
                .as_bytes();
        assert_eq!(
            parse(body, "223.5.5.5".parse().unwrap()).as_deref(),
            Some("中国 / 浙江省 / 杭州")
        );
        assert!(parse(body, "8.8.8.8".parse().unwrap()).is_none());
    }

    #[tokio::test]
    async fn misses_coalesce_and_quota_and_opt_in_are_enforced() {
        let db = crate::db::connect_database("sqlite::memory:", true)
            .await
            .unwrap();
        let now = now_ts();
        assert_eq!(traffic::policy(&db).await.unwrap().geo_online, 0);
        sqlx::query("INSERT INTO site_visits(visited_at,day,hour,path,ip_key,ip,source,channel,region,bot,browser,platform,device,agent) VALUES($1,'2026-12-01',1,'/','hash','8.8.8.8','','','',0,'','','','')").bind(now).execute(&db).await.unwrap();
        let mut tx = crate::db::begin_write(&db).await.unwrap();
        for _ in 0..2 {
            assert_eq!(cached_or_queue(&mut tx, "hash", now).await.unwrap(), "");
        }
        tx.commit().await.unwrap();
        assert!(claim(&db, now).await.unwrap().is_none());
        sqlx::query("UPDATE traffic_policy SET geo_online=1")
            .execute(&db)
            .await
            .unwrap();
        assert!(claim(&db, now).await.unwrap().is_some());
        assert!(claim(&db, now).await.unwrap().is_none());
        save(&db, "hash", "杭州", now).await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, String>("SELECT region FROM site_visits")
                .fetch_one(&db)
                .await
                .unwrap(),
            "杭州"
        );
        let mut tx = crate::db::begin_write(&db).await.unwrap();
        assert_eq!(
            cached_or_queue(&mut tx, "hash", now + DAY).await.unwrap(),
            "杭州"
        );
        assert_eq!(
            cached_or_queue(&mut tx, "hash", now + 31 * DAY)
                .await
                .unwrap(),
            ""
        );
        tx.commit().await.unwrap();
        sqlx::query("UPDATE site_visits SET region=''")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("UPDATE geo_usage SET requests=900")
            .execute(&db)
            .await
            .unwrap();
        assert!(claim(&db, now).await.unwrap().is_none());
    }
}

#[cfg(test)]
mod live_checks {
    use super::*;

    #[tokio::test]
    #[ignore = "requires a locally installed City MMDB"]
    async fn installed_city_database() {
        for addr in ["223.5.5.5", "119.29.29.29", "8.8.8.8", "2400:3200::1"] {
            let region = traffic::location(addr.parse().unwrap());
            println!("{addr} {region}");
            assert!(!region.is_empty());
        }
    }

    #[tokio::test]
    #[ignore = "requests only a public DNS address from IPWho.is"]
    async fn public_dns_lookup() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let region = fetch(&client, "223.5.5.5".parse().unwrap()).await.unwrap();
        println!("{region}");
        assert!(!region.is_empty());
    }
}
