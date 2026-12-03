use std::collections::HashMap;

use serde::Serialize;
use sqlx::AnyPool;

use crate::error::AppResult;
use crate::util::{parse_bool, random_token};

#[derive(Debug, Clone, Serialize)]
pub struct SiteSettings {
    pub title: String,
    pub description: String,
    pub keywords: String,
    pub site_url: String,
    pub footer_text: String,
    pub avatar_url: String,
    pub home_quotes: String,
    pub icp_number: String,
    pub page_size: i64,
    pub timezone_offset: i32,
    pub comments_enabled: bool,
    pub comments_moderation: bool,
    pub comments_require_email: bool,
    pub feed_full_text: bool,
    pub feed_size: i64,
    pub comments_require_url: bool,
    pub comments_close_days: i64,
    pub permalink_style: String,
}

impl SiteSettings {
    pub fn post_path(&self, slug: &str) -> String {
        let prefix = if self.permalink_style == "posts" {
            "posts"
        } else {
            "archives"
        };
        format!("/{prefix}/{}", crate::util::path_segment(slug))
    }

    pub fn content_path(&self, content: &crate::models::Content) -> String {
        if content.kind == "post" {
            self.post_path(&content.slug)
        } else {
            content.public_url()
        }
    }

    pub fn allows_comments(&self, content: &crate::models::Content) -> bool {
        self.comments_enabled
            && content.allow_comments != 0
            && (self.comments_close_days == 0
                || crate::util::now_ts()
                    .saturating_sub(content.published_at.unwrap_or(content.created_at))
                    < self.comments_close_days * 86_400)
    }

    pub fn home_quote(&self) -> Option<&str> {
        use rand::seq::IndexedRandom;

        // Stored as plain text, with a blank line between entries.
        self.home_quotes
            .split("\n\n")
            .map(str::trim)
            .filter(|quote| !quote.is_empty())
            .collect::<Vec<_>>()
            .choose(&mut rand::rng())
            .copied()
    }

    pub fn copyright_year(&self) -> String {
        crate::util::format_date(crate::util::now_ts(), self.timezone_offset, "%Y")
    }

    pub fn defaults(site_url: &str) -> Self {
        Self {
            title: "我的博客".to_string(),
            description: "记录想法、笔记与文章。".to_string(),
            keywords: "博客,笔记,Rust".to_string(),
            site_url: site_url.trim_end_matches('/').to_string(),
            footer_text: String::new(),
            avatar_url: String::new(),
            home_quotes: String::new(),
            icp_number: String::new(),
            page_size: 8,
            timezone_offset: 480,
            comments_enabled: true,
            comments_moderation: true,
            comments_require_email: true,
            feed_full_text: true,
            feed_size: 20,
            comments_require_url: false,
            comments_close_days: 0,
            permalink_style: "archives".to_string(),
        }
    }

    pub fn timezone(&self) -> chrono::FixedOffset {
        crate::util::timezone(self.timezone_offset)
    }
}

pub async fn ensure_defaults(pool: &AnyPool, site_url: &str) -> AppResult<()> {
    let defaults = SiteSettings::defaults(site_url);
    let values = [
        ("site_title", defaults.title),
        ("site_description", defaults.description),
        ("site_keywords", defaults.keywords),
        ("site_url", defaults.site_url),
        ("footer_text", defaults.footer_text),
        ("avatar_url", defaults.avatar_url),
        ("home_quotes", defaults.home_quotes),
        ("icp_number", defaults.icp_number),
        ("page_size", defaults.page_size.to_string()),
        ("timezone_offset", defaults.timezone_offset.to_string()),
        ("comments_enabled", bool_value(defaults.comments_enabled)),
        (
            "comments_moderation",
            bool_value(defaults.comments_moderation),
        ),
        (
            "comments_require_email",
            bool_value(defaults.comments_require_email),
        ),
        ("feed_full_text", bool_value(defaults.feed_full_text)),
        ("feed_size", defaults.feed_size.to_string()),
        (
            "comments_require_url",
            bool_value(defaults.comments_require_url),
        ),
        (
            "comments_close_days",
            defaults.comments_close_days.to_string(),
        ),
        ("permalink_style", defaults.permalink_style),
        ("installation_id", random_token(24)),
    ];

    for (name, value) in values {
        sqlx::query(
            "INSERT INTO settings(name, value) VALUES($1, $2) ON CONFLICT(name) DO NOTHING",
        )
        .bind(name)
        .bind(value)
        .execute(pool)
        .await?;
    }

    let runtime_sql = if crate::db::is_postgres(pool) {
        "INSERT INTO settings(name, value) VALUES('runtime_id', $1)
         ON CONFLICT(name) DO NOTHING"
    } else {
        "INSERT INTO settings(name, value) VALUES('runtime_id', $1)
         ON CONFLICT(name) DO UPDATE SET value = excluded.value"
    };
    sqlx::query(runtime_sql)
        .bind(random_token(24))
        .execute(pool)
        .await?;

    Ok(())
}

