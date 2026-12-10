use anyhow::{Context, Result};
use sqlx::any::{AnyArguments, AnyPoolOptions, AnyRow};
use sqlx::query::{QueryAs, QueryScalar};
use sqlx::{Any, AnyPool, Arguments, AssertSqlSafe, Decode, Encode, FromRow, Transaction, Type};

use crate::config::Config;

pub async fn connect(config: &Config) -> Result<AnyPool> {
    std::fs::create_dir_all(&config.data_dir)
        .with_context(|| format!("create data dir {}", config.data_dir.display()))?;
    std::fs::create_dir_all(config.uploads_dir())
        .with_context(|| format!("create uploads dir {}", config.uploads_dir().display()))?;
    restrict_data_directory(&config.data_dir)?;
    restrict_data_directory(&config.uploads_dir())?;

    connect_database(&config.database_url, config.auto_migrate).await
}

pub(crate) async fn connect_database(url: &str, auto_migrate: bool) -> Result<AnyPool> {
    sqlx::any::install_default_drivers();

    if is_postgres_url(url) {
        let pool = AnyPoolOptions::new()
            .max_connections(5)
            .connect(url)
            .await
            .context("connect to PostgreSQL")?;
        let migrations = sqlx::migrate!("./migrations/postgres");
        if auto_migrate {
            migrations
                .run(&pool)
                .await
                .context("run PostgreSQL migrations")?;
        } else {
            let applied: Vec<(i64, Vec<u8>)> =
                sqlx::query_as("SELECT version, checksum FROM _sqlx_migrations WHERE success")
                    .fetch_all(&pool)
                    .await
                    .context(
                        "read migration history; run inkwell migrate before starting the server",
                    )?;
            for migration in migrations.iter() {
                anyhow::ensure!(
                    applied.iter().any(|(version, checksum)| {
                        *version == migration.version && checksum == migration.checksum.as_ref()
                    }),
                    "PostgreSQL migration {} is missing or differs; run inkwell migrate",
                    migration.version
                );
            }
        }
        return Ok(pool);
    }

    anyhow::ensure!(
        url.starts_with("sqlite:"),
        "DATABASE_URL must use sqlite, postgres or postgresql"
    );
    let (path, params) = url.split_once('?').unwrap_or((url, ""));
    let mut options: Vec<_> = url::form_urlencoded::parse(params.as_bytes()).collect();
    let memory = matches!(path, "sqlite::memory:" | "sqlite://:memory:")
        || options
            .iter()
            .any(|(key, value)| key == "mode" && value == "memory");
    options.retain(|(key, value)| key != "mode" || value == "memory" || value == "ro");
    if !options.iter().any(|(key, _)| key == "mode") {
        options.push(("mode".into(), "rwc".into()));
    }
    let params = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(options)
        .finish();
    let pool = AnyPoolOptions::new()
        .max_connections(if memory { 1 } else { 5 })
        .after_connect(|conn, _| {
            Box::pin(async move {
                sqlx::raw_sql(
                    "PRAGMA busy_timeout = 10000;
                 PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = NORMAL;
                 PRAGMA foreign_keys = ON;",
                )
                .execute(conn)
                .await?;
                Ok(())
            })
        })
        .connect(&format!("{path}?{params}"))
        .await
        .context("connect to SQLite")?;
    anyhow::ensure!(
        auto_migrate,
        "INKWELL_AUTO_MIGRATE=false requires PostgreSQL"
    );
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("run SQLite migrations")?;

    Ok(pool)
}

pub(crate) fn is_postgres_url(url: &str) -> bool {
    url.starts_with("postgres://") || url.starts_with("postgresql://")
}

pub(crate) fn is_postgres(pool: &AnyPool) -> bool {
    is_postgres_url(pool.connect_options().database_url.as_str())
}

/// Serialize read-modify-write transactions across app instances. SQLite takes
/// its reserved write lock up front. PostgreSQL releases the advisory lock
/// automatically at the end of the transaction.
pub async fn begin_write(pool: &AnyPool) -> sqlx::Result<Transaction<'static, Any>> {
    if is_postgres(pool) {
        let mut transaction = pool.begin().await?;
        sqlx::query("SELECT 1 FROM pg_advisory_xact_lock(1768844140, 1)")
            .execute(&mut *transaction)
            .await?;
        Ok(transaction)
    } else {
        pool.begin_with("BEGIN IMMEDIATE").await
    }
}

/// Both drivers accept numbered parameters, while SQLx's Any builder emits
/// question marks. Keep dynamic SQL fragments static and bind values separately.
pub(crate) struct QueryBuilder {
    sql: String,
    arguments: AnyArguments,
}

impl QueryBuilder {
    pub(crate) fn new(sql: &'static str) -> Self {
        Self {
            sql: sql.into(),
            arguments: AnyArguments::default(),
        }
    }

    pub(crate) fn push(&mut self, sql: &'static str) -> &mut Self {
        self.sql.push_str(sql);
        self
    }

    pub(crate) fn push_bind<'a, T: Encode<'a, Any> + Type<Any>>(&mut self, value: T) -> &mut Self {
        use std::fmt::Write;
        self.arguments.add(value).expect("encode query parameter");
        write!(self.sql, "${}", self.arguments.len()).expect("write to SQL string");
        self
    }

    pub(crate) fn push_bind_list<'a, T: Encode<'a, Any> + Type<Any>>(
        &mut self,
        values: impl IntoIterator<Item = T>,
    ) {
        for (index, value) in values.into_iter().enumerate() {
            if index != 0 {
                self.push(", ");
            }
            self.push_bind(value);
        }
    }

    pub(crate) fn build_query_as<O>(self) -> QueryAs<'static, Any, O, AnyArguments>
    where
        O: for<'r> FromRow<'r, AnyRow>,
    {
        sqlx::query_as_with(AssertSqlSafe(self.sql), self.arguments)
    }

    pub(crate) fn build_query_scalar<O>(self) -> QueryScalar<'static, Any, O, AnyArguments>
    where
        O: for<'r> Decode<'r, Any> + Type<Any>,
    {
        sqlx::query_scalar_with(AssertSqlSafe(self.sql), self.arguments)
    }
}

#[cfg(unix)]
fn restrict_data_directory(path: &std::path::Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
        .with_context(|| format!("restrict data directory permissions {}", path.display()))
}

#[cfg(not(unix))]
fn restrict_data_directory(_path: &std::path::Path) -> Result<()> {
    Ok(())
}
