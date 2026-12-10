use std::fs;
use std::path::{Component, Path};
use std::str::FromStr;

use anyhow::{Context, Result, bail, ensure};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use crate::config::Config;

const DATABASE: &str = "inkwell.db";

pub async fn create(config: &Config, destination: &Path) -> Result<()> {
    ensure!(
        !crate::db::is_postgres_url(&config.database_url),
        "PostgreSQL backups require pg_dump and a separate copy of the uploads directory"
    );
    let options = SqliteConnectOptions::from_str(&config.database_url)?;
    copy_site(options, &config.uploads_dir(), destination).await
}

pub async fn restore(source: &Path, destination: &Path) -> Result<()> {
    ensure!(
        fs::symlink_metadata(source.join(DATABASE))?
            .file_type()
            .is_file(),
        "backup database must be a regular file"
    );
    let options = SqliteConnectOptions::new().filename(source.join(DATABASE));
    copy_site(options, &source.join("uploads"), destination).await
}

async fn copy_site(
    options: SqliteConnectOptions,
    uploads: &Path,
    destination: &Path,
) -> Result<()> {
    let mut source = SqliteConnection::connect_with(&options.read_only(true)).await?;
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let parent = parent.canonicalize()?;
    let destination = parent.join(
        destination
            .file_name()
            .context("missing destination name")?,
    );
    let canonical_uploads = uploads.canonicalize()?;
    ensure!(
        destination != canonical_uploads && !destination.starts_with(&canonical_uploads),
        "destination cannot be inside the upload directory"
    );

    let mut directory = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        directory.mode(0o700);
    }
    directory.create(&destination).with_context(|| {
        format!(
            "create new destination {} (must not already exist)",
            destination.display()
        )
    })?;
    let result = snapshot(&mut source, &canonical_uploads, &destination).await;
    if result.is_err()
        && let Err(error) = fs::remove_dir_all(&destination)
    {
        tracing::warn!(%error, destination = %destination.display(), "could not remove incomplete snapshot");
    }
    result
}

async fn snapshot(source: &mut SqliteConnection, uploads: &Path, destination: &Path) -> Result<()> {
    let database = destination.join(DATABASE);
    sqlx::query("VACUUM INTO ?")
        .bind(
            database
                .to_str()
                .context("destination path must be valid UTF-8")?,
        )
        .execute(source)
        .await
        .context("snapshot SQLite database")?;
    let copied_uploads = destination.join("uploads");
    copy_uploads(uploads, &copied_uploads)?;
    verify(&database, &copied_uploads).await
}

fn copy_uploads(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir(destination)?;
    for item in fs::read_dir(source)? {
        let item = item?;
        let path = item.path();
        let target = destination.join(item.file_name());
        let kind = item.file_type()?;
        if kind.is_dir() {
            copy_uploads(&path, &target)?;
        } else if kind.is_file() {
            fs::copy(&path, &target).with_context(|| format!("copy {}", path.display()))?;
        } else {
            bail!("unsupported upload entry {}", path.display());
        }
    }
    Ok(())
}

async fn verify(database: &Path, uploads: &Path) -> Result<()> {
    let options = SqliteConnectOptions::new()
        .filename(database)
        .read_only(true);
    let mut db = SqliteConnection::connect_with(&options).await?;
    let checks: Vec<String> = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_all(&mut db)
        .await?;
    ensure!(
        checks == ["ok"],
        "SQLite integrity check failed: {}",
        checks.join(", ")
    );
    ensure!(
        sqlx::query("PRAGMA foreign_key_check")
            .fetch_optional(&mut db)
            .await?
            .is_none(),
        "database has a broken foreign key"
    );
    let files: Vec<(String, i64)> = sqlx::query_as("SELECT storage_key, size FROM media")
        .fetch_all(&mut db)
        .await?;
    for (key, size) in files {
        let relative = Path::new(&key);
        ensure!(
            !key.is_empty()
                && relative
                    .components()
                    .all(|part| matches!(part, Component::Normal(_))),
            "invalid upload key in database"
        );
        let path = uploads.join(relative);
        let file = fs::symlink_metadata(&path).with_context(|| format!("missing upload {key}"))?;
        ensure!(
            file.is_file() && file.len() == size as u64,
            "upload size mismatch: {key}"
        );
    }
    Ok(())
}
