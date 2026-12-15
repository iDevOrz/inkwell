"""Import an upgraded Inkwell SQLite snapshot into an empty PostgreSQL schema."""

import argparse
import sqlite3
import subprocess
import tempfile
from contextlib import closing
from pathlib import Path

# Foreign-key order. The self-references in contents and terms are deferred.
TABLES = (
    "users", "contents", "terms", "content_terms", "comments", "revisions",
    "links", "media", "sessions", "api_tokens", "settings", "annotations",
    "content_proposals", "content_proposal_versions", "annotation_replies",
    "article_views", "recent_article_visits", "article_client_views",
    "traffic_policy", "traffic_hours", "site_visits", "geo_cache", "geo_usage",
)

SEQUENCED_TABLES = {
    "users", "contents", "terms", "comments", "revisions", "media",
    "api_tokens", "annotations", "content_proposals", "content_proposal_versions",
    "annotation_replies", "recent_article_visits", "site_visits",
}


def identifier(name):
    return '"' + name.replace('"', '""') + '"'


def copy_field(value):
    if value is None:
        return r"\N"
    if not isinstance(value, (str, int)) or "\0" in str(value):
        raise ValueError("Expected text or integer data without embedded NUL")
    return (str(value).replace("\\", "\\\\").replace("\t", "\\t")
            .replace("\r", "\\r").replace("\n", "\\n"))


def write_import(source, script):
    source.execute("BEGIN")
    if source.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
        raise ValueError("SQLite integrity check failed")
    if source.execute("PRAGMA foreign_key_check").fetchone():
        raise ValueError("SQLite foreign key check failed")
    version = source.execute(
        "SELECT max(version) FROM _sqlx_migrations WHERE success"
    ).fetchone()[0]
    if version != 14:
        raise ValueError("Upgrade the SQLite snapshot with this Inkwell release first")

    tables = ", ".join(map(identifier, TABLES))
    script.write(f"BEGIN;\nLOCK TABLE {tables} IN ACCESS EXCLUSIVE MODE;\n")
    script.write("SET CONSTRAINTS ALL DEFERRED;\n")
    for table in TABLES:
        name = identifier(table)
        script.write(
            "DO $$ BEGIN "
            f"IF EXISTS (SELECT 1 FROM {name}) THEN "
            f"RAISE EXCEPTION 'Target table {table} must be empty'; "
            "END IF; END $$;\n"
        )

    sequences = []
    for table in TABLES:
        name = identifier(table)
        rows = source.execute(f"SELECT * FROM {name}")
        columns = ", ".join(identifier(column[0]) for column in rows.description)
        script.write(f"COPY {name} ({columns}) FROM STDIN;\n")
        for row in rows:
            script.write("\t".join(map(copy_field, row)) + "\n")
        script.write("\\.\n")

        if table in SEQUENCED_TABLES:
            highest, = source.execute(f"SELECT max(id) FROM {name}").fetchone()
            legacy_seq = source.execute(
                "SELECT seq FROM sqlite_sequence WHERE name = ?", (table,)
            ).fetchone()
            next_id = max(0, highest or 0, legacy_seq[0] if legacy_seq else 0) + 1
            sequences.append(f"ALTER TABLE {name} ALTER COLUMN id RESTART WITH {next_id};\n")

    script.write("SET CONSTRAINTS ALL IMMEDIATE;\n")
    script.writelines(sequences)

    # The PostgreSQL runtime identity is generated when the target first starts.
    script.write(
        "DELETE FROM settings WHERE name IN ('runtime_id', '__inkwell_import_target_probe__');\n"
        "COMMIT;\n"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("snapshot", type=Path, help="Path to the upgraded SQLite snapshot file")
    args = parser.parse_args()
    with closing(sqlite3.connect(args.snapshot.resolve().as_uri() + "?mode=ro", uri=True)) as source:
        with tempfile.TemporaryFile("w+", encoding="utf-8") as script:
            write_import(source, script)
            script.seek(0)
            # libpq reads the connection from PGHOST/PGDATABASE/PGUSER or PGSERVICE.
            subprocess.run(["psql", "-X", "-v", "ON_ERROR_STOP=1"], stdin=script, check=True)


if __name__ == "__main__":
    main()
