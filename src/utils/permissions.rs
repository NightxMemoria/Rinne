//! Role hierarchy rules, kept free of API calls so they can be tested.

use std::cmp::Reverse;

/// A member's highest role. Higher position wins; on a tie the older (lower) ID wins.
pub type Rank = (u16, Reverse<u64>);

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Denied {
    #[error("You can't use that on yourself.")]
    Oneself,
    #[error("I can't moderate myself.")]
    Bot,
    #[error("The server owner can't be moderated.")]
    Owner,
    #[error("That member's highest role isn't below yours.")]
    AboveModerator,
    #[error("That member's highest role isn't below mine. Move my role higher.")]
    AboveBot,
}

pub struct Parties {
    pub owner_id: u64,
    pub moderator_id: u64,
    pub bot_id: u64,
    pub target_id: u64,
    pub moderator_rank: Rank,
    pub bot_rank: Rank,
    /// `None` if the target isn't in the server.
    pub target_rank: Option<Rank>,
}

/// `needs_bot` is false for actions that don't change the member (warnings).
pub fn check(p: &Parties, needs_bot: bool) -> Result<(), Denied> {
    if p.target_id == p.moderator_id {
        return Err(Denied::Oneself);
    }
    if p.target_id == p.bot_id {
        return Err(Denied::Bot);
    }
    if p.target_id == p.owner_id {
        return Err(Denied::Owner);
    }
    let Some(target) = p.target_rank else {
        return Ok(());
    };
    if p.moderator_id != p.owner_id && target >= p.moderator_rank {
        return Err(Denied::AboveModerator);
    }
    if needs_bot && target >= p.bot_rank {
        return Err(Denied::AboveBot);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parties(moderator: u16, bot: u16, target: u16) -> Parties {
        Parties {
            owner_id: 1,
            moderator_id: 2,
            bot_id: 3,
            target_id: 4,
            moderator_rank: (moderator, Reverse(10)),
            bot_rank: (bot, Reverse(11)),
            target_rank: Some((target, Reverse(12))),
        }
    }

    #[test]
    fn hierarchy_is_enforced() {
        assert_eq!(check(&parties(5, 5, 1), true), Ok(()));
        assert_eq!(check(&parties(1, 5, 3), true), Err(Denied::AboveModerator));
        assert_eq!(check(&parties(5, 1, 3), true), Err(Denied::AboveBot));
        assert_eq!(check(&parties(5, 1, 3), false), Ok(()));
    }

    #[test]
    fn protected_targets_are_refused() {
        for (target, expected) in [(1, Denied::Owner), (2, Denied::Oneself), (3, Denied::Bot)] {
            let mut p = parties(5, 5, 1);
            p.target_id = target;
            assert_eq!(check(&p, true), Err(expected));
        }
    }

    #[test]
    fn owner_outranks_and_non_members_pass() {
        let mut p = parties(0, 9, 5);
        p.moderator_id = p.owner_id;
        assert_eq!(check(&p, true), Ok(()));
        let mut p = parties(1, 1, 9);
        p.target_rank = None;
        assert_eq!(check(&p, true), Ok(()));
    }
}
