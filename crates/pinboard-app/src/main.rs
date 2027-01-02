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

#[derive(Clone, Copy, clap::ValueEnum)]
enum Security {
    Starttls,
    Tls,
    None,
}

/// Mail, Zeitzone und Sicherungen
#[derive(clap::Args)]
struct HouseArgs {
    /// Mailserver für Benachrichtigungen. Leer: keine Mails
    #[arg(long, env = "PINBOARD_SMTP_HOST", default_value = "")]
    smtp_host: String,
    #[arg(long, env = "PINBOARD_SMTP_PORT", default_value_t = 587)]
    smtp_port: u16,
    /// starttls (meist Port 587), tls (meist Port 465) oder none
    #[arg(long, env = "PINBOARD_SMTP_SECURITY", value_enum, default_value = "starttls")]
    smtp_security: Security,
    #[arg(long, env = "PINBOARD_SMTP_USER", default_value = "")]
    smtp_user: String,
    #[arg(long, env = "PINBOARD_SMTP_PASSWORD", default_value = "", hide_env_values = true)]
    smtp_password: String,
    /// Absender, zum Beispiel Pinboard <pinboard@example.org>
    #[arg(long, env = "PINBOARD_SMTP_FROM", default_value = "")]
    smtp_from: String,
    /// Danach richtet sich, wann Morgen und wann Nacht ist
    #[arg(long, env = "PINBOARD_TIMEZONE", default_value = "Europe/Berlin")]
    timezone: String,
    /// Ordner für Sicherungen. Leer: sicherungen im Datenordner
    #[arg(long, env = "PINBOARD_BACKUP_DIR", default_value = "")]
    backup_dir: String,
    /// So viele Sicherungen bleiben, 0 schaltet die nächtliche aus
    #[arg(long, env = "PINBOARD_BACKUP_KEEP", default_value_t = 14)]
    backup_keep: usize,
}

impl HouseArgs {
    fn settings(self, data: &std::path::Path, public_url: &str) -> Result<pinboard_house::Settings, String> {
        let mail = if self.smtp_host.is_empty() {
            None
        } else if self.smtp_from.is_empty() {
            return Err("Zu PINBOARD_SMTP_HOST gehört PINBOARD_SMTP_FROM, die Adresse des Absenders.".into());
        } else {
            let security = match self.smtp_security {
                Security::Starttls => pinboard_house::Security::Starttls,
                Security::Tls => pinboard_house::Security::Tls,
                Security::None => pinboard_house::Security::None,
            };
            Some(pinboard_house::Mail { host: self.smtp_host, port: self.smtp_port, user: self.smtp_user, password: self.smtp_password, from: self.smtp_from, security })
        };
        Ok(pinboard_house::Settings {
            database: data.join("pinboard.sqlite"),
            backups: if self.backup_dir.is_empty() { data.join("sicherungen") } else { self.backup_dir.into() },
            keep: self.backup_keep,
            timezone: self.timezone,
            mail,
            public_url: public_url.to_owned(),
        })
    }
}

/// Postfach, aus dem Mails auf die Boards kommen
#[derive(clap::Args)]
struct InboxArgs {
    /// Rechner mit dem Postfach (IMAP). Leer: keine Mails ans Board
    #[arg(long, env = "PINBOARD_IMAP_HOST", default_value = "")]
    imap_host: String,
    #[arg(long, env = "PINBOARD_IMAP_PORT", default_value_t = 993)]
    imap_port: u16,
    /// tls (meist Port 993), starttls (meist Port 143) oder none
    #[arg(long, env = "PINBOARD_IMAP_SECURITY", value_enum, default_value = "tls")]
    imap_security: Security,
    #[arg(long, env = "PINBOARD_IMAP_USER", default_value = "")]
    imap_user: String,
    #[arg(long, env = "PINBOARD_IMAP_PASSWORD", default_value = "", hide_env_values = true)]
    imap_password: String,
    /// Ordner, in dem die Mails ankommen. Er wird geleert
    #[arg(long, env = "PINBOARD_IMAP_FOLDER", default_value = "INBOX")]
    imap_folder: String,
    /// Adresse des Postfachs: pinboard@example.org oder mit einer ganzen Domain *@board.example.org
    #[arg(long, env = "PINBOARD_MAIL_ADDRESS", default_value = "")]
    mail_address: String,
    /// Name, mit dem der eigene Mailserver seine Prüfungen in Authentication-Results schreibt
    #[arg(long, env = "PINBOARD_MAIL_AUTHSERV", default_value = "")]
    mail_authserv: String,
}

