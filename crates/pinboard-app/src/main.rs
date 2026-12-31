//! `pinboard`: server and command line in one program.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use pinboard_app::cli::{self, Client, Command};
use pinboard_core::Core;

#[derive(Parser)]
#[command(name = "pinboard", version, about = "Kanban-Board und Notizzettel auf einer Tafel")]
struct Args {
    #[command(subcommand)]
    command: Top,
}

#[derive(Subcommand)]
enum Top {
    /// Startet den Server
    Serve {
        #[arg(long, env = "PINBOARD_LISTEN", default_value = "127.0.0.1:8080")]
        listen: String,
        /// Ordner für Datenbank und Bilder
        #[arg(long, env = "PINBOARD_DATA", default_value = "data")]
        data: PathBuf,
        /// Öffentliche Adresse; mit https wird das Cookie nur verschlüsselt gesendet
        #[arg(long, env = "PINBOARD_PUBLIC_URL", default_value = "")]
        public_url: String,
    },
    /// Prüft, ob der Server antwortet (für Docker)
    Healthcheck {
        #[arg(long, env = "PINBOARD_LISTEN", default_value = "127.0.0.1:8080")]
        listen: String,
    },
    /// Setzt ein vergessenes Passwort neu, direkt auf dem Server. Liest das neue Passwort von der Standardeingabe
    ResetPassword {
        email: String,
        #[arg(long, env = "PINBOARD_DATA", default_value = "data")]
        data: PathBuf,
    },
    #[command(flatten)]
    Client(Command),
}

fn open(data: &std::path::Path) -> Result<Core, String> {
    std::fs::create_dir_all(data).map_err(|e| format!("Der Ordner {} lässt sich nicht anlegen: {e}", data.display()))?;
    Core::open(&data.join("pinboard.sqlite")).map_err(|e| format!("Die Datenbank in {} lässt sich nicht öffnen: {e}", data.display()))
}

fn logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_env("PINBOARD_LOG").unwrap_or_else(|_| "info".into());
    let log = tracing_subscriber::fmt().with_env_filter(filter);
    if std::env::var("PINBOARD_LOG_FORMAT").is_ok_and(|v| v == "json") { log.json().init() } else { log.init() }
}

async fn shutdown() {
    let term = async {
        #[cfg(unix)]
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            s.recv().await;
            return;
        }
        std::future::pending::<()>().await;
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        () = term => {}
    }
}

fn serve(listen: &str, data: &std::path::Path, public_url: &str) -> Result<(), String> {
    logging();
    let core = Arc::new(open(data)?);
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(listen).await.map_err(|e| format!("{listen} ist nicht frei: {e}"))?;
        tracing::info!(listen, version = env!("CARGO_PKG_VERSION"), "pinboard is running");
        if core.needs_setup().unwrap_or(false) {
            tracing::info!("not set up yet: open the address in the browser and create the first account");
        }
        axum::serve(listener, pinboard_app::router(core, public_url.starts_with("https://")))
            .with_graceful_shutdown(shutdown())
            .await
            .map_err(|e| e.to_string())
    })
}

fn run() -> Result<(), String> {
    match Args::parse().command {
        Top::Serve { listen, data, public_url } => serve(&listen, &data, &public_url),
        Top::Healthcheck { listen } => {
            let port = listen.rsplit(':').next().unwrap_or("8080");
            ureq::get(format!("http://127.0.0.1:{port}/healthz")).call().map(|_| ()).map_err(|e| e.to_string())
        }
        Top::ResetPassword { email, data } => {
            let mut password = String::new();
            std::io::stdin().read_line(&mut password).map_err(|e| e.to_string())?;
            open(&data)?.reset_password(&email, password.trim_end_matches(['\r', '\n'])).map_err(|e| e.text())?;
            println!("Das Passwort ist neu gesetzt.");
            Ok(())
        }
        Top::Client(command) => cli::run(&Client::from_env()?, command).map(|text| println!("{text}")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(text) => {
            eprintln!("Fehler: {text}");
            ExitCode::FAILURE
        }
    }
}
