//! Commands that manage keyword images (need Manage Server).

use std::time::Duration;

use poise::{CreateReply, serenity_prelude as serenity};

use crate::{bot::Context, error::Error, services::image_responses as images};

async fn respond(ctx: Context<'_>, text: impl Into<String>) -> Result<(), Error> {
    let reply = CreateReply::default()
        .content(text)
        .ephemeral(true)
        .allowed_mentions(serenity::CreateAllowedMentions::new());
    ctx.send(reply).await?;
    Ok(())
}

/// Manage automatic image replies.
#[poise::command(
    slash_command,
    guild_only,
    subcommands("add", "remove", "list"),
    subcommand_required,
    default_member_permissions = "MANAGE_GUILD"
)]
pub async fn keyword(_: Context<'_>) -> Result<(), Error> {
    Ok(())
}

/// Add a keyword, or replace its image.
#[poise::command(slash_command, guild_only, required_permissions = "MANAGE_GUILD")]
async fn add(
    ctx: Context<'_>,
    #[description = "Word or phrase that triggers the image"] word: String,
    #[description = "PNG, JPG, GIF or WebP, up to 8 MB"] image: serenity::Attachment,
) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id().map(|g| g.get()) else {
        return Ok(());
    };
    ctx.defer_ephemeral().await?;

    let Some(word) = images::normalize(&word) else {
        return respond(ctx, "Keywords must be 1 to 50 characters.").await;
    };
    if image.size > images::MAX_IMAGE_BYTES {
        return respond(ctx, "That image is larger than 8 MB.").await;
    }
    let existing = images::keywords(&ctx.data().db, guild_id).await?;
    if existing.len() >= images::MAX_KEYWORDS && !existing.contains(&word) {
        return respond(ctx, "This server already has 50 keywords.").await;
    }

    let bytes = ctx
        .data()
        .http
        .get(&image.url)
        .timeout(Duration::from_secs(20))
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let Some(file_name) = images::image_file_name(&bytes) else {
        return respond(ctx, "That file isn't a PNG, JPG, GIF or WebP image.").await;
    };

    images::save(&ctx.data().db, guild_id, &word, file_name, &bytes).await?;
    respond(
        ctx,
        format!("Saved. I'll reply with that image to `{word}`."),
    )
    .await
}

/// Remove a keyword.
#[poise::command(slash_command, guild_only, required_permissions = "MANAGE_GUILD")]
async fn remove(
    ctx: Context<'_>,
    #[description = "Keyword to remove"] word: String,
) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    let word = word.trim().to_lowercase();
    let text = if images::remove(&ctx.data().db, guild_id.get(), &word).await? {
        "Removed."
    } else {
        "No such keyword."
    };
    respond(ctx, text).await
}

/// List this server's keywords.
#[poise::command(slash_command, guild_only, required_permissions = "MANAGE_GUILD")]
async fn list(ctx: Context<'_>) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    let words = images::keywords(&ctx.data().db, guild_id.get()).await?;
    let text = if words.is_empty() {
        "No keywords yet.".to_owned()
    } else {
        // 50 keywords of 50 characters could exceed Discord's message limit.
        words.join(", ").chars().take(1900).collect()
    };
    respond(ctx, text).await
}
