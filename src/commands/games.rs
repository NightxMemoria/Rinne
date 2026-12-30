//! Entertainment commands.

use poise::CreateReply;

use crate::{
    bot::Context,
    error::Error,
    services::games::{self, Coin},
    utils::embeds,
};

async fn reply_invalid(ctx: Context<'_>, message: String) -> Result<(), Error> {
    ctx.send(CreateReply::default().content(message).ephemeral(true))
        .await?;
    Ok(())
}

/// Flip a coin.
#[poise::command(slash_command)]
pub async fn coinflip(ctx: Context<'_>) -> Result<(), Error> {
    let side = match games::flip(&mut rand::rng()) {
        Coin::Heads => "Heads",
        Coin::Tails => "Tails",
    };
    let embed = embeds::base("Coin flip").description(format!("**{side}**"));
    ctx.send(CreateReply::default().embed(embed)).await?;
    Ok(())
}

/// Roll some dice.
#[poise::command(slash_command)]
pub async fn roll(
    ctx: Context<'_>,
    #[description = "Number of dice (default 1)"]
    #[min = 1]
    #[max = 25]
    count: Option<u32>,
    #[description = "Sides per die (default 6)"]
    #[min = 2]
    #[max = 1000]
    sides: Option<u32>,
) -> Result<(), Error> {
    let (count, sides) = (count.unwrap_or(1), sides.unwrap_or(6));
    // The random generator must not be held across an await.
    let result = games::roll(&mut rand::rng(), count, sides);
    let rolls = match result {
        Ok(rolls) => rolls,
        Err(e) => return reply_invalid(ctx, e.to_string()).await,
    };

    let total: u32 = rolls.iter().sum();
    let list: Vec<String> = rolls.iter().map(u32::to_string).collect();
    let embed = embeds::base(&format!("Rolled {count}d{sides}"))
        .field("Results", list.join(", "), false)
        .field("Total", total.to_string(), false);
    ctx.send(CreateReply::default().embed(embed)).await?;
    Ok(())
}

/// Pick one option from a list.
#[poise::command(slash_command)]
pub async fn pick(
    ctx: Context<'_>,
    #[description = "Choices separated by commas, e.g. pizza, ramen, tacos"] options: String,
) -> Result<(), Error> {
    let result = games::pick(&mut rand::rng(), &options);
    let choice = match result {
        Ok(choice) => choice,
        Err(e) => return reply_invalid(ctx, e.to_string()).await,
    };
    let embed = embeds::base("I pick…").description(choice);
    ctx.send(CreateReply::default().embed(embed)).await?;
    Ok(())
}
