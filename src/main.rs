use Rinne_rust::{bot, config::Config, error::Error};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Error> {
    // A missing .env is fine. A broken one is reported without printing its
    // contents, because the bad line could hold the token.
    if let Err(e) = dotenvy::dotenv()
        && !e.not_found()
    {
        eprintln!("Could not read .env: check that every line is KEY=value");
        std::process::exit(1);
    }

    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let config = Config::from_env()?;
    bot::run(config).await
}
