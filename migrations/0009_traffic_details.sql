ALTER TABLE article_views ADD COLUMN bot_views INTEGER NOT NULL DEFAULT 0
    CHECK (bot_views >= 0 AND bot_views <= views);

CREATE TABLE recent_article_visits (
    id INTEGER PRIMARY KEY,
    visited_at INTEGER NOT NULL,
    day TEXT NOT NULL,
    content_id INTEGER NOT NULL REFERENCES contents(id) ON DELETE CASCADE,
    source TEXT NOT NULL,
    ip TEXT,
    is_bot INTEGER NOT NULL CHECK (is_bot IN (0, 1))
);

CREATE INDEX recent_article_visits_time ON recent_article_visits(visited_at);
CREATE INDEX recent_article_visits_content ON recent_article_visits(content_id);
