//! Leaderboard and XP settings.

use poise::{CreateReply, serenity_prelude as serenity};

use crate::{bot::Context, error::Error, models::server::XpConfig, services::xp, utils::embeds};

/// Show the top 10 members of this server.
#[poise::command(slash_command, guild_only)]
pub async fn leaderboard(ctx: Context<'_>) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    let top = xp::leaderboard(&ctx.data().db, guild_id.get(), 10).await?;
    let lines: Vec<String> = top
        .iter()
        .zip(1..)
        .map(|((id, m), rank)| format!("**{rank}.** <@{id}>: level {} ({} XP)", m.level, m.xp))
        .collect();
    let text = if lines.is_empty() {
        "Nobody has earned XP yet.".to_owned()
    } else {
        lines.join("\n")
    };

    let embed = embeds::base("Leaderboard").description(text);
    ctx.send(CreateReply::default().embed(embed)).await?;
    Ok(())
}

/// Change how XP is earned in this server (needs Manage Server).
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "MANAGE_GUILD",
    required_permissions = "MANAGE_GUILD"
)]
pub async fn xpconfig(
    ctx: Context<'_>,
    #[description = "Lowest XP per message"]
    #[min = 0]
    #[max = 1000]
    min: i64,
    #[description = "Highest XP per message"]
    #[min = 0]
    #[max = 1000]
    max: i64,
    #[description = "Seconds between XP rewards"]
    #[min = 0]
    #[max = 3600]
    cooldown: i64,
    #[description = "Level-up channel (leave empty to use the current chat)"]
    #[channel_types("Text")]
    channel: Option<serenity::GuildChannel>,
) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    let message = if min > max {
        "`min` can't be higher than `max`.".to_owned()
    } else {
        let config = XpConfig {
            xp_min: min,
            xp_max: max,
            cooldown_secs: cooldown,
            level_up_channel_id: channel.map(|c| c.id.get().cast_signed()),
        };
        xp::set_config(&ctx.data().db, guild_id.get(), config).await?;
        format!("Saved: {min} to {max} XP per message, {cooldown}s cooldown.")
    };
    ctx.send(CreateReply::default().content(message).ephemeral(true))
        .await?;
    Ok(())
}
