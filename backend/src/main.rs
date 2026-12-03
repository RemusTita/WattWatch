//! WattWatch command line: `serve` runs the backend, `create-user` adds an
//! account (development fallback), `gen-fixtures` writes the fake data.

use std::io::{BufRead, Write};
use std::net::SocketAddr;
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

use std::time::Duration;

use wattwatch::acquisition::Acquisition;
use wattwatch::auth::{Role, password};
use wattwatch::config::Config;
use wattwatch::source;
use wattwatch::state::AppState;
use wattwatch::storage;

#[derive(Parser)]
#[command(
    name = "wattwatch",
    version,
    about = "WattWatch home energy monitor backend"
)]
struct Cli {
    /// Path to the configuration file.
    #[arg(long, short, default_value = "config.toml", global = true)]
    config: PathBuf,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the HTTP and WebSocket server (default).
    Serve,
    /// Create an account directly in the database (development fallback; the
    /// normal way is a setup or invite code). Reads the password from the
    /// WATTWATCH_PASSWORD environment variable or asks for it.
    CreateUser {
        #[arg(long)]
        username: String,
        #[arg(long, value_parser = ["admin", "viewer"], default_value = "viewer")]
        role: String,
        /// Do nothing (and succeed) when the username is already taken, so
        /// start-up scripts such as the Docker entrypoint can run it every time.
        #[arg(long)]
        skip_existing: bool,
    },
    /// Fill the past N days with demo history from the typical-day fixture
    /// (existing readings are kept) and rebuild the rollups.
    SeedHistory {
        /// Number of days before today (default: one month).
        #[arg(long, conflicts_with = "months")]
        days: Option<u32>,
        /// Number of calendar months before today, 1 to 12.
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..=12))]
        months: Option<u32>,
    },
    /// Write the fake-data scenarios to the fixtures folder (seeded, reproducible).
    GenFixtures {
        /// Output folder.
        #[arg(long, default_value = "../fixtures")]
        out: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("wattwatch=info,tower_http=info")),
        )
        .init();

    let cli = Cli::parse();
    let config = Config::load(&cli.config)?;

    match cli.command.unwrap_or(Command::Serve) {
        Command::Serve => serve(config).await,
        Command::CreateUser {
            username,
            role,
            skip_existing,
        } => create_user(&config, &username, &role, skip_existing).await,
        Command::SeedHistory { days, months } => {
            let days = seed_days(days, months, chrono::Utc::now());
            let db = storage::connect(&config.database.path).await?;
            let fixture = wattwatch::fixtures::load(&config.source.fixtures_dir, "typical-day")?;
            // Costs use the cached or manual tariff; seeding never needs the network.
            let tariff = wattwatch::tariff::TariffService::load(
                db.clone(),
                wattwatch::external::octopus::OctopusClient::new(
                    wattwatch::external::http_client(Duration::from_secs(5)),
                    config.tariff.octopus_base_url.clone(),
                ),
                wattwatch::tariff::TariffSettings::from_config(&config.tariff),
            )
            .await;
            let n = wattwatch::seed::seed_history(
                &db,
                &fixture,
                days,
                chrono::Utc::now(),
                &tariff.active(),
            )
            .await?;
            println!("inserted {n} readings covering {days} days plus today");
            Ok(())
        }
        Command::GenFixtures { out } => {
            for path in wattwatch::fixtures::write_all(&out)? {
                println!("wrote {}", path.display());
            }
            Ok(())
        }
    }
}

/// Days of demo history to seed: `--days`, or `--months` counted on the
/// calendar (one month back from 15 March is 15 February, 28 days), or one month.
fn seed_days(days: Option<u32>, months: Option<u32>, now: chrono::DateTime<chrono::Utc>) -> u32 {
    if let Some(d) = days {
        return d.min(400);
    }
    let today = wattwatch::energy::london_date(now);
    let back = today
        .checked_sub_months(chrono::Months::new(months.unwrap_or(1)))
        .unwrap_or(today);
    (today - back).num_days().clamp(1, 400) as u32
}

async fn serve(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let bind = config.server.bind.clone();
    let db = storage::connect(&config.database.path).await?;
    tracing::info!(path = %config.database.path.display(), "database ready");
    if let Some(code) = wattwatch::auth::ensure_setup_code(&db).await? {
        // Printed once, straight to the console and not through the log, so it
        // does not end up in log files. Only its hash is stored.
        println!();
        println!("  No accounts yet. Create the admin account in the app with this setup code:");
        println!();
        println!("      {code}");
        println!();
        println!("  It works once. Restarting the server replaces it.");
        println!();
    }
    let acquisition = start_acquisition(&config)?;
    let state = AppState::new(config, acquisition, db).await;
    state.spawn_maintenance();
    let app = wattwatch::api::router(state);

    let listener = tokio::net::TcpListener::bind(&bind).await?;
    tracing::info!("listening on http://{bind}");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    Ok(())
}

async fn create_user(
    config: &Config,
    username: &str,
    role: &str,
    skip_existing: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let username = username.trim();
    // Same rule as the Register screen; sign-in refuses longer names.
    wattwatch::api::auth::validate_username(username)?;
    let db = storage::connect(&config.database.path).await?;
    if skip_existing
        && storage::users::find_by_username(&db, username)
            .await?
            .is_some()
    {
        println!("user {username} already exists, skipped");
        return Ok(());
    }
    let role = if role == "admin" {
        Role::Admin
    } else {
        Role::Viewer
    };
    let pw = match std::env::var("WATTWATCH_PASSWORD") {
        Ok(pw) => pw,
        Err(_) => {
            print!("Password for {username}: ");
            std::io::stdout().flush()?;
            let mut line = String::new();
            std::io::stdin().lock().read_line(&mut line)?;
            line.trim_end_matches(['\r', '\n']).to_owned()
        }
    };
    password::validate(&pw)?;
    let hash = password::hash(&pw).map_err(|e| e.to_string())?;
    let id = storage::users::create(&db, username, &hash, role).await?;
    println!("created user {username} (id {id})");
    // A setup code printed by an earlier `serve` is no longer needed.
    if storage::invites::delete_setup_codes(&db).await? > 0 {
        println!("removed the unused setup code");
    }
    Ok(())
}

fn start_acquisition(config: &Config) -> Result<Acquisition, Box<dyn std::error::Error>> {
    let src = &config.source;
    let tick = Duration::from_millis(src.tick_ms.max(100));
    let factory = source::json_factory(src.fixtures_dir.clone(), src.speed);
    let initial: Box<dyn source::DataSource> = match src.kind.as_str() {
        "json" => factory(&src.scenario)?,
        #[cfg(feature = "hw")]
        "pi" => Box::new(source::pi::PiSource),
        other => return Err(format!("unsupported source kind {other:?}").into()),
    };
    tracing::info!(kind = %src.kind, scenario = %src.scenario, "data source ready");
    Ok(Acquisition::spawn(initial, tick, factory))
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down");
}

#[cfg(test)]
mod tests {
    use super::seed_days;
    use chrono::TimeZone;

    #[test]
    fn seed_length_from_days_or_calendar_months() {
        let now = chrono::Utc.with_ymd_and_hms(2026, 3, 15, 12, 0, 0).unwrap();
        assert_eq!(seed_days(Some(7), None, now), 7);
        assert_eq!(
            seed_days(None, Some(1), now),
            28,
            "15 March back to 15 February"
        );
        assert_eq!(seed_days(None, None, now), 28, "one month by default");
        assert_eq!(seed_days(None, Some(12), now), 365);
        assert_eq!(seed_days(Some(5000), None, now), 400);
    }
}
