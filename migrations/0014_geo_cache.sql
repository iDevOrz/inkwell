ALTER TABLE traffic_policy ADD COLUMN geo_online BIGINT NOT NULL DEFAULT 0;
CREATE TABLE geo_cache (
    ip_key TEXT PRIMARY KEY,
    region TEXT NOT NULL DEFAULT '',
    expires BIGINT NOT NULL,
    attempts BIGINT NOT NULL DEFAULT 0
);
CREATE INDEX geo_pending ON geo_cache(expires) WHERE region='';
CREATE INDEX visits_geo ON site_visits(ip_key, visited_at) WHERE region='';
CREATE TABLE geo_usage (
    day BIGINT PRIMARY KEY,
    requests BIGINT NOT NULL
);
