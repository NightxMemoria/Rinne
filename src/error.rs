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
    #[error("download failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("could not draw the image: {0}")]
    Image(#[from] image::ImageError),
    #[error("background task failed: {0}")]
    Task(#[from] tokio::task::JoinError),
    #[error("Discord error: {0}")]
    Discord(Box<serenity::Error>),
}

// Boxed by hand because serenity::Error is large.
impl From<serenity::Error> for Error {
    fn from(e: serenity::Error) -> Self {
        Self::Discord(Box::new(e))
    }
}

impl Error {
    /// What to tell a Discord user. Internal details stay in the logs.
    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Database(_) | Self::Migration(_) => {
                "I couldn't use my database. Try again in a moment."
            }
            Self::Discord(e) => match e.as_ref() {
                serenity::Error::Http(http)
                    if http.status_code().is_some_and(|s| s.as_u16() == 403) =>
                {
                    "Discord refused that. Check my permissions and role position."
                }
                _ => "Discord didn't accept that request. Try again.",
            },
            Self::Http(_) => "I couldn't download that image. Try again.",
            Self::Image(_) | Self::Task(_) => "I couldn't create that image.",
            Self::Config(_) | Self::Dotenv(_) => "Something went wrong.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_messages_hide_internal_details() {
        let error = Error::from(sqlx::Error::Protocol("secret internal detail".into()));
        assert!(error.user_message().contains("database"));
        assert!(!error.user_message().contains("secret"));
    }
}
