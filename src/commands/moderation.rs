//! Moderation commands. Replies are private; the record goes to the log channel.

use std::cmp::Reverse;

use poise::{CreateReply, serenity_prelude as serenity};

use crate::{
    bot::Context,
    error::Error,
    models::moderation::{Action, Entry},
    services::moderation as service,
    utils::{embeds, permissions},
};

async fn respond(ctx: Context<'_>, text: impl Into<String>) -> Result<(), Error> {
    let reply = CreateReply::default()
        .content(text)
        .ephemeral(true)
        .allowed_mentions(serenity::CreateAllowedMentions::new());
    ctx.send(reply).await?;
    Ok(())
}

/// `None` only if Discord says the user isn't a member; other failures are errors.
async fn find_member(
    ctx: Context<'_>,
    guild: serenity::GuildId,
    user: serenity::UserId,
) -> Result<Option<serenity::Member>, Error> {
    const UNKNOWN_MEMBER: isize = 10007;
    match guild.member(ctx, user).await {
        Ok(member) => Ok(Some(member)),
        Err(serenity::Error::Http(serenity::HttpError::UnsuccessfulRequest(r)))
            if r.error.code == UNKNOWN_MEMBER =>
        {
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

fn rank(guild: &serenity::PartialGuild, member: &serenity::Member) -> permissions::Rank {
    member
        .roles
        .iter()
        .filter_map(|id| guild.roles.get(id))
        .map(|role| (role.position, Reverse(role.id.get())))
        .max()
        // Only the @everyone role, whose ID equals the server ID.
        .unwrap_or((0, Reverse(guild.id.get())))
}

/// Validates the reason and hierarchy, replying with the problem if refused.
/// Returns the cleaned reason and whether the target is a member.
async fn authorize<'a>(
    ctx: Context<'_>,
    target: serenity::UserId,
    reason: &'a str,
    needs_bot: bool,
) -> Result<Option<(&'a str, bool)>, Error> {
    let Some(reason) = service::clean_reason(reason) else {
        respond(ctx, "Give a reason of 1 to 400 characters.").await?;
        return Ok(None);
    };
    let (Some(guild_id), Some(moderator)) = (ctx.guild_id(), ctx.author_member().await) else {
        return Ok(None);
    };
    let guild = guild_id.to_partial_guild(ctx).await?;
    let bot = guild_id.member(ctx, ctx.framework().bot_id()).await?;
    let member = find_member(ctx, guild_id, target).await?;

    let parties = permissions::Parties {
        owner_id: guild.owner_id.get(),
        moderator_id: ctx.author().id.get(),
        bot_id: bot.user.id.get(),
        target_id: target.get(),
        moderator_rank: rank(&guild, &moderator),
        bot_rank: rank(&guild, &bot),
        target_rank: member.as_ref().map(|m| rank(&guild, m)),
    };
    if let Err(denied) = permissions::check(&parties, needs_bot) {
        respond(ctx, denied.to_string()).await?;
        return Ok(None);
    }
    Ok(Some((reason, member.is_some())))
}

/// Records a completed action, posts it to the log channel and confirms.
async fn finish(
    ctx: Context<'_>,
    action: Action,
    target_id: u64,
    reason: &str,
    mut note: String,
) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id().map(|g| g.get()) else {
        return Ok(());
    };
    let entry = Entry {
        guild_id,
        moderator_id: ctx.author().id.get(),
        target_id,
        action,
        reason,
    };
    let db = &ctx.data().db;
    // The action has already happened, so a logging failure is reported, not returned.
    if let Err(e) = service::record(db, &entry).await {
        tracing::error!("could not record {}: {e}", action.name());
        note.push_str("\n⚠️ It could not be saved to the database.");
    }

    let target = match action {
        Action::Purge => format!("<#{target_id}>"),
        _ => format!("<@{target_id}>"),
    };
    let embed = embeds::base(&format!("Moderation: {}", action.name()))
        .field("Moderator", format!("<@{}>", entry.moderator_id), true)
        .field("Target", target, true)
        .field("Reason", reason, false)
        .timestamp(ctx.created_at());
    if let Some(channel) = service::log_channel(db, guild_id).await? {
        let message = serenity::CreateMessage::new().embed(embed);
        if let Err(e) = serenity::ChannelId::new(channel)
            .send_message(ctx, message)
            .await
        {
            tracing::warn!("could not post to the log channel: {e}");
            note.push_str("\n⚠️ I couldn't post to the log channel.");
        }
    }
    respond(ctx, note).await
}

/// Kick a member.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "KICK_MEMBERS",
    required_permissions = "KICK_MEMBERS",
    required_bot_permissions = "KICK_MEMBERS"
)]
pub async fn kick(
    ctx: Context<'_>,
    #[description = "Member to kick"] user: serenity::User,
    #[description = "Why"] reason: String,
) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    let Some((reason, is_member)) = authorize(ctx, user.id, &reason, true).await? else {
        return Ok(());
    };
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    if !is_member {
        return respond(ctx, "That user isn't in this server.").await;
    }
    guild_id.kick_with_reason(ctx, user.id, reason).await?;
    let note = format!("Kicked <@{}>.", user.id);
    finish(ctx, Action::Kick, user.id.get(), reason, note).await
}

