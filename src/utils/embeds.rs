//! Shared embed styling.

use poise::serenity_prelude as serenity;

/// An embed with the bot's standard color.
pub fn base(title: &str) -> serenity::CreateEmbed {
    serenity::CreateEmbed::new()
        .title(title)
        .colour(serenity::Colour::BLURPLE)
}
