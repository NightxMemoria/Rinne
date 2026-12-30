//! Per-server settings.

/// How XP is awarded in one server. The defaults match the database defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XpConfig {
    pub xp_min: i64,
    pub xp_max: i64,
    pub cooldown_secs: i64,
    pub level_up_channel_id: Option<i64>,
}

impl Default for XpConfig {
    fn default() -> Self {
        Self {
            xp_min: 15,
            xp_max: 25,
            cooldown_secs: 60,
            level_up_channel_id: None,
        }
    }
}
