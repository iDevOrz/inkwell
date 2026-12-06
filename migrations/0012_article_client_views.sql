ALTER TABLE recent_article_visits ADD COLUMN browser TEXT;
ALTER TABLE recent_article_visits ADD COLUMN platform TEXT;
ALTER TABLE recent_article_visits ADD COLUMN device TEXT;

CREATE TABLE article_client_views (
    day TEXT NOT NULL,
    content_id BIGINT NOT NULL REFERENCES contents(id) ON DELETE CASCADE,
    browser TEXT NOT NULL,
    platform TEXT NOT NULL,
    device TEXT NOT NULL,
    views BIGINT NOT NULL CHECK (views > 0),
    bot_views BIGINT NOT NULL CHECK (bot_views >= 0 AND bot_views <= views),
    PRIMARY KEY (day, content_id, browser, platform, device)
);

CREATE INDEX article_client_views_content_day ON article_client_views (content_id, day);
