-- Keep a stable link from each former category to its migrated tag.
CREATE TABLE category_tag_aliases (
    legacy_id   BIGINT PRIMARY KEY NOT NULL,
    legacy_slug TEXT NOT NULL UNIQUE,
    tag_id      BIGINT NOT NULL REFERENCES terms(id) ON DELETE CASCADE
);

-- Coalesce matching names, preferring an existing tag and then the oldest category.
INSERT INTO category_tag_aliases (legacy_id, legacy_slug, tag_id)
SELECT category.id, category.slug, COALESCE(
    (SELECT MIN(tag.id) FROM terms tag
     WHERE tag.kind = 'tag' AND tag.slug = category.slug AND LOWER(tag.name) = LOWER(category.name)),
    (SELECT MIN(tag.id) FROM terms tag
     WHERE tag.kind = 'tag' AND LOWER(tag.name) = LOWER(category.name)),
    (SELECT MIN(other.id) FROM terms other
     WHERE other.kind = 'category' AND LOWER(other.name) = LOWER(category.name))
)
FROM terms category
WHERE category.kind = 'category';

INSERT INTO content_terms (content_id, term_id)
SELECT links.content_id, aliases.tag_id
FROM content_terms links JOIN category_tag_aliases aliases ON aliases.legacy_id = links.term_id
WHERE aliases.legacy_id <> aliases.tag_id
ON CONFLICT (content_id, term_id) DO NOTHING;

CREATE INDEX category_tag_aliases_tag_id ON category_tag_aliases (tag_id);

-- Preserve descriptions and parent references from merged rows.
WITH descriptions AS (
    SELECT aliases.tag_id, group_concat(category.description, '
') AS text
    FROM category_tag_aliases aliases
    JOIN terms category ON category.id = aliases.legacy_id
    JOIN terms target ON target.id = aliases.tag_id
    WHERE aliases.legacy_id <> aliases.tag_id
      AND NULLIF(TRIM(category.description), '') IS NOT NULL
      AND category.description <> COALESCE(target.description, '')
    GROUP BY aliases.tag_id
)
UPDATE terms
SET description = CASE
    WHEN NULLIF(TRIM(terms.description), '') IS NULL THEN descriptions.text
    ELSE terms.description || '
' || descriptions.text
END
FROM descriptions
WHERE terms.id = descriptions.tag_id;

UPDATE terms
SET parent_id = CASE WHEN terms.id = aliases.tag_id THEN NULL ELSE aliases.tag_id END
FROM category_tag_aliases aliases
WHERE terms.parent_id = aliases.legacy_id AND aliases.legacy_id <> aliases.tag_id;

DELETE FROM terms
WHERE id IN (SELECT legacy_id FROM category_tag_aliases WHERE legacy_id <> tag_id);

-- Identical slugs can still belong to different topics. Preserve both and
-- redirect the old category URL to its unique new tag URL.
WITH RECURSIVE candidates (id, slug) AS (
    SELECT id, slug FROM terms WHERE kind = 'category'
    UNION ALL
    SELECT candidate.id, candidate.slug || '-' || candidate.id
    FROM candidates candidate
    WHERE EXISTS (SELECT 1 FROM terms WHERE slug = candidate.slug AND id <> candidate.id)
)
UPDATE terms
SET kind = 'tag', slug = candidate.slug
FROM candidates candidate
WHERE terms.id = candidate.id
  AND NOT EXISTS (SELECT 1 FROM terms other WHERE other.slug = candidate.slug AND other.id <> candidate.id);

CREATE TRIGGER terms_tags_only_insert BEFORE INSERT ON terms
WHEN NEW.kind <> 'tag'
BEGIN
    SELECT RAISE(ABORT, 'terms must be tags');
END;

CREATE TRIGGER terms_tags_only_update BEFORE UPDATE OF kind ON terms
WHEN NEW.kind <> 'tag'
BEGIN
    SELECT RAISE(ABORT, 'terms must be tags');
END;
