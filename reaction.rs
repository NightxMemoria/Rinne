//! Commands that manage keyword reactions (need Manage Server).

use poise::{CreateReply, serenity_prelude as serenity};

use crate::{
    bot::Context,
    error::Error,
    services::{image_responses::normalize, reactions},
};

const MAX_REACTIONS: usize = 50;

async fn respond(ctx: Context<'_>, text: impl Into<String>) -> Result<(), Error> {
    let reply = CreateReply::default()
        .content(text)
        .ephemeral(true)
        .allowed_mentions(serenity::CreateAllowedMentions::new());
    ctx.send(reply).await?;
    Ok(())
}

/// Lists the bot's own emojis (Developer Portal, Emojis tab) while the user types.
async fn autocomplete_emoji(
    ctx: Context<'_>,
    partial: &str,
) -> serenity::CreateAutocompleteResponse {
    let emojis = match ctx.http().get_application_emojis().await {
        Ok(emojis) => emojis,
        Err(e) => {
            tracing::warn!("could not list application emojis: {e}");
            Vec::new()
        }
    };
    let partial = partial.to_lowercase();
    let choices = emojis
        .into_iter()
        .filter(|e| e.name.to_lowercase().contains(&partial))
        .take(25) // Discord's limit
        .map(|e| serenity::AutocompleteChoice::new(e.name.clone(), e.to_string()))
        .collect();
    serenity::CreateAutocompleteResponse::new().set_choices(choices)
}

/// Manage automatic emoji reactions.
#[poise::command(
    slash_command,
    guild_only,
    subcommands("add", "remove", "list"),
    subcommand_required,
    default_member_permissions = "MANAGE_GUILD"
)]
pub async fn reaction(_: Context<'_>) -> Result<(), Error> {
    Ok(())
}

/// React to a word with an emoji, or change its emoji.
#[poise::command(slash_command, guild_only, required_permissions = "MANAGE_GUILD")]
async fn add(
    ctx: Context<'_>,
    #[description = "Word or phrase that triggers the reaction"] word: String,
    #[description = "Pick a bot emoji, or enter a standard one"]
    #[autocomplete = "autocomplete_emoji"]
    emoji: String,
) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id().map(|g| g.get()) else {
        return Ok(());
    };
    let Some(word) = normalize(&word) else {
        return respond(ctx, "Keywords must be 1 to 50 characters.").await;
    };
    let emoji = emoji.trim();
    if !reactions::is_valid_emoji(emoji) {
        return respond(ctx, "Use a standard emoji or the full `<:name:id>` form.").await;
    }
    let existing = reactions::all(&ctx.data().db, guild_id).await?;
    if existing.len() >= MAX_REACTIONS && !existing.iter().any(|(k, _)| *k == word) {
        return respond(ctx, "This server already has 50 reactions.").await;
    }
    reactions::save(&ctx.data().db, guild_id, &word, emoji).await?;
    respond(ctx, format!("Saved. I'll react to `{word}` with {emoji}")).await
}

/// Remove a reaction keyword.
#[poise::command(slash_command, guild_only, required_permissions = "MANAGE_GUILD")]
async fn remove(
    ctx: Context<'_>,
    #[description = "Keyword to remove"] word: String,
) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    let word = word.trim().to_lowercase();
    let text = if reactions::remove(&ctx.data().db, guild_id.get(), &word).await? {
        "Removed."
    } else {
        "No such keyword."
    };
    respond(ctx, text).await
}

/// List this server's reaction keywords.
#[poise::command(slash_command, guild_only, required_permissions = "MANAGE_GUILD")]
async fn list(ctx: Context<'_>) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    let lines: Vec<String> = reactions::all(&ctx.data().db, guild_id.get())
        .await?
        .into_iter()
        .map(|(word, emoji)| format!("{emoji} {word}"))
        .collect();
    let mut text = String::new();
    // Keep whole lines only, within Discord's message limit.
    for line in &lines {
        if text.len() + line.len() > 1900 {
            text.push('…');
            break;
        }
        text.push_str(line);
        text.push('\n');
    }
    if text.is_empty() {
        text = "No reactions yet.".to_owned();
    }
    respond(ctx, text).await
}
