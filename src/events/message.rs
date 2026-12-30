//! Reacts to new messages.

use std::time::Instant;

use poise::serenity_prelude as serenity;
use rand::RngExt;

use crate::{
    bot::Data,
    error::Error,
    services::{image_responses, reactions, xp},
};

pub async fn handle(
    ctx: &serenity::Context,
    data: &Data,
    message: &serenity::Message,
) -> Result<(), Error> {
    // Only people chatting in a server count: no bots (including this one), DMs
    // or system messages. Edits are separate events, so a message is handled once.
    let Some(guild_id) = message.guild_id else {
        return Ok(());
    };
    let normal = matches!(
        message.kind,
        serenity::MessageType::Regular | serenity::MessageType::InlineReply
    );
    if message.author.bot || message.webhook_id.is_some() || !normal {
        return Ok(());
    }

    // A failure in one feature must not stop the other.
    let xp_result = award_xp(ctx, data, guild_id, message).await;
    let reaction_result = add_reaction(ctx, data, guild_id, message).await;
    let image_result = send_image(ctx, data, guild_id, message).await;
    xp_result.and(reaction_result).and(image_result)
}

async fn add_reaction(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: serenity::GuildId,
    message: &serenity::Message,
) -> Result<(), Error> {
    let pairs = reactions::all(&data.db, guild_id.get()).await?;
    let (words, emojis): (Vec<String>, Vec<String>) = pairs.into_iter().unzip();
    let Some(word) = image_responses::find_match(&message.content, &words) else {
        return Ok(());
    };
    let emoji = words.iter().zip(&emojis).find(|(w, _)| w.as_str() == word);
    // Saved values were validated, so parsing only fails if the database was edited.
    if let Some((_, emoji)) = emoji
        && let Ok(reaction) = serenity::ReactionType::try_from(emoji.as_str())
    {
        message.react(ctx, reaction).await?;
    }
    Ok(())
}

async fn send_image(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: serenity::GuildId,
    message: &serenity::Message,
) -> Result<(), Error> {
    let keywords = image_responses::keywords(&data.db, guild_id.get()).await?;
    let Some(word) = image_responses::find_match(&message.content, &keywords) else {
        return Ok(());
    };
    let channel = message.channel_id;
    if !data
        .image_cooldowns
        .try_use(channel.get(), word, Instant::now())
    {
        return Ok(());
    }
    let Some((file_name, bytes)) = image_responses::image(&data.db, guild_id.get(), word).await?
    else {
        return Ok(());
    };
    let reply = serenity::CreateMessage::new()
        .add_file(serenity::CreateAttachment::bytes(bytes, file_name));
    channel.send_message(ctx, reply).await?;
    Ok(())
}

async fn award_xp(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: serenity::GuildId,
    message: &serenity::Message,
) -> Result<(), Error> {
    let config = xp::get_config(&data.db, guild_id.get()).await?;
    let amount = rand::rng().random_range(config.xp_min..=config.xp_max);
    let level_up = xp::award(
        &data.db,
        guild_id.get(),
        message.author.id.get(),
        amount,
        config.cooldown_secs,
        message.timestamp.unix_timestamp(),
    )
    .await?;

    if let Some(level) = level_up {
        let channel = config.level_up_channel_id.map_or(message.channel_id, |id| {
            serenity::ChannelId::new(id.cast_unsigned())
        });
        let notice = serenity::CreateMessage::new()
            .content(format!(
                "🎉 <@{}> reached level **{level}**!",
                message.author.id
            ))
            .allowed_mentions(
                serenity::CreateAllowedMentions::new().users(vec![message.author.id]),
            );
        channel.send_message(ctx, notice).await?;
    }
    Ok(())
}
