//! Configuration read from environment variables.

use std::fmt;

const DEFAULT_DATABASE_URL: &str = "sqlite://data/bot.db";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("required variable {0} is not set")]
    Missing(&'static str),
    #[error("variable {0} is invalid")]
    Invalid(&'static str),
}

pub struct Config {
    pub discord_token: String,
    pub database_url: String,
    pub dev_guild_id: Option<u64>,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Takes the variable source as a function so tests never touch the real environment.
    fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let get = |key| {
            get(key)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };

        let discord_token = get("DISCORD_TOKEN").ok_or(ConfigError::Missing("DISCORD_TOKEN"))?;
        let database_url = get("DATABASE_URL").unwrap_or_else(|| DEFAULT_DATABASE_URL.to_owned());
        let dev_guild_id = get("DEV_GUILD_ID")
            .map(|v| match v.parse::<u64>() {
                Ok(id) if id != 0 => Ok(id),
                _ => Err(ConfigError::Invalid("DEV_GUILD_ID")),
            })
            .transpose()?;

        Ok(Self {
            discord_token,
            database_url,
            dev_guild_id,
        })
    }
}

// Manual impl so the token can never end up in logs.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("discord_token", &"[redacted]")
            .field("database_url", &self.database_url)
            .field("dev_guild_id", &self.dev_guild_id)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(vars: &[(&str, &str)]) -> Result<Config, ConfigError> {
        Config::from_lookup(|key| {
            vars.iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn missing_or_blank_token_is_rejected() {
        let expected = ConfigError::Missing("DISCORD_TOKEN");
        assert_eq!(load(&[]).unwrap_err(), expected);
        assert_eq!(load(&[("DISCORD_TOKEN", "  ")]).unwrap_err(), expected);
    }

    #[test]
    fn defaults_apply() {
        let config = load(&[("DISCORD_TOKEN", "t"), ("DEV_GUILD_ID", "")]).unwrap();
        assert_eq!(config.database_url, DEFAULT_DATABASE_URL);
        assert_eq!(config.dev_guild_id, None);
    }

    #[test]
    fn bad_guild_id_is_rejected() {
        for bad in ["abc", "0", "-1"] {
            let result = load(&[("DISCORD_TOKEN", "t"), ("DEV_GUILD_ID", bad)]);
            assert_eq!(result.unwrap_err(), ConfigError::Invalid("DEV_GUILD_ID"));
        }
    }

    #[test]
    fn debug_output_hides_token() {
        let config = load(&[("DISCORD_TOKEN", "super-secret")]).unwrap();
        assert!(!format!("{config:?}").contains("super-secret"));
    }
}
