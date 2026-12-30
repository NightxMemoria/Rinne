//! Application-wide error type.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("configuration error: {0}")]
    Config(#[from] crate::config::ConfigError),
    #[error("could not read .env file: {0}")]
    Dotenv(#[from] dotenvy::Error),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("Discord error: {0}")]
    Discord(Box<serenity::Error>),
}

// Boxed by hand because serenity::Error is large.
impl From<serenity::Error> for Error {
    fn from(e: serenity::Error) -> Self {
        Self::Discord(Box::new(e))
    }
}