/// Ban a user.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "BAN_MEMBERS",
    required_permissions = "BAN_MEMBERS",
    required_bot_permissions = "BAN_MEMBERS"
)]
pub async fn ban(
    ctx: Context<'_>,
    #[description = "User to ban"] user: serenity::User,
    #[description = "Why"] reason: String,
    #[description = "Delete their messages from the last N days"]
    #[min = 0]
    #[max = 7]
    delete_days: Option<u8>,
) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    let Some((reason, _)) = authorize(ctx, user.id, &reason, true).await? else {
        return Ok(());
    };
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    let days = delete_days.unwrap_or(0).min(7);
    guild_id.ban_with_reason(ctx, user.id, days, reason).await?;
    let note = format!("Banned <@{}>.", user.id);
    finish(ctx, Action::Ban, user.id.get(), reason, note).await
}

/// Lift a ban.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "BAN_MEMBERS",
    required_permissions = "BAN_MEMBERS",
    required_bot_permissions = "BAN_MEMBERS"
)]
pub async fn unban(
    ctx: Context<'_>,
    #[description = "Banned user (paste their ID)"] user: serenity::User,
    #[description = "Why"] reason: String,
) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    let (Some(guild_id), Some(reason)) = (ctx.guild_id(), service::clean_reason(&reason)) else {
        return respond(ctx, "Give a reason of 1 to 400 characters.").await;
    };
    ctx.http()
        .remove_ban(guild_id, user.id, Some(reason))
        .await?;
    let note = format!("Unbanned <@{}>.", user.id);
    finish(ctx, Action::Unban, user.id.get(), reason, note).await
}

/// Mute a member for a while.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "MODERATE_MEMBERS",
    required_permissions = "MODERATE_MEMBERS",
    required_bot_permissions = "MODERATE_MEMBERS"
)]
pub async fn timeout(
    ctx: Context<'_>,
    #[description = "Member to time out"] user: serenity::User,
    #[description = "Length in minutes (up to 28 days)"]
    #[min = 1]
    #[max = 40320]
    minutes: u32,
    #[description = "Why"] reason: String,
) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    let Some((reason, is_member)) = authorize(ctx, user.id, &reason, true).await? else {
        return Ok(());
    };
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    if !is_member {
        return respond(ctx, "That user isn't in this server.").await;
    }
    let seconds = i64::from(minutes.clamp(1, 40320)) * 60;
    // Stay just under the 28 day limit in case the clocks differ.
    let seconds = seconds.min(28 * 24 * 60 * 60 - 60);
    let Ok(until) =
        serenity::Timestamp::from_unix_timestamp(ctx.created_at().unix_timestamp() + seconds)
    else {
        return respond(ctx, "That length isn't valid.").await;
    };
    let edit = serenity::EditMember::new()
        .disable_communication_until_datetime(until)
        .audit_log_reason(reason);
    guild_id.edit_member(ctx, user.id, edit).await?;
    let note = format!("Timed out <@{}> for {minutes} minutes.", user.id);
    finish(ctx, Action::Timeout, user.id.get(), reason, note).await
}

