//! Gateway event handlers.

pub mod message;

use poise::serenity_prelude as serenity;

use crate::{bot::Data, error::Error};

pub async fn handle(
    framework: poise::FrameworkContext<'_, Data, Error>,
    event: &serenity::FullEvent,
) -> Result<(), Error> {
    if let serenity::FullEvent::Message { new_message } = event {
        message::handle(framework.serenity_context, framework.user_data, new_message).await?;
    }
    Ok(())
}
