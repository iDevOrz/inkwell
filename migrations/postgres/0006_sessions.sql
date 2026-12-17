ALTER TABLE site_visits ADD COLUMN event_key TEXT;
ALTER TABLE site_visits ADD COLUMN session_key TEXT NOT NULL DEFAULT '';
ALTER TABLE site_visits ADD COLUMN entry_source TEXT NOT NULL DEFAULT '';
ALTER TABLE site_visits ADD COLUMN keyword TEXT NOT NULL DEFAULT '';
ALTER TABLE site_visits ADD COLUMN reason TEXT NOT NULL DEFAULT '';
ALTER TABLE site_visits ADD COLUMN counted BIGINT NOT NULL DEFAULT 1;
CREATE UNIQUE INDEX site_event ON site_visits(event_key);
CREATE INDEX site_activity ON site_visits(visitor,visited_at);