/// End a member's timeout.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "MODERATE_MEMBERS",
    required_permissions = "MODERATE_MEMBERS",
    required_bot_permissions = "MODERATE_MEMBERS"
)]
pub async fn untimeout(
    ctx: Context<'_>,
    #[description = "Member to unmute"] user: serenity::User,
    #[description = "Why"] reason: String,
) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    let Some((reason, is_member)) = authorize(ctx, user.id, &reason, true).await? else {
        return Ok(());
    };
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    if !is_member {
        return respond(ctx, "That user isn't in this server.").await;
    }
    let edit = serenity::EditMember::new()
        .enable_communication()
        .audit_log_reason(reason);
    guild_id.edit_member(ctx, user.id, edit).await?;
    let note = format!("Removed the timeout from <@{}>.", user.id);
    finish(ctx, Action::Untimeout, user.id.get(), reason, note).await
}

/// Delete recent messages in this channel.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "MANAGE_MESSAGES",
    required_permissions = "MANAGE_MESSAGES",
    required_bot_permissions = "MANAGE_MESSAGES | READ_MESSAGE_HISTORY | VIEW_CHANNEL"
)]
pub async fn purge(
    ctx: Context<'_>,
    #[description = "How many messages (1 to 100)"]
    #[min = 1]
    #[max = 100]
    count: u8,
    #[description = "Why"] reason: String,
) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    let Some(reason) = service::clean_reason(&reason) else {
        return respond(ctx, "Give a reason of 1 to 400 characters.").await;
    };
    let channel = ctx.channel_id();
    let recent = channel
        .messages(ctx, serenity::GetMessages::new().limit(count.clamp(1, 100)))
        .await?;
    // Discord refuses to bulk delete messages older than 14 days.
    let cutoff = ctx.created_at().unix_timestamp() - 14 * 24 * 60 * 60 + 60;
    let ids: Vec<serenity::MessageId> = recent
        .iter()
        .filter(|m| m.timestamp.unix_timestamp() > cutoff)
        .map(|m| m.id)
        .collect();
    match ids.as_slice() {
        [] => return respond(ctx, "No messages newer than 14 days to delete.").await,
        [one] => channel.delete_message(ctx, *one).await?,
        many => channel.delete_messages(ctx, many).await?,
    }
    let note = format!("Deleted {} messages.", ids.len());
    finish(ctx, Action::Purge, channel.get(), reason, note).await
}

/// Warn a member.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "MODERATE_MEMBERS",
    required_permissions = "MODERATE_MEMBERS"
)]
pub async fn warn(
    ctx: Context<'_>,
    #[description = "Member to warn"] user: serenity::User,
    #[description = "Why"] reason: String,
) -> Result<(), Error> {
    ctx.defer_ephemeral().await?;
    let Some((reason, is_member)) = authorize(ctx, user.id, &reason, false).await? else {
        return Ok(());
    };
    if !is_member || user.bot {
        return respond(ctx, "You can only warn people who are in this server.").await;
    }
    let server = match ctx.guild_id() {
        Some(id) => id.to_partial_guild(ctx).await?.name,
        None => return Ok(()),
    };
    let dm =
        serenity::CreateMessage::new().content(format!("You were warned in {server}: {reason}"));
    let mut note = format!("Warned <@{}>.", user.id);
    if user.direct_message(ctx, dm).await.is_err() {
        note.push_str(" They don't accept DMs, so tell them yourself.");
    }
    finish(ctx, Action::Warn, user.id.get(), reason, note).await
}

/// See a member's warnings.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "MODERATE_MEMBERS",
    required_permissions = "MODERATE_MEMBERS"
)]
pub async fn warnings(
    ctx: Context<'_>,
    #[description = "Whose warnings"] user: serenity::User,
) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    let (total, recent) = service::warnings(&ctx.data().db, guild_id.get(), user.id.get()).await?;
    let mut text = format!("<@{}> has {total} warning(s).", user.id);
    for (reason, at) in recent {
        // Ten reasons of 400 characters would exceed Discord's message limit.
        let short: String = reason.chars().take(150).collect();
        text.push_str(&format!("\n<t:{at}:d> {short}"));
    }
    respond(ctx, text).await
}

/// Choose the channel where moderation actions are posted.
#[poise::command(
    slash_command,
    guild_only,
    default_member_permissions = "MANAGE_GUILD",
    required_permissions = "MANAGE_GUILD"
)]
pub async fn modlog(
    ctx: Context<'_>,
    #[description = "Log channel"]
    #[channel_types("Text")]
    channel: serenity::GuildChannel,
) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    service::set_log_channel(&ctx.data().db, guild_id.get(), channel.id.get()).await?;
    respond(
        ctx,
        format!("Moderation actions will be posted in <#{}>.", channel.id),
    )
    .await
}
