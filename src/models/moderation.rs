//! Moderation data.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Kick,
    Ban,
    Unban,
    Timeout,
    Untimeout,
    Purge,
    Warn,
}

impl Action {
    pub fn name(self) -> &'static str {
        match self {
            Self::Kick => "kick",
            Self::Ban => "ban",
            Self::Unban => "unban",
            Self::Timeout => "timeout",
            Self::Untimeout => "untimeout",
            Self::Purge => "purge",
            Self::Warn => "warn",
        }
    }
}

/// One logged action. For purges the target is the channel.
pub struct Entry<'a> {
    pub guild_id: u64,
    pub moderator_id: u64,
    pub target_id: u64,
    pub action: Action,
    pub reason: &'a str,
}
