//! Builds the Poise framework and connects to Discord.

use poise::serenity_prelude as serenity;

use sqlx::SqlitePool;

use crate::services::image_responses::Cooldowns;

use crate::{commands, config::Config, database, error::Error, events};

/// State shared by all commands.
pub struct Data {
    pub db: SqlitePool,
    pub http: reqwest::Client,
    pub image_cooldowns: Cooldowns,
}

pub type Context<'a> = poise::Context<'a, Data, Error>;

pub async fn run(config: Config) -> Result<(), Error> {
    let dev_guild_id = config.dev_guild_id;
    let db = database::connect(&config.database_url).await?;
    let pool = db.clone();
    tracing::info!("database ready");

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: vec![
                commands::general::ping(),
                commands::games::coinflip(),
                commands::games::roll(),
                commands::games::pick(),
                commands::profile::profile(),
                commands::profile::avatar(),
                commands::leveling::leaderboard(),
                commands::leveling::xpconfig(),
                commands::keyword::keyword(),
                commands::reaction::reaction(),
                commands::moderation::kick(),
                commands::moderation::ban(),
                commands::moderation::unban(),
                commands::moderation::timeout(),
                commands::moderation::untimeout(),
                commands::moderation::purge(),
                commands::moderation::warn(),
                commands::moderation::warnings(),
                commands::moderation::modlog(),
            ],
            event_handler: |framework, event| Box::pin(events::handle(framework, event)),
            on_error: |error| Box::pin(on_error(error)),
            ..Default::default()
        })
        .setup(move |ctx, ready, framework| {
            Box::pin(async move {
                let commands = &framework.options().commands;
                match dev_guild_id {
                    Some(id) => {
                        let guild = serenity::GuildId::new(id);
                        poise::builtins::register_in_guild(ctx, commands, guild).await?;
                    }
                    None => poise::builtins::register_globally(ctx, commands).await?,
                }
                tracing::info!(bot = %ready.user.name, "online, commands registered");
                Ok(Data {
                    db,
                    http: reqwest::Client::new(),
                    image_cooldowns: Cooldowns::default(),
                })
            })
        })
        .build();

    // Message Content is privileged: it must also be enabled in the Developer Portal.
    let intents =
        serenity::GatewayIntents::non_privileged() | serenity::GatewayIntents::MESSAGE_CONTENT;
    let mut client = serenity::ClientBuilder::new(&config.discord_token, intents)
        .framework(framework)
        .await?;

    let shards = client.shard_manager.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            shards.shutdown_all().await;
        }
    });

    let result = client.start().await;
    // Flush and close the database, whether we stopped normally or on an error.
    pool.close().await;
    result?;
    Ok(())
}

/// Logs command failures without showing internal details in Discord.
async fn on_error(error: poise::FrameworkError<'_, Data, Error>) {
    let result = match error {
        poise::FrameworkError::Command { error, ctx, .. } => {
            tracing::error!(command = %ctx.command().name, "command failed: {error}");
            let reply = poise::CreateReply::default()
                .content(error.user_message())
                .ephemeral(true);
            ctx.send(reply).await.map(drop)
        }
        other => poise::builtins::on_error(other).await,
    };
    if let Err(e) = result {
        tracing::error!("could not report an error: {e}");
    }
}
