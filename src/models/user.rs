//! Member data.

/// A member's progress in one server. New members start at zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MemberXp {
    pub xp: i64,
    pub level: i64,
}
