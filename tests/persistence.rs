//! Uses the public API with a real database file, across a simulated restart.

use Rinne_rust::{
    database,
    models::{
        moderation::{Action, Entry},
        server::XpConfig,
    },
    services::{image_responses, moderation, reactions, xp},
};

#[tokio::test]
async fn features_share_one_database_and_survive_a_restart() {
    let dir = std::env::temp_dir().join(format!("bot-restart-test-{}", std::process::id()));
    let url = format!("sqlite://{}", dir.join("bot.db").display());
    let config = XpConfig {
        xp_min: 100,
        xp_max: 100,
        cooldown_secs: 0,
        level_up_channel_id: Some(9),
    };

    let db = database::connect(&url).await.unwrap();
    xp::set_config(&db, 1, config).await.unwrap();
    moderation::set_log_channel(&db, 1, 5).await.unwrap();
    xp::award(&db, 1, 2, 100, 0, 1).await.unwrap();
    image_responses::save(&db, 1, "cat", "image.png", b"x")
        .await
        .unwrap();
    reactions::save(&db, 1, "gn", "😴").await.unwrap();
    let warning = Entry {
        guild_id: 1,
        moderator_id: 3,
        target_id: 2,
        action: Action::Warn,
        reason: "spam",
    };
    moderation::record(&db, &warning).await.unwrap();
    db.close().await;

    let db = database::connect(&url).await.unwrap();
    // The XP settings and the log channel share a row; neither may erase the other.
    assert_eq!(xp::get_config(&db, 1).await.unwrap(), config);
    assert_eq!(moderation::log_channel(&db, 1).await.unwrap(), Some(5));
    assert_eq!(xp::get_member(&db, 1, 2).await.unwrap().level, 1);
    assert_eq!(image_responses::keywords(&db, 1).await.unwrap(), ["cat"]);
    assert_eq!(reactions::all(&db, 1).await.unwrap().len(), 1);
    assert_eq!(moderation::warnings(&db, 1, 2).await.unwrap().0, 1);
    let users: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(users, 1);
    db.close().await;
    std::fs::remove_dir_all(dir).unwrap();
}