pub async fn load(pool: &AnyPool, fallback_url: &str) -> AppResult<SiteSettings> {
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT name, value FROM settings")
        .fetch_all(pool)
        .await?;
    let values: HashMap<String, String> = rows.into_iter().collect();
    let defaults = SiteSettings::defaults(fallback_url);

    let get = |name: &str| values.get(name).cloned();
    let get_bool = |name: &str, fallback: bool| {
        values
            .get(name)
            .map(|value| parse_bool(value))
            .unwrap_or(fallback)
    };

    Ok(SiteSettings {
        title: get("site_title").unwrap_or(defaults.title),
        description: get("site_description").unwrap_or(defaults.description),
        keywords: get("site_keywords").unwrap_or(defaults.keywords),
        site_url: get("site_url")
            .unwrap_or(defaults.site_url)
            .trim_end_matches('/')
            .to_string(),
        footer_text: get("footer_text").unwrap_or(defaults.footer_text),
        avatar_url: get("avatar_url")
            .filter(|url| url.starts_with("https://"))
            .unwrap_or(defaults.avatar_url),
        home_quotes: get("home_quotes").unwrap_or(defaults.home_quotes),
        icp_number: get("icp_number").unwrap_or(defaults.icp_number),
        page_size: get("page_size")
            .and_then(|value| value.parse().ok())
            .unwrap_or(defaults.page_size)
            .clamp(1, 100),
        timezone_offset: get("timezone_offset")
            .and_then(|value| value.parse().ok())
            .unwrap_or(defaults.timezone_offset)
            .clamp(-12 * 60, 14 * 60),
        comments_enabled: get_bool("comments_enabled", defaults.comments_enabled),
        comments_moderation: get_bool("comments_moderation", defaults.comments_moderation),
        comments_require_email: get_bool("comments_require_email", defaults.comments_require_email),
        feed_full_text: get_bool("feed_full_text", defaults.feed_full_text),
        feed_size: get("feed_size")
            .and_then(|value| value.parse().ok())
            .unwrap_or(defaults.feed_size)
            .clamp(1, 100),
        comments_require_url: get_bool("comments_require_url", defaults.comments_require_url),
        comments_close_days: get("comments_close_days")
            .and_then(|value| value.parse().ok())
            .unwrap_or(defaults.comments_close_days)
            .clamp(0, 3650),
        permalink_style: get("permalink_style")
            .filter(|value| value == "posts")
            .unwrap_or(defaults.permalink_style),
    })
}

pub async fn update(pool: &AnyPool, settings: &SiteSettings) -> AppResult<()> {
    let values = [
        ("site_title", settings.title.clone()),
        ("site_description", settings.description.clone()),
        ("site_keywords", settings.keywords.clone()),
        (
            "site_url",
            settings.site_url.trim_end_matches('/').to_string(),
        ),
        ("footer_text", settings.footer_text.clone()),
        ("avatar_url", settings.avatar_url.clone()),
        ("home_quotes", settings.home_quotes.clone()),
        ("icp_number", settings.icp_number.clone()),
        ("page_size", settings.page_size.to_string()),
        ("timezone_offset", settings.timezone_offset.to_string()),
        ("comments_enabled", bool_value(settings.comments_enabled)),
        (
            "comments_moderation",
            bool_value(settings.comments_moderation),
        ),
        (
            "comments_require_email",
            bool_value(settings.comments_require_email),
        ),
        ("feed_full_text", bool_value(settings.feed_full_text)),
        ("feed_size", settings.feed_size.to_string()),
        (
            "comments_require_url",
            bool_value(settings.comments_require_url),
        ),
        (
            "comments_close_days",
            settings.comments_close_days.to_string(),
        ),
        ("permalink_style", settings.permalink_style.clone()),
    ];

    let mut transaction = crate::db::begin_write(pool).await?;
    for (name, value) in values {
        sqlx::query(
            "INSERT INTO settings(name, value) VALUES($1, $2) \
             ON CONFLICT(name) DO UPDATE SET value = excluded.value",
        )
        .bind(name)
        .bind(value)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

fn bool_value(value: bool) -> String {
    if value {
        "1".to_string()
    } else {
        "0".to_string()
    }
}
