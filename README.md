# Rinne_rust

A multifunctional Discord bot written in Rust with Poise, Serenity, SQLx and SQLite.

## Commands

| Command | What it does | Permission needed |
|---|---|---|
| `/ping` | Checks that the bot responds | none |
| `/coinflip`, `/roll`, `/pick` | Mini-games | none |
| `/profile` | Profile card with level and XP | none |
| `/avatar` | Full-size avatar | none |
| `/leaderboard` | Top 10 by XP | none |
| `/xpconfig` | XP range, cooldown, level-up channel | Manage Server |
| `/keyword add`, `remove`, `list` | Image replies to keywords | Manage Server |
| `/reaction add`, `remove`, `list` | Emoji reactions to keywords | Manage Server |
| `/modlog` | Sets the moderation log channel | Manage Server |
| `/kick` | Kicks a member | Kick Members |
| `/ban`, `/unban` | Bans or unbans | Ban Members |
| `/timeout`, `/untimeout` | Mutes or unmutes | Moderate Members |
| `/warn`, `/warnings` | Warns, shows warnings | Moderate Members |
| `/purge` | Deletes recent messages | Manage Messages |

Members also earn XP by chatting, at most once per cooldown (default 60 s).

## Requirements

- Rust 1.94 or newer ([rustup](https://rustup.rs))
- A C compiler (on Windows, Visual Studio C++ Build Tools)
- Your own Discord bot token

## Setup

1. Create an application in the
   [Developer Portal](https://discord.com/developers/applications).
2. On the **Bot** page, copy the token and enable **Message Content Intent**.
3. Invite the bot with the `bot` and `applications.commands` scopes and these
   permissions: View Channels, Send Messages, Send Messages in Threads,
   Embed Links, Attach Files, Add Reactions, Read Message History,
   Manage Messages, Kick Members, Ban Members, Moderate Members.
4. For moderation, place the bot's role above the members it should manage.
5. Copy `.env.example` to `.env` and fill it in.

| Variable | Required | Purpose |
|---|---|---|
| `DISCORD_TOKEN` | yes | Bot token. Keep it secret. |
| `DEV_GUILD_ID` | no | Server ID. Commands register there instantly. |
| `DATABASE_URL` | no | Default `sqlite://data/bot.db` |
| `RUST_LOG` | no | Log filter, default `info` |

## Run

```bash
cargo run
```

Wait for `online, commands registered`. Press Ctrl+C to stop.

## Deploy on a Windows PC

Double-click `run-bot.bat`. It builds an optimized version and starts it.
Keep the window open. Run only one copy of the bot at a time.

To start it when you log in, press Win+R, enter `shell:startup`, and put a
**shortcut** to `run-bot.bat` in that folder (not a copy of the file).

The bot is online only while the PC is on, awake, connected and running it.

**Updating:** stop the bot, update the files, then run `run-bot.bat` again.

**Backup:** stop the bot, then copy the whole `data` folder somewhere safe.
To restore, stop the bot and put that folder back.

## Tests

```bash
cargo test
```

The tests cover game logic, XP and cooldowns, keyword matching, permission
rules, image rendering and the database. They do not connect to Discord.

## Project layout

```text
src/
  main.rs, bot.rs   startup and Discord connection
  config.rs         environment variables
  error.rs          error type
  commands/         slash commands
  events/           message handling
  services/         XP, games, images, reactions, moderation, profile card
  database/         SQLite connection and migrations
  models/           data types
  utils/            embeds and role hierarchy rules
assets/fonts/       fonts for the profile card, with their license
tests/              restart and persistence test
```

## Troubleshooting

- `Missing("DISCORD_TOKEN")`: `.env` is missing or in the wrong folder.
- `Could not read .env`: every line must be `KEY=value`.
- Disallowed intents: enable Message Content Intent.
- No slash commands: check `DEV_GUILD_ID` and the invite scopes, then reload
  Discord with Ctrl+R.
- Moderation refused: check the bot's permissions and role position.

## Members
- Markee Mandalaza