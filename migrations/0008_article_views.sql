CREATE TABLE article_views (
    day        TEXT NOT NULL,
    content_id INTEGER NOT NULL REFERENCES contents(id) ON DELETE CASCADE,
    source     TEXT NOT NULL,
    views      INTEGER NOT NULL CHECK (views > 0),
    PRIMARY KEY (day, content_id, source)
) WITHOUT ROWID;

CREATE INDEX article_views_content_day ON article_views(content_id, day);
