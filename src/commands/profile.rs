//! Profile and avatar commands.

use std::time::Duration;

use poise::{CreateReply, serenity_prelude as serenity};

use crate::{
    bot::Context,
    error::Error,
    services::{profile_card, xp},
    utils::embeds,
};

/// Show your profile or another member's.
#[poise::command(slash_command, guild_only)]
pub async fn profile(
    ctx: Context<'_>,
    #[description = "Member to look up (default: you)"] user: Option<serenity::User>,
) -> Result<(), Error> {
    // guild_only guarantees this is present.
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    // Downloading and drawing can exceed Discord's 3 second reply window.
    ctx.defer().await?;

    let user = user.as_ref().unwrap_or_else(|| ctx.author());
    let progress = xp::get_member(&ctx.data().db, guild_id.get(), user.id.get()).await?;
    let avatar = ctx
        .data()
        .http
        .get(user.static_face())
        .timeout(Duration::from_secs(10))
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    let card = profile_card::Card {
        display_name: user.display_name().to_owned(),
        username: user.name.clone(),
        user_id: user.id.get(),
        level: progress.level,
        xp: progress.xp,
    };
    let png = tokio::task::spawn_blocking(move || profile_card::render(&card, &avatar)).await??;

    let embed = embeds::base("Profile").attachment("profile.png");
    ctx.send(
        CreateReply::default()
            .embed(embed)
            .attachment(serenity::CreateAttachment::bytes(png, "profile.png")),
    )
    .await?;
    Ok(())
}

/// Show a user's avatar in full size.
#[poise::command(slash_command)]
pub async fn avatar(
    ctx: Context<'_>,
    #[description = "Whose avatar (default: you)"] user: Option<serenity::User>,
) -> Result<(), Error> {
    let user = user.as_ref().unwrap_or_else(|| ctx.author());
    let url = match &user.avatar {
        Some(hash) => custom_avatar_url(user.id.get(), &hash.to_string(), hash.is_animated()),
        None => user.default_avatar_url(),
    };

    let embed = embeds::base(&user.name).image(&url);
    let button = serenity::CreateButton::new_link(url).label("Open original");
    ctx.send(
        CreateReply::default()
            .embed(embed)
            .components(vec![serenity::CreateActionRow::Buttons(vec![button])]),
    )
    .await?;
    Ok(())
}

/// Largest size the CDN accepts. Animated avatars stay animated.
fn custom_avatar_url(user_id: u64, hash: &str, animated: bool) -> String {
    let extension = if animated { "gif" } else { "png" };
    format!("https://cdn.discordapp.com/avatars/{user_id}/{hash}.{extension}?size=4096")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_url_matches_the_avatar_type() {
        assert_eq!(
            custom_avatar_url(1, "abc", false),
            "https://cdn.discordapp.com/avatars/1/abc.png?size=4096"
        );
        assert!(custom_avatar_url(1, "a_abc", true).ends_with("a_abc.gif?size=4096"));
    }
}