impl InboxArgs {
    fn mailbox(self) -> Result<Option<pinboard_inbox::Mailbox>, String> {
        if self.imap_host.is_empty() {
            return Ok(None);
        }
        if self.imap_user.is_empty() || self.mail_address.is_empty() {
            return Err("Zu PINBOARD_IMAP_HOST gehören PINBOARD_IMAP_USER, PINBOARD_IMAP_PASSWORD und PINBOARD_MAIL_ADDRESS.".into());
        }
        Ok(Some(pinboard_inbox::Mailbox {
            host: self.imap_host,
            port: self.imap_port,
            security: match self.imap_security {
                Security::Tls => pinboard_inbox::Security::Tls,
                Security::Starttls => pinboard_inbox::Security::Starttls,
                Security::None => pinboard_inbox::Security::None,
            },
            user: self.imap_user,
            password: self.imap_password,
            folder: if self.imap_folder.is_empty() { "INBOX".into() } else { self.imap_folder },
            address: pinboard_inbox::Mailbox::pattern(&self.mail_address)?,
            authserv: self.mail_authserv.trim().to_owned(),
        }))
    }
}

/// Was für alle auf diesem Server gilt
#[derive(clap::Args)]
struct PolicyArgs {
    /// Wer sich mit Passwort anmeldet, braucht einen zweiten Faktor
    #[arg(long, env = "PINBOARD_REQUIRE_SECOND_FACTOR", default_value = "false", action = clap::ArgAction::Set)]
    require_second_factor: bool,
    /// Rechner im eigenen Netz, an die Webhooks gehen dürfen, mit Komma getrennt
    #[arg(long, env = "PINBOARD_WEBHOOK_HOSTS", default_value = "")]
    webhook_hosts: String,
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
        #[command(flatten)]
        house: Box<HouseArgs>,
        #[command(flatten)]
        inbox: Box<InboxArgs>,
        #[command(flatten)]
        policy: PolicyArgs,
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
    /// Sichert die Datenbank sofort, direkt auf dem Server, auch im laufenden Betrieb
    Backup {
        #[arg(long, env = "PINBOARD_DATA", default_value = "data")]
        data: PathBuf,
        /// Zieldatei, sie darf noch nicht da sein
        file: PathBuf,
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

fn serve(listen: &str, data: &std::path::Path, public_url: &str, oidc: OidcArgs, house: HouseArgs, inbox: InboxArgs, policy: PolicyArgs) -> Result<(), String> {
    logging();
    let mailbox = inbox.mailbox()?;
    let house = house.settings(data, public_url)?;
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
    core.set_policy(pinboard_core::Policy {
        second_required: policy.require_second_factor,
        hook_hosts: policy.webhook_hosts.split(',').map(|h| h.trim().to_lowercase()).filter(|h| !h.is_empty()).collect(),
        timezone: house.timezone.clone(),
        public_url: public_url.to_owned(),
    });
    core.second_enforce().map_err(|e| e.to_string())?;
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(listen).await.map_err(|e| format!("{listen} ist nicht frei: {e}"))?;
        tracing::info!(listen, version = env!("CARGO_PKG_VERSION"), "pinboard is running");
        if core.needs_setup().unwrap_or(false) {
            tracing::info!("not set up yet: open the address in the browser and create the first account");
        }
        let hub = pinboard_web::live::Hub::default();
        let app = pinboard_app::router(core.clone(), public_url, oidc, hub.clone());
        let sync = pinboard_sync::start(core.clone()).map_err(|e| e.to_string())?;
        let ai = pinboard_ai::start(core.clone()).map_err(|e| e.to_string())?;
        let inbox = match mailbox {
            Some(set) => Some(pinboard_inbox::start(core.clone(), set)?),
            None => {
                core.mail_pattern(None).map_err(|e| e.to_string())?;
                None
            }
        };
        let house = pinboard_house::start(core, house)?;
        let end = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                shutdown().await;
                hub.close();
            })
            .await
            .map_err(|e| e.to_string());
        sync.stop();
        ai.stop();
        if let Some(inbox) = inbox {
            inbox.stop();
        }
        house.stop();
        end
    })
}

fn run() -> Result<(), String> {
    match Args::parse().command {
        Top::Serve { listen, data, public_url, oidc, house, inbox, policy } => serve(&listen, &data, &public_url, oidc, *house, *inbox, policy),
        Top::Backup { data, file } => {
            if file.exists() {
                return Err(format!("{} gibt es schon.", file.display()));
            }
            pinboard_core::post::copy_database(&data.join("pinboard.sqlite"), &file).map_err(|e| format!("Die Sicherung ist nicht gelungen: {e}"))?;
            println!("Gesichert in {}", file.display());
            Ok(())
        }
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
