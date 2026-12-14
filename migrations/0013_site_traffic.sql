CREATE TABLE traffic_policy (
    id BIGINT PRIMARY KEY CHECK (id = 1),
    enabled BIGINT NOT NULL DEFAULT 1,
    geo BIGINT NOT NULL DEFAULT 1,
    keep_days BIGINT NOT NULL DEFAULT 30 CHECK (keep_days BETWEEN 1 AND 90),
    exclusions TEXT NOT NULL DEFAULT '',
    salt TEXT NOT NULL
);

CREATE TABLE traffic_hours (
    day TEXT NOT NULL,
    hour BIGINT NOT NULL,
    bot BIGINT NOT NULL,
    pv BIGINT NOT NULL,
    PRIMARY KEY(day, hour, bot)
);

CREATE TABLE site_visits (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    visited_at BIGINT NOT NULL,
    day TEXT NOT NULL,
    hour BIGINT NOT NULL,
    path TEXT NOT NULL,
    content_id BIGINT REFERENCES contents(id) ON DELETE CASCADE,
    article_visit BIGINT REFERENCES recent_article_visits(id) ON DELETE SET NULL,
    visitor TEXT,
    ip_key TEXT,
    ip TEXT,
    source TEXT NOT NULL,
    channel TEXT NOT NULL,
    region TEXT NOT NULL,
    bot BIGINT NOT NULL,
    browser TEXT NOT NULL,
    platform TEXT NOT NULL,
    device TEXT NOT NULL,
    agent TEXT NOT NULL
);
CREATE INDEX site_visits_time ON site_visits(visited_at);
CREATE INDEX site_visits_day ON site_visits(day, bot);
CREATE INDEX site_visits_visitor ON site_visits(visitor, id);
CREATE INDEX site_visits_article ON site_visits(article_visit);
CREATE INDEX site_visits_content ON site_visits(content_id);
