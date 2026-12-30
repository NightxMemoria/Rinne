//! Basic commands.

use crate::{bot::Context, error::Error};

/// Check that the bot is responding.
#[poise::command(slash_command)]
pub async fn ping(ctx: Context<'_>) -> Result<(), Error> {
    ctx.say("Pong!").await?;
    Ok(())
}
