//! `pinboard`: server and command line in one program.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use pinboard_app::cli::{self, Client, Command};
use pinboard_core::Core;
use pinboard_web::oidc::{Oidc, Settings};

#[derive(Parser)]
#[command(name = "pinboard", version, about = "Kanban-Board und Notizzettel auf einer Tafel")]
struct Args {
    #[command(subcommand)]
    command: Top,
}

/// Optionale Anmeldung über Keycloak oder einen anderen Dienst mit OpenID Connect
#[derive(clap::Args)]
struct OidcArgs {
    /// Adresse des Realms, zum Beispiel https://id.example.org/realms/verein. Leer: aus
    #[arg(long, env = "PINBOARD_OIDC_ISSUER", default_value = "")]
    oidc_issuer: String,
    #[arg(long, env = "PINBOARD_OIDC_CLIENT_ID", default_value = "")]
    oidc_client_id: String,
    #[arg(long, env = "PINBOARD_OIDC_CLIENT_SECRET", default_value = "", hide_env_values = true)]
    oidc_client_secret: String,
    /// Name auf dem Knopf
    #[arg(long, env = "PINBOARD_OIDC_NAME", default_value = "Keycloak")]
    oidc_name: String,
    /// Nur wer diese Rolle hat, darf sich anmelden. Leer: alle
    #[arg(long, env = "PINBOARD_OIDC_ROLE", default_value = "")]
    oidc_role: String,
    /// Wer diese Rolle hat, gehört zur Verwaltung
    #[arg(long, env = "PINBOARD_OIDC_ADMIN_ROLE", default_value = "")]
    oidc_admin_role: String,
    /// Angabe im Token, in der die Gruppen einer Person stehen
    #[arg(long, env = "PINBOARD_OIDC_GROUPS", default_value = "groups")]
    oidc_groups: String,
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
        #[command(flatten)]
        oidc: OidcArgs,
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

fn serve(listen: &str, data: &std::path::Path, public_url: &str, oidc: OidcArgs) -> Result<(), String> {
    logging();
    let oidc = if oidc.oidc_issuer.is_empty() {
        None
    } else {
        Some(Arc::new(Oidc::new(Settings {
            issuer: oidc.oidc_issuer,
            client_id: oidc.oidc_client_id,
            client_secret: oidc.oidc_client_secret,
            name: oidc.oidc_name,
            role: oidc.oidc_role,
            admin_role: oidc.oidc_admin_role,
            groups_claim: if oidc.oidc_groups.is_empty() { "groups".into() } else { oidc.oidc_groups },
            public_url: public_url.to_owned(),
        })?))
    };
    let core = Arc::new(open(data)?);
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(listen).await.map_err(|e| format!("{listen} ist nicht frei: {e}"))?;
        tracing::info!(listen, version = env!("CARGO_PKG_VERSION"), "pinboard is running");
        if core.needs_setup().unwrap_or(false) {
            tracing::info!("not set up yet: open the address in the browser and create the first account");
        }
        let hub = pinboard_web::live::Hub::default();
        let app = pinboard_app::router(core.clone(), public_url.starts_with("https://"), oidc, hub.clone());
        let sync = pinboard_sync::start(core).map_err(|e| e.to_string())?;
        let end = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                shutdown().await;
                hub.close();
            })
            .await
            .map_err(|e| e.to_string());
        sync.stop();
        end
    })
}

fn run() -> Result<(), String> {
    match Args::parse().command {
        Top::Serve { listen, data, public_url, oidc } => serve(&listen, &data, &public_url, oidc),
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
