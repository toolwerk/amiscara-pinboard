//! Command line: a client of the API, with short commands for everyday use
//! and `call` for every operation there is.

use std::path::PathBuf;

use base64::Engine as _;
use clap::{Subcommand, ValueEnum};
use pinboard_core::ops::OPS;
use serde_json::{Value, json};

pub struct Client {
    url: String,
    token: String,
}

impl Client {
    pub fn new(url: &str, token: &str) -> Self {
        Self { url: url.trim_end_matches('/').to_owned(), token: token.to_owned() }
    }

    pub fn from_env() -> Result<Self, String> {
        let token = std::env::var("PINBOARD_TOKEN").map_err(|_| {
            "PINBOARD_TOKEN fehlt. Ein Token gibt es in der Web-Oberfläche unter Einstellungen, Mein Zugang.".to_owned()
        })?;
        Ok(Self::new(&std::env::var("PINBOARD_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".into()), &token))
    }

    pub fn call(&self, op: &str, args: &Value) -> Result<Value, String> {
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut response = agent
            .post(format!("{}/api/v1/{op}", self.url))
            .header("authorization", format!("Bearer {}", self.token))
            .header("x-pinboard-client", "cli")
            .send_json(args)
            .map_err(|e| format!("{} antwortet nicht: {e}", self.url))?;
        let ok = response.status().is_success();
        let body: Value = response.body_mut().read_json().map_err(|_| format!("{} antwortet nicht wie ein Pinboard.", self.url))?;
        if ok { Ok(body) } else { Err(body["error"]["message"].as_str().unwrap_or("Unbekannter Fehler").to_owned()) }
    }

    fn agent() -> ureq::Agent {
        ureq::Agent::config_builder().http_status_as_error(false).build().into()
    }

    fn attach(&self, note: i64, name: &str, bytes: &[u8]) -> Result<Value, String> {
        let silent = || format!("{} antwortet nicht wie ein Pinboard.", self.url);
        let mut response = Self::agent().post(format!("{}/anhaenge/{note}", self.url)).query("name", name)
            .header("authorization", format!("Bearer {}", self.token)).header("x-pinboard-client", "cli").header("content-type", "application/octet-stream")
            .send(bytes).map_err(|e| format!("{} antwortet nicht: {e}", self.url))?;
        let ok = response.status().is_success();
        let body: Value = response.body_mut().read_json().map_err(|_| silent())?;
        if ok { Ok(body) } else { Err(s(&body["error"]["message"]).to_owned()) }
    }

    fn import(&self, file: &std::path::Path, parent: Option<&str>) -> Result<Value, String> {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let offset = jiff::Zoned::now().offset().seconds() / 60;
        let mut response = Self::agent().post(format!("{}/import", self.url)).query("utc_offset", offset.to_string()).query("parent", parent.unwrap_or_default())
            .header("authorization", format!("Bearer {}", self.token)).header("x-pinboard-client", "cli").header("content-type", "application/octet-stream")
            .send(&bytes[..]).map_err(|e| format!("{} antwortet nicht: {e}", self.url))?;
        let ok = response.status().is_success();
        let body: Value = response.body_mut().read_json().map_err(|_| format!("{} antwortet nicht wie ein Pinboard.", self.url))?;
        if ok { Ok(body) } else { Err(s(&body["error"]["message"]).to_owned()) }
    }

    fn download(&self, id: &str) -> Result<Vec<u8>, String> {
        let mut response = Self::agent().get(format!("{}/anhaenge/{id}", self.url)).header("authorization", format!("Bearer {}", self.token))
            .call().map_err(|e| format!("{} antwortet nicht: {e}", self.url))?;
        if !response.status().is_success() {
            return Err("Diese Datei gibt es nicht.".into());
        }
        response.body_mut().with_config().limit(64 * 1024 * 1024).read_to_vec().map_err(|e| e.to_string())
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Arrangement {
    Mixed,
    Columns,
    Free,
}

impl Arrangement {
    fn as_str(self) -> &'static str {
        match self {
            Self::Mixed => "mixed",
            Self::Columns => "columns",
            Self::Free => "free",
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Right {
    Read,
    /// ansehen, abstimmen und Kommentare schreiben
    Comment,
    Edit,
    Manage,
}

#[derive(Subcommand)]
pub enum Arrow {
    /// Listet die Pfeile eines Boards
    List { board: String },
    /// Zeichnet einen Pfeil von einem Zettel zu einem anderen
    Add {
        from: i64,
        to: i64,
        #[arg(long)]
        label: Option<String>,
    },
    /// Ändert Beschriftung oder Richtung, id aus `arrow list`
    Edit {
        id: String,
        /// Leer: ohne Beschriftung
        #[arg(long)]
        label: Option<String>,
        /// Dreht die Richtung um
        #[arg(long)]
        flip: bool,
    },
    /// Löscht einen Pfeil
    Delete { id: String },
}

#[derive(Subcommand)]
pub enum Area {
    /// Listet die Bereiche eines Boards
    List { board: String },
    /// Legt einen Bereich auf die freie Tafel
    Add {
        board: String,
        title: String,
        #[arg(long, allow_hyphen_values = true)]
        x: f64,
        #[arg(long, allow_hyphen_values = true)]
        y: f64,
        #[arg(long, default_value_t = 560.0)]
        width: f64,
        #[arg(long, default_value_t = 360.0)]
        height: f64,
        #[arg(long)]
        color: Option<String>,
    },
    /// Ändert einen Bereich, id aus `area list`
    Edit {
        id: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        color: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        x: Option<f64>,
        #[arg(long, allow_hyphen_values = true)]
        y: Option<f64>,
        #[arg(long)]
        width: Option<f64>,
        #[arg(long)]
        height: Option<f64>,
        /// Lässt beim Verschieben liegen, was darin ist
        #[arg(long)]
        alone: bool,
    },
    /// Löscht einen Bereich, sein Inhalt bleibt
    Delete { id: String },
}

#[derive(Subcommand)]
pub enum File {
    /// Hängt eine Datei an einen Zettel
    Add { note: i64, file: PathBuf },
    /// Lädt eine Datei herunter, id aus `note`
    Get { id: String, to: PathBuf },
    /// Gibt eine Textdatei aus, id aus `note`
    Read { id: String },
    /// Löscht eine Datei, id aus `note`
    Delete { id: String },
}

#[derive(Subcommand)]
pub enum Field {
    /// Listet die eigenen Felder eines Boards mit ihren Summen
    List { board: String },
    /// Gibt dem Board ein Feld
    Add {
        board: String,
        name: String,
        /// number, text oder choice
        #[arg(long, default_value = "number")]
        kind: String,
        /// Einheit einer Zahl, zum Beispiel €
        #[arg(long)]
        unit: Option<String>,
        /// Möglichkeiten bei choice, mit Komma getrennt
        #[arg(long, value_delimiter = ',')]
        options: Vec<String>,
    },
    /// Ändert ein Feld, id aus `field list`
    Edit {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        unit: Option<String>,
        #[arg(long, value_delimiter = ',')]
        options: Option<Vec<String>>,
        /// Id des Feldes, vor dem es stehen soll, leer: ans Ende
        #[arg(long)]
        before: Option<String>,
    },
    /// Löscht ein Feld
    Delete { id: String },
    /// Füllt Felder eines Zettels aus: Betrag=380 Ort=Halle. Ohne Wert wird es geleert
    Set {
        note: i64,
        #[arg(required = true)]
        values: Vec<String>,
    },
}

#[derive(Subcommand)]
pub enum Workshop {
    /// Beginnt eine Runde
    Start {
        board: String,
        #[arg(long)]
        title: Option<String>,
        /// So lange läuft die Uhr
        #[arg(long)]
        minutes: Option<f64>,
        /// Neue Zettel liegen verdeckt
        #[arg(long)]
        covert: bool,
        /// Deckt auf, wenn die Zeit um ist
        #[arg(long)]
        reveal: bool,
    },
    /// Gibt mehr Zeit
    Add { board: String, minutes: f64 },
    /// Beendet die Runde und deckt auf
    End { board: String },
}

#[derive(Subcommand)]
pub enum Ai {
    /// Zeigt, welcher Dienst eingerichtet ist
    Status,
    /// Richtet den Dienst ein, den API-Schlüssel liest es von der Standardeingabe. Nur für die Verwaltung
    Setup {
        /// anthropic oder openai, auch für Ollama und alles mit dieser Schnittstelle
        kind: String,
        /// Bei openai, mit /v1 am Ende: http://ollama:11434/v1
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        model: Option<String>,
        /// Der Dienst braucht keinen Schlüssel
        #[arg(long)]
        no_key: bool,
    },
    /// Schaltet die KI für den ganzen Server aus
    Off,
    /// Prüft, ob der Dienst antwortet
    Check,
    /// Erlaubt die KI auf einem Board
    Allow { board: String },
    /// Verbietet sie dort wieder
    Forbid { board: String },
    /// Fasst ein Board zusammen
    Summary { board: String },
    /// Schlägt Aufgaben zu einem Zettel vor
    Split {
        note: i64,
        /// Legt sie gleich als Zettel an
        #[arg(long)]
        create: bool,
        /// Spalte für die neuen Zettel
        #[arg(long)]
        column: Option<String>,
    },
    /// Macht aus einem Text von der Standardeingabe Zettel
    Notes {
        board: String,
        /// Legt sie gleich an
        #[arg(long)]
        create: bool,
        #[arg(long)]
        column: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum Mail {
    /// Zeigt die Adresse eines Boards
    Address { board: String },
    /// Gibt dem Board eine Adresse oder ändert, wer schreiben darf
    On {
        board: String,
        /// Auch Leute ohne Konto: Es reicht, die Adresse zu kennen
        #[arg(long)]
        open: bool,
    },
    /// Neue Adresse, die alte gilt dann nicht mehr
    Renew { board: String },
    /// Nimmt dem Board die Adresse
    Off { board: String },
    /// Ruft das Postfach sofort ab. Nur für die Verwaltung
    Fetch,
    /// Zeigt den Stand des Postfachs und was abgewiesen wurde. Nur für die Verwaltung
    Refused,
}

#[derive(Subcommand)]
pub enum Hook {
    /// Listet die Webhooks eines Boards mit ihren letzten Zustellungen
    List { board: String },
    /// Legt einen an und zeigt das Geheimnis für die Signatur, nur dieses eine Mal
    Add {
        board: String,
        /// Wofür, zum Beispiel n8n
        name: String,
        url: String,
        /// Nur diese Ereignisse, mit Komma getrennt, zum Beispiel note.created,note.done
        #[arg(long, value_delimiter = ',')]
        events: Vec<String>,
    },
    /// Ändert Adresse oder Ereignisse
    Edit {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        url: Option<String>,
        #[arg(long, value_delimiter = ',')]
        events: Option<Vec<String>>,
    },
    /// Hält einen Webhook an
    Off { id: String },
    /// Schaltet ihn wieder ein
    On { id: String },
    /// Schickt eine Probe
    Test { id: String },
    /// Löscht einen Webhook
    Delete { id: String },
}

#[derive(Subcommand)]
pub enum SecondFactor {
    /// Zeigt, ob das eigene Konto einen hat. Eingerichtet wird er im Browser
    Status,
    /// Nimmt ihn einem Konto, das Handy und Notfallcodes verloren hat. Nur für die Verwaltung
    Reset { account: String },
}

#[derive(Subcommand)]
pub enum Helper {
    /// Trägt jemanden als Helfer ein: Name, E-Mail-Adresse oder ich
    Add { note: i64, who: Vec<String> },
    /// Trägt jemanden wieder aus
    Remove { note: i64, who: Vec<String> },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum When {
    /// neu auf dem Board
    Created,
    /// kommt in die Spalte --column
    Column,
    /// wird erledigt
    Done,
    /// bekommt das Schlagwort --tag
    Tag,
    /// ist seit --days Tagen überfällig
    Overdue,
    /// ist in --days Tagen fällig
    Soon,
    /// liegt seit --days Tagen in der Spalte --column
    Resting,
}

// Read once from the command line, its size does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Subcommand)]
pub enum Rule {
    /// Listet die Regeln eines Boards
    List { board: String },
    /// Legt eine Regel an
    Add {
        board: String,
        /// Wann sie gilt
        #[arg(long, value_enum)]
        when: When,
        #[arg(long)]
        column: Option<String>,
        #[arg(long)]
        tag: Option<String>,
        /// Zahl der Tage bei overdue, soon und resting
        #[arg(long)]
        days: Option<i64>,
        /// Wer zusätzlich mithilft, mit Komma getrennt
        #[arg(long, value_delimiter = ',')]
        helpers: Vec<String>,
        /// Wer zuständig wird: Name, actor (wer es tut) oder none (niemand)
        #[arg(long)]
        assign: Option<String>,
        #[arg(long)]
        color: Option<String>,
        /// Schlagworte dazu, mit Komma getrennt
        #[arg(long, value_delimiter = ',')]
        add_tags: Vec<String>,
        /// Schlagworte weg, mit Komma getrennt
        #[arg(long, value_delimiter = ',')]
        remove_tags: Vec<String>,
        /// Fällig in so vielen Tagen
        #[arg(long)]
        due_in: Option<i64>,
        /// Spalte, in die der Zettel wandert
        #[arg(long)]
        to: Option<String>,
        /// Ersetzt auch, wer schon zuständig ist und welches Datum schon dransteht
        #[arg(long)]
        overwrite: bool,
    },
    /// Hält eine Regel an
    Off { id: String },
    /// Schaltet sie wieder ein
    On { id: String },
    /// Löscht eine Regel
    Delete { id: String },
}

#[derive(Subcommand)]
pub enum Poll {
    /// Beginnt eine Abstimmung
    Start {
        board: String,
        /// Worum es geht
        #[arg(long)]
        title: Option<String>,
        /// Punkte je Person, 1 bis 20
        #[arg(long, default_value_t = 3)]
        dots: i64,
        /// Zeigt die Stimmen der anderen erst am Ende
        #[arg(long)]
        hidden: bool,
    },
    /// Klebt so viele eigene Punkte auf einen Zettel, 0 nimmt sie weg
    Vote { note: i64, dots: i64 },
    /// Beendet die Abstimmung und zeigt das Ergebnis
    End { board: String },
    /// Ordnet die Zettel nach dem Ergebnis
    Sort { board: String },
    /// Nimmt Abstimmung und Punkte vom Board
    Clear { board: String },
}

#[derive(Subcommand)]
pub enum ReadLink {
    /// Listet die Lese-Links eines Boards mit ihren Adressen
    List { board: String },
    /// Legt einen an und zeigt die Adresse: Wer sie kennt, sieht das Board ohne Konto
    Add {
        board: String,
        /// Für wen oder wofür
        name: String,
        /// Gilt so viele Tage, 0: ohne Ende
        #[arg(long, default_value_t = 30)]
        days: i64,
        /// Auch angehängte Dateien
        #[arg(long)]
        files: bool,
        /// Auch Zuständige und Kommentare, mit Namen
        #[arg(long)]
        people: bool,
    },
    /// Löscht einen Lese-Link, id aus `read-link list`
    Delete { id: String },
}

#[derive(Subcommand)]
pub enum Join {
    /// Listet die Mitmach-Links eines Boards mit ihren Adressen
    List { board: String },
    /// Legt einen an und zeigt die Adresse: Dort reichen Leute ohne Konto Beiträge ein
    Add {
        board: String,
        /// Überschrift der Seite
        title: String,
        /// Ein paar Sätze darunter
        #[arg(long)]
        intro: Option<String>,
        /// Gilt so viele Tage, 0: ohne Ende
        #[arg(long, default_value_t = 30)]
        days: i64,
        /// Nicht nach dem Namen fragen
        #[arg(long)]
        no_name: bool,
        /// Das Board darf auch angesehen werden
        #[arg(long)]
        show_board: bool,
        /// Spalte, in die Freigegebenes kommt
        #[arg(long)]
        column: Option<String>,
        /// Statt einer Spalte ein Bereich
        #[arg(long, conflicts_with = "column")]
        area: Option<String>,
        /// yellow, blue, green, pink oder white
        #[arg(long)]
        color: Option<String>,
    },
    /// Löscht einen Mitmach-Link, id aus `join list`
    Delete { id: String },
    /// Listet, was auf eine Freigabe wartet
    Inbox { board: String },
    /// Gibt Beiträge frei, Nummern aus `join inbox`
    Accept {
        #[arg(required = true)]
        entries: Vec<i64>,
    },
    /// Lehnt Beiträge ab
    Refuse {
        #[arg(required = true)]
        entries: Vec<i64>,
    },
}

#[derive(Subcommand)]
pub enum Ink {
    /// Zeichnet einen Strich: x y x y …, ein Zettel ist 232 breit
    Add {
        board: String,
        #[arg(required = true, num_args = 2.., allow_negative_numbers = true)]
        points: Vec<f64>,
        /// ink, red, blue, green oder orange
        #[arg(long)]
        color: Option<String>,
        /// 1 bis 60
        #[arg(long)]
        width: Option<f64>,
        /// Durchscheinend wie ein Textmarker
        #[arg(long)]
        marker: bool,
    },
    /// Wischt alles Gezeichnete weg, oder nur diese Striche
    Delete { board: String, strokes: Vec<String> },
}

#[derive(Subcommand)]
pub enum Feed {
    /// Listet deine Kalender-Abos mit ihren Adressen
    List,
    /// Legt eines an und zeigt die Adresse. Wer sie kennt, liest mit. Ohne Angabe: deine eigenen Zettel
    Add {
        /// Nur dieses Board
        #[arg(long)]
        board: Option<String>,
        /// Alle Boards, die du siehst
        #[arg(long, conflicts_with = "board")]
        all: bool,
    },
    /// Löscht ein Abo, id aus `feed list`
    Delete { id: String },
}

#[derive(Subcommand)]
pub enum Passkey {
    /// Listet die eigenen Passkeys. Anlegen geht nur im Browser
    List,
    /// Löscht einen Passkey, id aus `passkey list`
    Delete { id: String },
}

#[derive(Subcommand)]
pub enum Archive {
    /// Listet, was im Archiv liegt
    List {
        board: String,
        #[arg(long)]
        query: Option<String>,
    },
    /// Legt alle erledigten Zettel ins Archiv
    Done {
        board: String,
        /// Nur was seit mindestens so vielen Tagen erledigt ist
        #[arg(long)]
        days: Option<i64>,
    },
    /// Räumt Erledigtes künftig nach so vielen Tagen von selbst weg, 0: nicht mehr
    Auto { board: String, days: i64 },
}

#[derive(Subcommand)]
pub enum Comment {
    /// Schreibt einen Kommentar in Markdown. @Name benachrichtigt eine Person oder Gruppe
    Add { note: i64, text: String },
    /// Ändert einen eigenen Kommentar, id aus `note`
    Edit { id: i64, text: String },
    /// Löscht einen Kommentar, id aus `note`
    Delete { id: i64 },
}

#[derive(Subcommand)]
pub enum Inbox {
    /// Listet neue Benachrichtigungen
    List {
        /// Auch gelesene
        #[arg(long)]
        all: bool,
    },
    /// Markiert als gelesen: eine, alle zu einem Zettel oder ohne Angabe alle
    Read {
        id: Option<i64>,
        #[arg(long)]
        note: Option<i64>,
    },
}

#[derive(Subcommand)]
pub enum Notify {
    /// Zeigt, was eingestellt ist und ob die Probe ankam
    Show,
    /// Stellt Mail und ntfy ein. Was nicht angegeben ist, bleibt
    Set {
        /// true oder false
        #[arg(long)]
        mail: Option<bool>,
        /// Adresse eines ntfy-Themas, leer schaltet es aus
        #[arg(long)]
        ntfy: Option<String>,
        /// Liest ein Token für ntfy von der Standardeingabe, eine leere Zeile löscht es
        #[arg(long)]
        ntfy_token: bool,
        /// Mit Komma getrennt: assigned, helper, mention, comment, due
        #[arg(long, value_delimiter = ',')]
        kinds: Option<Vec<String>>,
        /// Montags ein Rückblick per Mail: eigene Zettel, alle Boards oder nicht
        #[arg(long, value_enum)]
        weekly: Option<Weekly>,
        /// Schickt danach eine Probe
        #[arg(long)]
        test: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Weekly {
    Off,
    Mine,
    All,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Format {
    Markdown,
    Json,
}

#[derive(Subcommand)]
pub enum Backups {
    /// Listet die Sicherungen und einen möglichen Fehler
    List,
    /// Startet eine Sicherung sofort
    Now,
}

#[derive(Subcommand)]
pub enum Trash {
    /// Listet gelöschte Boards
    List,
    /// Stellt ein Board wieder her, id aus `trash list`
    Restore { id: String },
}

#[derive(Subcommand)]
pub enum Column {
    /// Legt eine Spalte an
    Add {
        board: String,
        title: String,
        /// Erledigte Zettel wandern in diese Spalte
        #[arg(long)]
        done: bool,
    },
    /// Benennt eine Spalte um
    Rename { board: String, column: String, title: String },
    /// Macht die Spalte zur Spalte für Erledigtes, mit --off wieder zu einer gewöhnlichen
    Done {
        board: String,
        column: String,
        #[arg(long)]
        off: bool,
    },
    /// Legt fest, wie viele Zettel die Spalte höchstens haben soll, 0 hebt das auf
    Limit { board: String, column: String, max: i64 },
    /// Löscht die Spalte, ihre Zettel bleiben
    Delete { board: String, column: String },
}

#[derive(Subcommand)]
pub enum Member {
    /// Listet Personen und Gruppen mit ihrem Recht
    List { board: String },
    /// Gibt oder ändert ein Recht. Mit --group ist WHO der Name einer Gruppe
    Set {
        board: String,
        who: String,
        #[arg(value_enum)]
        role: Right,
        #[arg(long)]
        group: bool,
    },
    /// Nimmt ein Recht weg
    Remove {
        board: String,
        who: String,
        #[arg(long)]
        group: bool,
    },
}

#[derive(Subcommand)]
pub enum Account {
    /// Listet Personen und Dienste
    List,
    /// Legt eine Person an. Liest das erste Passwort von der Standardeingabe
    Person {
        name: String,
        email: String,
        #[arg(long)]
        admin: bool,
    },
    /// Legt einen Dienst an, etwa für eine KI oder ein Skript
    Service { name: String },
    /// Ändert Name, E-Mail-Adresse oder Verwaltung
    Edit {
        account: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        email: Option<String>,
        /// true oder false
        #[arg(long)]
        admin: Option<bool>,
    },
    /// Setzt das Passwort neu. Liest es von der Standardeingabe
    Password { account: String },
    /// Sperrt ein Konto samt seinen Token
    Disable { account: String },
    /// Hebt die Sperre auf
    Enable { account: String },
}

#[derive(Subcommand)]
pub enum Group {
    /// Listet Gruppen mit ihren Mitgliedern
    List,
    /// Legt eine Gruppe an
    Add { name: String },
    /// Benennt eine Gruppe um
    Rename { group: String, name: String },
    /// Löscht eine Gruppe, Konten und Boards bleiben
    Delete { group: String },
    /// Nimmt ein Konto in die Gruppe auf
    Join { group: String, account: String },
    /// Nimmt ein Konto aus der Gruppe
    Leave { group: String, account: String },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum LinkKind {
    Task,
    Event,
    Issue,
}

#[derive(Subcommand)]
pub enum Connect {
    /// Listet die eigenen Verbindungen
    List,
    /// Verbindet eine Nextcloud. Liest das App-Passwort von der Standardeingabe
    Nextcloud { url: String, username: String },
    /// Verbindet GitHub. Liest das Token von der Standardeingabe
    Github {
        /// Nur für einen eigenen GitHub-Server: Adresse der API
        #[arg(long)]
        url: Option<String>,
    },
    /// Prüft eine Verbindung neu, id aus `connect list`
    Check { id: String },
    /// Liest Kalender, Aufgabenlisten und Repos neu ein
    Refresh,
    /// Entfernt eine Verbindung und löst alles, was darüber verknüpft ist
    Remove { id: String },
}

#[derive(Subcommand)]
pub enum Repo {
    /// Verbindet ein Board mit einem Repo (besitzer/name)
    Set {
        board: String,
        repo: String,
        #[arg(long)]
        connection: Option<String>,
        /// Neue Zettel auch als Issue anlegen. In einem öffentlichen Repo liest sie jeder
        #[arg(long)]
        create_issues: bool,
        /// Auch Kommentare abgleichen. In einem öffentlichen Repo liest sie jeder
        #[arg(long)]
        comments: bool,
    },
    /// Löst die Verbindung, Zettel und Issues bleiben
    Remove { board: String },
}

#[derive(Subcommand)]
pub enum Token {
    /// Listet die Token
    List,
    /// Erzeugt ein Token und zeigt es einmal
    Create {
        name: String,
        /// Konto eines Dienstes; ohne Angabe das eigene
        #[arg(long)]
        account: Option<String>,
    },
    /// Widerruft ein Token, id aus `token list`
    Revoke { id: String },
}

#[derive(Subcommand)]
pub enum Command {
    /// Listet die Boards mit Fortschritt
    Boards,
    /// Zeigt ein Board
    Show { board: String },
    /// Legt ein Board an
    NewBoard {
        title: String,
        /// Auf diesem Board entsteht ein Zettel zum neuen Board
        #[arg(long)]
        parent: Option<String>,
        #[arg(long, value_enum)]
        arrangement: Option<Arrangement>,
    },
    /// Stellt die Anordnung eines Boards um: gemischt, nur Spalten, nur frei
    Arrange { board: String, #[arg(value_enum)] arrangement: Arrangement },
    /// Legt einen Zettel an
    Add {
        title: String,
        #[arg(long)]
        board: String,
        #[arg(long)]
        column: Option<String>,
        /// Text in Markdown
        #[arg(long)]
        body: Option<String>,
        /// JJJJ-MM-TT
        #[arg(long)]
        due: Option<String>,
        /// Uhrzeit dazu, HH:MM
        #[arg(long)]
        time: Option<String>,
        /// Erinnerung so viele Minuten vorher, 0: zur Uhrzeit, -1: keine
        #[arg(long, allow_negative_numbers = true)]
        remind: Option<i64>,
        /// yellow, blue, green, pink oder white
        #[arg(long)]
        color: Option<String>,
        /// Wer zuständig ist: Name, E-Mail-Adresse oder „ich“
        #[arg(long)]
        assignee: Option<String>,
        /// Schlagworte, mit Komma getrennt
        #[arg(long, value_delimiter = ',')]
        tags: Option<Vec<String>>,
        /// Kommt wieder: day, weekday, week, month oder year, auch „2 week“. Braucht --due
        #[arg(long)]
        repeat: Option<String>,
    },
    /// Zeigt einen Zettel
    Note { note: i64 },
    /// Ändert einen Zettel
    Edit {
        note: i64,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        body: Option<String>,
        /// JJJJ-MM-TT, leer nimmt das Datum weg
        #[arg(long)]
        due: Option<String>,
        /// Uhrzeit dazu, HH:MM, leer nimmt sie weg
        #[arg(long)]
        time: Option<String>,
        /// Erinnerung so viele Minuten vorher, 0: zur Uhrzeit, -1: keine
        #[arg(long, allow_negative_numbers = true)]
        remind: Option<i64>,
        #[arg(long)]
        color: Option<String>,
        /// Name aus `pinboard call icon_list`, leer nimmt das Icon weg
        #[arg(long)]
        icon: Option<String>,
        /// Kommt wieder: day, weekday, week, month oder year, auch „2 week“. Leer: nicht mehr
        #[arg(long)]
        repeat: Option<String>,
    },
    /// Verschiebt einen Zettel in eine Spalte, frei auf die Tafel oder auf ein anderes Board
    Move {
        note: i64,
        #[arg(long)]
        column: Option<String>,
        #[arg(long)]
        board: Option<String>,
        #[arg(long, requires = "y")]
        x: Option<f64>,
        #[arg(long, requires = "x")]
        y: Option<f64>,
    },
    /// Gibt einen Zettel jemandem: Name, E-Mail-Adresse oder „ich“. Ohne Angabe ist niemand mehr zuständig
    Assign { note: i64, who: Option<String> },
    /// Ändert mehrere Zettel eines Boards auf einmal
    Change {
        #[arg(required = true)]
        notes: Vec<i64>,
        /// true oder false
        #[arg(long)]
        done: Option<bool>,
        #[arg(long)]
        column: Option<String>,
        /// Auf ein anderes Board legen
        #[arg(long)]
        board: Option<String>,
        #[arg(long)]
        color: Option<String>,
        /// JJJJ-MM-TT, leer nimmt das Datum weg
        #[arg(long)]
        due: Option<String>,
        /// Uhrzeit dazu, HH:MM, leer nimmt sie weg
        #[arg(long)]
        time: Option<String>,
        /// Erinnerung so viele Minuten vorher, 0: zur Uhrzeit, -1: keine
        #[arg(long, allow_negative_numbers = true)]
        remind: Option<i64>,
        /// Name, E-Mail-Adresse oder „ich“, leer: niemand
        #[arg(long)]
        assignee: Option<String>,
        /// Schlagworte dazu, mit Komma getrennt
        #[arg(long, value_delimiter = ',')]
        add_tags: Option<Vec<String>>,
        /// Schlagworte weg, mit Komma getrennt
        #[arg(long, value_delimiter = ',')]
        remove_tags: Option<Vec<String>>,
        /// true: ins Archiv, false: zurück auf die Tafel
        #[arg(long)]
        archived: Option<bool>,
    },
    /// Listet Schlagworte, oder hängt sie an einen Zettel: tag 48 Garten Eilig. Mit --remove nimmt es sie weg
    Tag {
        note: Option<i64>,
        tags: Vec<String>,
        #[arg(long)]
        remove: bool,
    },
    /// Kopiert einen Zettel
    Copy { note: i64 },
    /// Legt ein Board aus einem vorhandenen oder einer Vorlage an
    CopyBoard {
        board: String,
        /// Titel des neuen Boards
        title: Option<String>,
        #[arg(long)]
        parent: Option<String>,
    },
    /// Macht ein Board zur Vorlage, mit --off wieder zu einem gewöhnlichen
    Template {
        board: String,
        #[arg(long)]
        off: bool,
    },
    /// Pfeile zwischen Zetteln
    #[command(subcommand)]
    Arrow(Arrow),
    /// Benannte Bereiche auf der Tafel
    #[command(subcommand)]
    Area(Area),
    /// Dateien an Zetteln
    #[command(subcommand)]
    File(File),
    /// Archiv eines Boards für Erledigtes
    #[command(subcommand)]
    Archive(Archive),
    /// Listet die offenen Zettel, für die du zuständig bist
    Mine {
        /// Statt der eigenen die einer anderen Person
        #[arg(long)]
        account: Option<String>,
        /// Auch erledigte
        #[arg(long)]
        done: bool,
    },
    /// Kommentare zu einem Zettel
    #[command(subcommand)]
    Comment(Comment),
    /// Eigene Benachrichtigungen
    #[command(subcommand)]
    Inbox(Inbox),
    /// Wohin eigene Benachrichtigungen außerhalb des Browsers gehen
    #[command(subcommand)]
    Notify(Notify),
    /// Mitmach-Links: Beiträge von Leuten ohne Konto
    #[command(subcommand)]
    Join(Join),
    /// Freihand auf die Tafel zeichnen
    #[command(subcommand)]
    Ink(Ink),
    /// Kalender-Abos: Zettel mit Datum im eigenen Kalender
    #[command(subcommand)]
    Feed(Feed),
    /// Lässt Zettel verblassen, an denen so viele Tage nichts geschehen ist. 0: nicht mehr
    Fade { board: String, days: i64 },
    /// Lese-Links: ein Board für Leute ohne Konto
    #[command(subcommand)]
    ReadLink(ReadLink),
    /// Passkeys des eigenen Kontos
    #[command(subcommand)]
    Passkey(Passkey),
    /// Gibt ein Board als Text aus, zum Lesen oder mit allen Angaben
    Export {
        board: String,
        #[arg(long, value_enum, default_value = "markdown")]
        format: Format,
        /// In diese Datei statt auf die Standardausgabe
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Legt Boards aus einer Datei an: Export des Pinboards (ZIP oder JSON), Trello oder Nextcloud Deck (JSON)
    Import {
        file: PathBuf,
        /// Board, auf dem Zettel zu den neuen Boards entstehen
        #[arg(long)]
        parent: Option<String>,
    },
    /// Legt mehrere Zettel auf einmal an, von der Standardeingabe, je Zeile ein Titel
    AddMany {
        board: String,
        #[arg(long)]
        column: Option<String>,
        /// Statt einer Spalte ein Bereich
        #[arg(long, conflicts_with = "column")]
        area: Option<String>,
        #[arg(long)]
        color: Option<String>,
    },
    /// Räumt die freien Zettel eines Boards auf
    Tidy {
        board: String,
        /// grid (nebeneinander), color, tag, person oder due
        #[arg(long, default_value = "grid")]
        by: String,
        /// Nur dieser Bereich
        #[arg(long)]
        area: Option<String>,
    },
    /// Hängt einen Zettel zusätzlich auf ein weiteres Board
    Also {
        note: i64,
        board: String,
        #[arg(long)]
        column: Option<String>,
    },
    /// Eigene Felder eines Boards, Zahlen mit Summe
    #[command(subcommand)]
    Field(Field),
    /// Runde mit Uhr und verdeckten Zetteln
    #[command(subcommand)]
    Workshop(Workshop),
    /// KI: zerlegt Zettel, fasst Boards zusammen, macht aus Text Zettel
    #[command(subcommand)]
    Ai(Ai),
    /// Mail ans Board: Adressen und was abgewiesen wurde
    #[command(subcommand)]
    Mail(Mail),
    /// Webhooks: meldet Änderungen eines Boards an andere Dienste
    #[command(subcommand)]
    Hook(Hook),
    /// Zweiter Faktor für die Anmeldung mit Passwort
    #[command(subcommand)]
    SecondFactor(SecondFactor),
    /// Wer bei einem Zettel mithilft
    #[command(subcommand)]
    Helper(Helper),
    /// Regeln eines Boards: geschieht etwas mit einem Zettel, folgt etwas daraus
    #[command(subcommand)]
    Rule(Rule),
    /// Abstimmung mit Punkten auf einem Board
    #[command(subcommand)]
    Poll(Poll),
    /// Sicherungen des Servers, nur für die Verwaltung
    #[command(subcommand)]
    Backups(Backups),
    /// Setzt einen Zettel auf erledigt
    Done { note: i64 },
    /// Öffnet einen erledigten Zettel wieder
    Reopen { note: i64 },
    /// Macht aus einem Zettel ein Board
    ToBoard { note: i64 },
    /// Löscht Zettel, auch mehrere desselben Boards
    Delete {
        #[arg(required = true)]
        notes: Vec<i64>,
        /// Boards hinter den Zetteln kommen mit in den Papierkorb, sonst bleiben sie
        #[arg(long)]
        with_board: bool,
    },
    /// Hängt ein Bild an einen Zettel
    Image {
        note: i64,
        file: PathBuf,
        /// Als Titelbild oben auf den Zettel statt in den Text
        #[arg(long)]
        cover: bool,
    },
    /// Sucht in Zetteln und Boards
    Search { query: String },
    /// Listet fällige Zettel
    Due {
        /// JJJJ-MM-TT, Vorgabe heute
        #[arg(long)]
        until: Option<String>,
    },
    /// Listet Zettel mit Datum in einem Zeitraum, auch erledigte. Vorgabe: die nächsten 30 Tage
    Calendar {
        /// JJJJ-MM-TT, Vorgabe heute
        #[arg(long)]
        from: Option<String>,
        /// JJJJ-MM-TT
        #[arg(long)]
        to: Option<String>,
        #[arg(long)]
        board: Option<String>,
        /// Nur, wofür du zuständig bist
        #[arg(long)]
        mine: bool,
    },
    /// Rückblick: was erledigt wurde, was liegt und was kommt. Vorgabe: die letzten sieben Tage
    Review {
        /// JJJJ-MM-TT
        #[arg(long)]
        from: Option<String>,
        /// JJJJ-MM-TT
        #[arg(long)]
        to: Option<String>,
        #[arg(long)]
        board: Option<String>,
        /// Nur, wofür du zuständig bist
        #[arg(long)]
        mine: bool,
    },
    /// Zeigt den Verlauf eines Boards
    History { board: String },
    /// Nimmt die letzte eigene Änderung zurück oder eine bestimmte aus dem Verlauf
    Undo { board: String, #[arg(long)] change: Option<i64> },
    /// Lässt einen Zettel auf ein vorhandenes Board zeigen, ohne --board löst es den Verweis
    Link {
        note: i64,
        #[arg(long)]
        board: Option<String>,
    },
    /// Verknüpft einen Zettel mit einer Aufgabe oder einem Termin in Nextcloud oder einem GitHub-Issue
    Sync {
        note: i64,
        #[arg(value_enum)]
        kind: LinkKind,
        /// Name des Kalenders oder Repo als besitzer/name
        #[arg(long)]
        target: Option<String>,
        /// Nummer eines vorhandenen Issues
        #[arg(long)]
        issue: Option<i64>,
        /// id aus `connect list`
        #[arg(long)]
        connection: Option<String>,
        /// Bei einem Issue auch Kommentare abgleichen. In einem öffentlichen Repo liest sie jeder
        #[arg(long)]
        comments: bool,
    },
    /// Gleicht auch die Kommentare eines verknüpften Issues ab, mit --off nicht mehr. id aus `note`
    SyncComments {
        link: String,
        #[arg(long)]
        off: bool,
    },
    /// Löst eine Verknüpfung, id aus `note`
    Unsync { link: String },
    /// Startet den Abgleich mit Nextcloud und GitHub sofort
    SyncNow,
    /// Eigene Verbindungen zu Nextcloud und GitHub
    #[command(subcommand)]
    Connect(Connect),
    /// Verbindung eines Boards mit einem GitHub-Repo
    #[command(subcommand)]
    Repo(Repo),
    /// Listet die Icons für Zettel
    Icons,
    /// Benennt ein Board um
    RenameBoard { board: String, title: String },
    /// Legt ein Board in den Papierkorb
    DeleteBoard { board: String },
    /// Papierkorb: Boards ansehen und wiederherstellen
    #[command(subcommand)]
    Trash(Trash),
    /// Spalten eines Boards
    #[command(subcommand)]
    Column(Column),
    /// Wer auf ein Board zugreifen darf
    #[command(subcommand)]
    Member(Member),
    /// Konten, nur für die Verwaltung
    #[command(subcommand)]
    Account(Account),
    /// Gruppen, ändern darf sie nur die Verwaltung
    #[command(subcommand)]
    Group(Group),
    /// Zeigt, mit welchem Konto die Command Line arbeitet
    Whoami,
    /// Token für Command Line, MCP und Skripte
    #[command(subcommand)]
    Token(Token),
    /// Ändert das eigene Passwort. Liest zwei Zeilen von der Standardeingabe: bisheriges und neues
    Password,
    /// Listet alle Vorgänge für `call`
    Ops,
    /// Ruft einen beliebigen Vorgang auf, Angaben und Antwort als JSON
    Call { op: String, #[arg(default_value = "{}")] args: String },
}

/// Leaves out what was not given: the server treats it as unchanged.
fn given(mut value: Value) -> Value {
    if let Some(map) = value.as_object_mut() {
        map.retain(|_, v| !v.is_null());
    }
    value
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// Day and time, if there is one.
fn when(n: &Value) -> String {
    match n["due_time"].as_str() {
        Some(time) => format!("{} {time}", s(&n["due"])),
        None => s(&n["due"]).to_owned(),
    }
}

fn note_line(n: &Value) -> String {
    let mut line = format!("  {} {:>4}  {}", if n["done"] == true { "[x]" } else { "[ ]" }, n["id"].to_string(), s(&n["title"]));
    if n["due"].is_string() {
        line += &format!("  fällig {}", when(n));
    }
    if let Some(minutes) = n["remind"].as_i64() {
        line += &if minutes == 0 { "  mit Erinnerung".into() } else { format!("  Erinnerung {minutes} min vorher") };
    }
    if let Some(who) = n["assignee"]["name"].as_str() {
        line += &format!("  zuständig {who}");
    }
    let helpers: Vec<&str> = n["helpers"].as_array().into_iter().flatten().map(|h| s(&h["name"])).collect();
    if !helpers.is_empty() {
        line += &format!("  mit {}", helpers.join(", "));
    }
    if n["helping"] == true {
        line += "  (du hilfst mit)";
    }
    if let Some(rule) = n["repeat"].as_str() {
        line += &format!("  wiederholt {rule}");
    }
    for t in n["tags"].as_array().into_iter().flatten() {
        line += &format!("  #{}", s(t));
    }
    if n["checklist"].is_object() {
        line += &format!("  {} von {}", n["checklist"]["done"], n["checklist"]["total"]);
    }
    if let Some(votes) = n["votes"]["total"].as_i64().filter(|v| *v > 0) {
        line += &format!("  Punkte: {votes}");
    }
    if n["child"]["accessible"] == true {
        line += &format!("  → Board, {} von {} erledigt", n["child"]["done"], n["child"]["total"]);
    }
    line
}

fn tree(boards: &[Value], parent: Option<&str>, depth: usize, seen: &mut Vec<String>, out: &mut Vec<String>) {
    for b in boards.iter().filter(|b| b["parent_id"].as_str() == parent) {
        let id = s(&b["id"]).to_owned();
        if seen.contains(&id) {
            continue;
        }
        seen.push(id.clone());
        out.push(format!("{:<40} {} von {} erledigt", format!("{}{}", "  ".repeat(depth), s(&b["title"])), b["done"], b["total"]));
        tree(boards, Some(&id), depth + 1, seen, out);
    }
}

fn show(board: &Value) -> String {
    let empty = Vec::new();
    let notes = board["notes"].as_array().unwrap_or(&empty);
    let mut out = vec![format!("{}, {} von {} erledigt", s(&board["title"]), board["done"], board["total"])];
    let p = &board["poll"];
    if p["running"] == true {
        out.push(format!("Abstimmung „{}“ läuft, du hast noch {} von {} Punkten", s(&p["title"]), p["left"], p["dots"]));
    } else if p.is_object() {
        out.push(format!("Ergebnis der Abstimmung „{}“", s(&p["title"])));
    }
    for f in board["fields"].as_array().into_iter().flatten().filter(|f| f["kind"] == "number") {
        out.push(format!("{}: {}, davon offen {}", s(&f["name"]), amount(&f["sum"]["total"], f), amount(&f["sum"]["open"], f)));
    }
    let w = &board["workshop"];
    if w.is_object() {
        let left = w["left"].as_i64().map(|l| format!(", noch {}:{:02}", l / 60, l % 60)).unwrap_or_default();
        out.push(format!("Runde „{}“ läuft{left}{}", s(&w["title"]), if w["covert"] == true { ", verdeckt" } else { "" }));
    }
    let mut section = |title: &str, max: Option<i64>, rows: Vec<&Value>| {
        out.push(match max {
            Some(m) => format!("\n{title} ({} von {m}{})", rows.len(), if rows.len() as i64 > m { ", zu viele" } else { "" }),
            None => format!("\n{title} ({})", rows.len()),
        });
        out.extend(rows.into_iter().map(note_line));
    };
    if board["arrangement"] == "free" {
        section("Tafel", None, notes.iter().collect());
    } else {
        for c in board["columns"].as_array().unwrap_or(&empty) {
            section(s(&c["title"]), c["max_notes"].as_i64(), notes.iter().filter(|n| n["column_id"] == c["id"]).collect());
        }
        let loose: Vec<&Value> = notes.iter().filter(|n| n["column_id"].is_null()).collect();
        if !loose.is_empty() {
            section(if board["arrangement"] == "columns" { "Ohne Spalte" } else { "Frei" }, None, loose);
        }
    }
    out.join("\n")
}

fn list(value: &Value, line: impl Fn(&Value) -> String, none: &str) -> String {
    match value.as_array() {
        Some(rows) if !rows.is_empty() => rows.iter().map(line).collect::<Vec<_>>().join("\n"),
        _ => none.to_owned(),
    }
}

/// One line without its end: passwords never stand on the command line.
fn read_line() -> Result<String, String> {
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).map_err(|e| e.to_string())?;
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

/// A number with the unit of its field, as one writes it here.
fn amount(v: &Value, field: &Value) -> String {
    format!("{} {}", v.as_f64().unwrap_or_default().to_string().replace('.', ","), s(&field["unit"])).trim_end().to_owned()
}

/// Asks and waits for the answer.
fn ask_ai(client: &Client, args: &Value) -> Result<Value, String> {
    let job = client.call("ai_start", args)?["job"].clone();
    for _ in 0..330 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let now = client.call("ai_result", &json!({"job": job}))?;
        match now["status"].as_str() {
            Some("ready") => return Ok(now["result"].clone()),
            Some("failed") => return Err(s(&now["error"]).to_owned()),
            _ => {}
        }
    }
    Err("Die KI antwortet zu langsam.".into())
}

/// Shows what was proposed, or makes notes of it.
fn proposals(client: &Client, board: &Value, all: &Value, create: bool, column: Option<&str>) -> Result<String, String> {
    if create {
        let made = client.call("notes_create", &json!({"board": board, "notes": all, "column": column}))?;
        return Ok(numbers(&made["notes"]));
    }
    Ok(list(all, |n| {
        let body: String = s(&n["body"]).lines().map(|l| format!("\n    {l}")).collect();
        format!("- {}{body}", s(&n["title"]))
    }, "Kein Vorschlag.") + "\n\nNur ein Vorschlag. Mit --create werden daraus Zettel.")
}

fn numbers(notes: &Value) -> String {
    format!("Angelegt: Zettel {}", notes.as_array().into_iter().flatten().map(Value::to_string).collect::<Vec<_>>().join(", "))
}

fn read_all() -> Result<String, String> {
    std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())
}

/// Reads the lists of the own connections again and waits a little for it.
fn refresh(client: &Client) -> Result<(), String> {
    client.call("connection_refresh", &json!({}))?;
    for _ in 0..25 {
        let all = client.call("connection_list", &json!({}))?;
        if !all["connections"].as_array().is_some_and(|c| c.iter().any(|c| c["own"] == true && c["refreshing"] == true)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Ok(())
}

/// The id of a column by its title or id.
fn column_id(client: &Client, board: &str, column: &str) -> Result<String, String> {
    let b = client.call("board_get", &json!({"board": board}))?;
    let empty = Vec::new();
    let hits: Vec<&Value> = b["columns"].as_array().unwrap_or(&empty).iter()
        .filter(|c| c["id"] == column || s(&c["title"]).to_lowercase() == column.to_lowercase()).collect();
    match hits.as_slice() {
        [one] => Ok(s(&one["id"]).to_owned()),
        [] => Err(format!("Die Spalte „{column}“ gibt es auf diesem Board nicht.")),
        _ => Err(format!("„{column}“ passt auf mehrere Spalten.")),
    }
}

pub fn run(client: &Client, command: Command) -> Result<String, String> {
    let call = |op: &str, args: Value| client.call(op, &given(args));
    Ok(match command {
        Command::Boards => {
            let answer = call("board_list", json!({}))?;
            let boards = answer["boards"].as_array().cloned().unwrap_or_default();
            let (mut seen, mut out) = (Vec::new(), Vec::new());
            tree(&boards, None, 0, &mut seen, &mut out);
            // Boards that only point at each other have no start.
            for b in &boards {
                if !seen.iter().any(|id| b["id"] == id.as_str()) {
                    let id = s(&b["id"]).to_owned();
                    out.push(format!("{:<40} {} von {} erledigt", s(&b["title"]), b["done"], b["total"]));
                    seen.push(id.clone());
                    tree(&boards, Some(&id), 1, &mut seen, &mut out);
                }
            }
            out.join("\n")
        }
        Command::Show { board } => show(&call("board_get", json!({"board": board}))?),
        Command::NewBoard { title, parent, arrangement } => {
            call("board_create", json!({"title": title, "parent": parent, "arrangement": arrangement.map(Arrangement::as_str)}))?;
            format!("Board „{title}“ angelegt")
        }
        Command::Arrange { board, arrangement } => {
            call("board_update", json!({"board": board, "arrangement": arrangement.as_str()}))?;
            "Anordnung geändert".into()
        }
        Command::Add { title, board, column, body, due, time, remind, color, assignee, tags, repeat } => {
            let due = match (due, time) {
                (Some(d), Some(t)) => Some(format!("{d} {t}")),
                (None, Some(_)) => return Err("Eine Uhrzeit braucht auch einen Tag: --due".into()),
                (d, None) => d,
            };
            let made = call("note_create", json!({"title": title, "board": board, "column": column, "body": body, "due": due, "remind": remind, "color": color, "assignee": assignee, "tags": tags, "repeat": repeat}))?;
            format!("Zettel {} angelegt", made["id"])
        }
        Command::Note { note } => {
            let n = call("note_get", json!({"note": note}))?;
            let changes = list(&n["history"], |c| format!("  {}  {} ({}): {}", s(&c["at"]), s(&c["account"]), s(&c["channel"]), s(&c["summary"])), "");
            let links = list(&n["links"], |l| {
                let what = match s(&l["kind"]) { "task" => "Aufgabe".into(), "event" => "Termin".into(), _ => l["number"].as_i64().map_or("Issue".into(), |i| format!("Issue {i}")) };
                format!("  {what} in {}  ({}){}", s(&l["place"]), s(&l["id"]), l["error"].as_str().map(|e| format!("  Fehler: {e}")).unwrap_or_default())
            }, "");
            let links = if links.is_empty() { links } else { format!("Verknüpft\n{links}\n\n") };
            let comments = list(&n["comment_list"], |c| format!("  {}  {} ({}): {}", s(&c["at"]), s(&c["account"]), c["id"], s(&c["body"]).replace('\n', "\n    ")), "");
            let comments = if comments.is_empty() { comments } else { format!("Kommentare\n{comments}\n\n") };
            let files = list(&n["file_list"], |f| format!("  {}  {} KB  {}", s(&f["id"]), (f["size"].as_i64().unwrap_or_default() + 1023) / 1024, s(&f["name"])), "");
            let files = if files.is_empty() { files } else { format!("Dateien\n{files}\n\n") };
            let board = if n["fields"].as_object().is_some_and(|f| !f.is_empty()) { call("board_get", json!({"board": n["board_id"]}))? } else { Value::Null };
            let own: Vec<String> = board["fields"].as_array().into_iter().flatten().filter_map(|f| {
                let v = &n["fields"][s(&f["id"])];
                (!v.is_null()).then(|| format!("  {}: {}", s(&f["name"]), if v.is_number() { amount(v, f) } else { s(v).to_owned() }))
            }).collect();
            let own = if own.is_empty() { String::new() } else { format!("Felder\n{}\n\n", own.join("\n")) };
            let also = list(&n["also"], |b| format!("  {}, dort Zettel {}", s(&b["board"]), b["note"]), "");
            let also = if also.is_empty() { also } else { format!("Hängt auch auf\n{also}\n\n") };
            format!("{}\n\n{}\n\n{own}{also}{files}{links}{comments}Verlauf\n{changes}", note_line(&n).trim_start(), s(&n["body"]))
        }
        Command::Edit { note, title, body, due, time, remind, color, icon, repeat } => {
            call("note_update", json!({"note": note, "title": title, "body": body, "due": due, "time": time, "remind": remind, "color": color, "icon": icon, "repeat": repeat}))?;
            format!("Zettel {note} geändert")
        }
        Command::Move { note, column, board, x, y } => {
            call("note_move", json!({"note": note, "column": column, "board": board, "x": x, "y": y}))?;
            format!("Zettel {note} verschoben")
        }
        Command::Assign { note, who } => {
            call("note_update", json!({"note": note, "assignee": who.as_deref().unwrap_or_default()}))?;
            who.map_or_else(|| format!("Für Zettel {note} ist niemand mehr zuständig"), |w| if w.eq_ignore_ascii_case("ich") { format!("Zettel {note} gehört jetzt dir") } else { format!("Für Zettel {note} ist jetzt {w} zuständig") })
        }
        Command::Change { notes, done, column, board, color, due, time, remind, assignee, add_tags, remove_tags, archived } => {
            let out = call("notes_change", json!({"notes": notes, "done": done, "column": column, "board": board, "color": color, "due": due, "time": time, "remind": remind, "assignee": assignee,
                "add_tags": add_tags, "remove_tags": remove_tags, "archived": archived}))?;
            format!("{} Zettel geändert", out["changed"])
        }
        Command::Tag { note: None, .. } => list(&call("tag_list", json!({}))?["tags"], |t| format!("#{:<30} {} offen von {}", s(&t["name"]), t["open"], t["total"]), "Noch keine Schlagworte"),
        Command::Tag { note: Some(note), tags, remove } => {
            call("notes_change", json!({"notes": [note], "add_tags": (!remove).then_some(&tags), "remove_tags": remove.then_some(&tags)}))?;
            format!("Zettel {note} geändert")
        }
        Command::Copy { note } => format!("Zettel {} angelegt", call("note_copy", json!({"note": note}))?["id"]),
        Command::CopyBoard { board, title, parent } => {
            call("board_copy", json!({"board": board, "title": title, "parent": parent}))?;
            format!("Board „{}“ angelegt", title.unwrap_or(board))
        }
        Command::Template { board, off } => {
            call("board_update", json!({"board": board, "template": !off}))?;
            if off { format!("„{board}“ ist keine Vorlage mehr") } else { format!("„{board}“ ist jetzt eine Vorlage") }
        }
        Command::Arrow(Arrow::List { board }) => {
            let b = call("board_get", json!({"board": board}))?;
            let name = |id: &Value| b["notes"].as_array().into_iter().flatten().find(|n| n["id"] == *id).map(|n| s(&n["title"]).to_owned()).unwrap_or_default();
            list(&b["arrows"], |a| format!("{}  {} „{}“ → {} „{}“  {}", s(&a["id"]), a["from"], name(&a["from"]), a["to"], name(&a["to"]), s(&a["label"])), "Noch keine Pfeile")
        }
        Command::Arrow(Arrow::Add { from, to, label }) => {
            call("arrow_create", json!({"from": from, "to": to, "label": label}))?;
            format!("Pfeil von {from} zu {to} gezeichnet")
        }
        Command::Arrow(Arrow::Edit { id, label, flip }) => {
            call("arrow_update", json!({"arrow": id, "label": label, "flip": flip}))?;
            "Pfeil geändert".into()
        }
        Command::Arrow(Arrow::Delete { id }) => {
            call("arrow_delete", json!({"arrow": id}))?;
            "Pfeil gelöscht".into()
        }
        Command::Area(Area::List { board }) => list(&call("board_get", json!({"board": board}))?["areas"], |a| format!("{}  {}  bei {}, {}  Größe {} x {}", s(&a["id"]), s(&a["title"]), a["x"], a["y"], a["w"], a["h"]), "Noch keine Bereiche"),
        Command::Area(Area::Add { board, title, x, y, width, height, color }) => {
            call("area_create", json!({"board": board, "title": title, "x": x, "y": y, "w": width, "h": height, "color": color}))?;
            format!("Bereich „{title}“ angelegt")
        }
        Command::Area(Area::Edit { id, title, color, x, y, width, height, alone }) => {
            call("area_update", json!({"area": id, "title": title, "color": color, "x": x, "y": y, "w": width, "h": height, "with_content": !alone}))?;
            "Bereich geändert".into()
        }
        Command::Area(Area::Delete { id }) => {
            call("area_delete", json!({"area": id}))?;
            "Bereich gelöscht, sein Inhalt ist noch da".into()
        }
        // The operation is "file_add"; here the file goes as it is, without Base64.
        Command::File(File::Add { note, file }) => {
            let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            client.attach(note, &name, &bytes)?;
            format!("„{name}“ hängt an Zettel {note}")
        }
        Command::File(File::Get { id, to }) => {
            std::fs::write(&to, client.download(&id)?).map_err(|e| format!("{}: {e}", to.display()))?;
            format!("Gespeichert als {}", to.display())
        }
        Command::File(File::Read { id }) => call("file_get", json!({"file": id}))?["text"].as_str().map(str::to_owned).ok_or("Das ist keine Textdatei. Mit `pinboard file get` kannst du sie herunterladen.")?,
        Command::File(File::Delete { id }) => {
            call("file_delete", json!({"file": id}))?;
            "Datei gelöscht. Mit undo kommt sie zurück.".into()
        }
        Command::Archive(Archive::List { board, query }) => {
            let all = call("archive_list", json!({"board": board, "query": query}))?;
            list(&all["notes"], |n| format!("{}  {:>4}  {}", s(&n["done_at"]), n["id"].to_string(), s(&n["title"])), "Das Archiv ist leer")
        }
        Command::Archive(Archive::Done { board, days }) => format!("{} Zettel ins Archiv gelegt", call("board_archive", json!({"board": board, "days": days}))?["archived"]),
        Command::Archive(Archive::Auto { board, days }) => {
            call("board_update", json!({"board": board, "archive_after": days}))?;
            if days > 0 { format!("Erledigtes geht nach {days} Tagen ins Archiv") } else { "Erledigtes bleibt auf der Tafel".into() }
        }
        Command::Mine { account, done } => {
            let all = call("assigned_list", json!({"account": account, "done": done}))?;
            list(&all["notes"], |n| format!("{}  ({})", note_line(n).trim_start(), s(&n["board"])), "Nichts offen")
        }
        Command::Comment(Comment::Add { note, text }) => {
            let made = call("comment_add", json!({"note": note, "body": text}))?;
            format!("Kommentar {} geschrieben", made["id"])
        }
        Command::Comment(Comment::Edit { id, text }) => {
            call("comment_update", json!({"comment": id, "body": text}))?;
            format!("Kommentar {id} geändert")
        }
        Command::Comment(Comment::Delete { id }) => {
            call("comment_delete", json!({"comment": id}))?;
            format!("Kommentar {id} gelöscht. Mit undo kommt er zurück.")
        }
        Command::Inbox(Inbox::List { all }) => {
            let hits = call("notification_list", json!({"unread": !all}))?;
            list(&hits["notifications"], |x| {
                let what = match s(&x["kind"]) { "assigned" => "hat dir gegeben:", "helper" => "hat dich als Helfer eingetragen bei", "mention" => "hat dich erwähnt bei", "comment" => "hat kommentiert:", "remind" => "Erinnerung:", "entry" => "Neue Beiträge:", _ => "Fällig:" };
                let text = x["text"].as_str().map(|t| format!("\n       {}", t.replace('\n', "\n       "))).unwrap_or_default();
                format!("{:>5}  {}  {} „{}“ (Zettel {}, {}){text}", x["id"].to_string(), s(&x["at"]), format!("{} {what}", s(&x["actor"])).trim(), s(&x["title"]), x["note"], s(&x["board"]))
            }, "Nichts Neues")
        }
        Command::Inbox(Inbox::Read { id, note }) => format!("{} gelesen", call("notification_read", json!({"notification": id, "note": note}))?["read"]),
        Command::Notify(Notify::Show) => {
            let now = call("notify_get", json!({}))?;
            let empty = Vec::new();
            let kinds: Vec<&str> = now["kinds"].as_array().unwrap_or(&empty).iter().map(s).collect();
            let mail = match (now["mail_possible"] == true, now["mail"] == true) { (false, _) => "auf diesem Server nicht eingerichtet", (_, true) => s(&now["email"]), _ => "aus" };
            let weekly = match s(&now["weekly"]) { "mine" => "eigene Zettel", "all" => "alle Boards", _ => "aus" };
            let result = match now["result"].as_str() { None => String::new(), Some("ok") => "\nDie letzte Probe ist hinausgegangen".into(), Some(e) => format!("\nFehler: {e}") };
            format!("Mail: {mail}\nntfy: {}\nArten: {}\nRückblick am Montag: {weekly}{result}", if s(&now["ntfy_url"]).is_empty() { "aus" } else { s(&now["ntfy_url"]) }, kinds.join(", "))
        }
        Command::Notify(Notify::Set { mail, ntfy, ntfy_token, kinds, weekly, test }) => {
            let token = if ntfy_token { Some(read_line()?) } else { None };
            call("notify_set", json!({"mail": mail, "ntfy_url": ntfy, "ntfy_token": token, "kinds": kinds, "weekly": weekly.map(|w| match w { Weekly::Off => "", Weekly::Mine => "mine", Weekly::All => "all" }), "test": test}))?;
            if test { "Gespeichert. Ob die Probe ankam, zeigt gleich: pinboard notify show".into() } else { "Gespeichert".into() }
        }
        Command::Fade { board, days } => {
            call("board_update", json!({"board": board, "fade_after": days}))?;
            if days > 0 { format!("Zettel verblassen, wenn {days} Tage nichts geschieht") } else { "Zettel verblassen nicht mehr".into() }
        }
        Command::Join(Join::List { board }) => list(&call("entry_link_list", json!({"board": board}))?["entry_links"], |l| {
            let state = match s(&l["state"]) {
                "expired" => "abgelaufen".into(),
                "no_right" => format!("gilt nicht, {} verwaltet das Board nicht mehr", s(&l["account"])),
                _ => l["expires_at"].as_str().map_or("ohne Ende".into(), |e| format!("bis {}", e.get(..10).unwrap_or(e))),
            };
            format!("{}  {}  {state}, {} Beiträge  {}{}", s(&l["id"]), s(&l["title"]), l["entries"], client.url, s(&l["path"]))
        }, "Keine Mitmach-Links"),
        Command::Join(Join::Add { board, title, intro, days, no_name, show_board, column, area, color }) => {
            let made = call("entry_link_create", json!({"board": board, "title": title, "intro": intro, "days": days, "ask_name": !no_name, "show_board": show_board, "column": column, "area": area, "color": color}))?;
            format!("{}{}", client.url, s(&made["path"]))
        }
        Command::Join(Join::Delete { id }) => {
            call("entry_link_delete", json!({"entry_link": id}))?;
            "Mitmach-Link gelöscht. Die Adresse gilt nicht mehr.".into()
        }
        Command::Join(Join::Inbox { board }) => list(&call("entry_list", json!({"board": board}))?["entries"], |e| {
            format!("{:>4}  {}{}", e["id"].to_string(), s(&e["text"]).replace('\n', "\n      "), if s(&e["name"]).is_empty() { String::new() } else { format!("  ({})", s(&e["name"])) })
        }, "Nichts wartet"),
        Command::Join(Join::Accept { entries }) => {
            let made = call("entry_accept", json!({"entries": entries}))?;
            format!("Freigegeben, Zettel {}", made["notes"].as_array().into_iter().flatten().map(Value::to_string).collect::<Vec<_>>().join(", "))
        }
        Command::Join(Join::Refuse { entries }) => {
            call("entry_refuse", json!({"entries": entries}))?;
            "Abgelehnt. Mit undo kommt es zurück.".into()
        }
        Command::Ink(Ink::Add { board, points, color, width, marker }) => s(&call("stroke_create", json!({"board": board, "points": points, "color": color, "width": width, "marker": marker}))?["id"]).to_owned(),
        Command::Ink(Ink::Delete { board, strokes }) => {
            let gone = call("stroke_delete", json!({"board": board, "strokes": if strokes.is_empty() { None } else { Some(strokes) }}))?;
            format!("{} Striche wegradiert. Mit undo kommen sie zurück.", gone["deleted"])
        }
        Command::Feed(Feed::List) => list(&call("feed_list", json!({}))?["feeds"], |f| {
            let gone = if s(&f["state"]) == "no_right" { "  gilt nicht, du siehst das Board nicht mehr" } else { "" };
            format!("{}  {}{gone}  {}{}", s(&f["id"]), s(&f["name"]), client.url, s(&f["path"]))
        }, "Keine Kalender-Abos"),
        Command::Feed(Feed::Add { board, all }) => {
            format!("{}{}", client.url, s(&call("feed_create", json!({"board": board, "scope": if all { "all" } else { "mine" }}))?["path"]))
        }
        Command::Feed(Feed::Delete { id }) => {
            call("feed_delete", json!({"feed": id}))?;
            "Kalender-Abo gelöscht. Die Adresse gilt nicht mehr.".into()
        }
        Command::ReadLink(ReadLink::List { board }) => {
            let all = call("read_link_list", json!({"board": board}))?;
            list(&all["read_links"], |l| {
                let state = match s(&l["state"]) {
                    "expired" => "abgelaufen".into(),
                    "no_right" => format!("gilt nicht, {} verwaltet das Board nicht mehr", s(&l["account"])),
                    _ => l["expires_at"].as_str().map_or("ohne Ende".into(), |e| format!("bis {}", e.get(..10).unwrap_or(e))),
                };
                format!("{}  {}  {state}  {}{}", s(&l["id"]), s(&l["name"]), client.url, s(&l["path"]))
            }, "Keine Lese-Links")
        }
        Command::ReadLink(ReadLink::Add { board, name, days, files, people }) => {
            format!("{}{}", client.url, s(&call("read_link_create", json!({"board": board, "name": name, "days": days, "files": files, "people": people}))?["path"]))
        }
        Command::ReadLink(ReadLink::Delete { id }) => {
            call("read_link_delete", json!({"read_link": id}))?;
            "Lese-Link gelöscht. Die Adresse gilt nicht mehr.".into()
        }
        Command::Passkey(Passkey::List) => list(&call("passkey_list", json!({}))?["passkeys"], |p| format!("{}  {}", s(&p["id"]), s(&p["name"])), "Keine Passkeys"),
        Command::Passkey(Passkey::Delete { id }) => {
            call("passkey_delete", json!({"passkey": id}))?;
            "Passkey gelöscht".into()
        }
        // The operation is "board_import"; here pictures and files come along.
        Command::Import { file, parent } => {
            let made = client.import(&file, parent.as_deref())?;
            let mut text = list(&made["boards"], |b| format!("„{}“, {} Zettel", s(&b["title"]), b["notes"]), "");
            if let Some(people) = made["unknown_people"].as_array().filter(|p| !p.is_empty()) {
                text += &format!("\nHier ohne Zugriff und deshalb nur im Text vermerkt: {}", people.iter().map(s).collect::<Vec<_>>().join(", "));
            }
            if made["missing_files"] != 0 {
                text += &format!("\nDateien, die im Export fehlen: {}", made["missing_files"]);
            }
            text
        }
        Command::SecondFactor(SecondFactor::Status) => {
            let v = call("second_factor_get", json!({}))?;
            let must = if v["required"] == true { " Der Server verlangt ihn." } else { "" };
            if v["on"] == true { format!("Eingerichtet, Notfallcodes übrig: {}.{must}", v["codes_left"]) } else { format!("Nicht eingerichtet.{must}") }
        }
        Command::SecondFactor(SecondFactor::Reset { account }) => {
            call("second_factor_reset", json!({"account": account}))?;
            format!("{account} hat keinen zweiten Faktor mehr")
        }
        Command::AddMany { board, column, area, color } => {
            let notes: Vec<Value> = read_all()?.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| json!({"title": l})).collect();
            numbers(&call("notes_create", json!({"board": board, "notes": notes, "column": column, "area": area, "color": color}))?["notes"])
        }
        Command::Tidy { board, by, area } => {
            let n = call("board_tidy", json!({"board": board, "by": by, "area": area}))?["moved"].clone();
            if n == 0 { "Es lag schon alles richtig".into() } else { format!("Aufgeräumt, bewegt: {n}") }
        }
        Command::Also { note, board, column } => {
            let made = call("note_also", json!({"note": note, "board": board, "column": column}))?;
            format!("Zettel {note} hängt jetzt auch auf „{board}“, dort als Zettel {}", made["id"])
        }
        Command::Field(f) => match f {
            Field::List { board } => list(&call("board_get", json!({"board": board}))?["fields"], |f| {
                let kind = match s(&f["kind"]) { "number" => format!("Zahl, Summe {}, offen {}", amount(&f["sum"]["total"], f), amount(&f["sum"]["open"], f)), "choice" => format!("Auswahl: {}", f["options"].as_array().into_iter().flatten().map(s).collect::<Vec<_>>().join(", ")), _ => "Text".into() };
                format!("{}  {}  ({kind})", s(&f["id"]), s(&f["name"]))
            }, "Keine eigenen Felder."),
            Field::Add { board, name, kind, unit, options } => s(&call("field_create", json!({"board": board, "name": name, "kind": kind, "unit": unit, "options": options}))?["id"]).to_owned(),
            Field::Edit { id, name, unit, options, before } => {
                call("field_update", json!({"field": id, "name": name, "unit": unit, "options": options, "before": before}))?;
                "Feld geändert".into()
            }
            Field::Delete { id } => {
                call("field_delete", json!({"field": id}))?;
                "Feld gelöscht".into()
            }
            Field::Set { note, values } => {
                let all: serde_json::Map<String, Value> = values.iter().map(|v| v.split_once('=').map(|(k, v)| (k.trim().to_owned(), json!(v.trim()))).ok_or_else(|| format!("„{v}“ braucht die Form Feld=Wert"))).collect::<Result<_, _>>()?;
                client.call("note_fields", &json!({"note": note, "fields": all}))?;
                format!("Zettel {note} geändert")
            }
        },
        Command::Workshop(w) => match w {
            Workshop::Start { board, title, minutes, covert, reveal } => {
                call("workshop_start", json!({"board": board, "title": title, "minutes": minutes, "covert": covert, "reveal": reveal}))?;
                "Die Runde läuft".into()
            }
            Workshop::Add { board, minutes } => {
                call("workshop_add", json!({"board": board, "minutes": minutes}))?;
                "Uhr verlängert".into()
            }
            Workshop::End { board } => format!("Runde beendet, aufgedeckt: {}", call("workshop_end", json!({"board": board}))?["revealed"]),
        },
        Command::Ai(a) => match a {
            Ai::Status => {
                let v = call("ai_get", json!({}))?;
                if v["on"] == true { format!("Eingerichtet: {} bei {}", s(&v["model"]), s(&v["host"])) } else { "Nicht eingerichtet.".into() }
            }
            Ai::Setup { kind, url, model, no_key } => {
                let key = if no_key { String::new() } else { eprintln!("API-Schlüssel:"); read_line()? };
                call("ai_set", json!({"kind": kind, "url": url, "model": model, "key": key}))?;
                "Eingerichtet. Ob der Dienst antwortet, zeigt pinboard ai check.".into()
            }
            Ai::Off => {
                call("ai_set", json!({"kind": "off"}))?;
                "KI ausgeschaltet".into()
            }
            Ai::Check => {
                ask_ai(client, &json!({"kind": "check"}))?;
                "Die KI antwortet.".into()
            }
            Ai::Allow { board } => {
                call("board_update", json!({"board": board, "ai": true}))?;
                "Die KI ist auf diesem Board erlaubt".into()
            }
            Ai::Forbid { board } => {
                call("board_update", json!({"board": board, "ai": false}))?;
                "Die KI ist auf diesem Board ausgeschaltet".into()
            }
            Ai::Summary { board } => s(&ask_ai(client, &json!({"kind": "summary", "board": board}))?["text"]).to_owned(),
            Ai::Split { note, create, column } => {
                let board = call("note_get", json!({"note": note}))?["board_id"].clone();
                proposals(client, &board, &ask_ai(client, &json!({"kind": "split", "note": note}))?["tasks"], create, column.as_deref())?
            }
            Ai::Notes { board, create, column } => {
                let all = ask_ai(client, &json!({"kind": "notes", "board": board, "text": read_all()?}))?["notes"].clone();
                proposals(client, &json!(board), &all, create, column.as_deref())?
            }
        },
        Command::Mail(m) => {
            let show = |v: &Value| match (v["on"] == true, v["possible"] == true) {
                (true, _) => format!("{}\n{}{}", v["address"].as_str().unwrap_or("Das Postfach des Servers ist gerade nicht eingerichtet."), if v["open"] == true { "Schreiben darf jeder, der die Adresse kennt" } else { "Schreiben dürfen Leute mit Konto, die das Board bearbeiten" }, if v["state"] == "ok" { "" } else { "\nWer die Adresse angelegt hat, verwaltet das Board nicht mehr" }),
                (false, true) => "Keine Adresse. Mit pinboard mail on bekommt das Board eine.".into(),
                _ => "Auf diesem Server ist kein Postfach eingerichtet.".into(),
            };
            match m {
                Mail::Address { board } => show(&call("mail_address_get", json!({"board": board}))?),
                Mail::On { board, open } => show(&call("mail_address_set", json!({"board": board, "open": open}))?),
                Mail::Renew { board } => show(&call("mail_address_set", json!({"board": board, "renew": true}))?),
                Mail::Off { board } => {
                    call("mail_address_remove", json!({"board": board}))?;
                    "Das Board hat keine Adresse mehr".into()
                }
                Mail::Fetch => {
                    call("mail_fetch", json!({}))?;
                    "Das Postfach wird abgerufen".into()
                }
                Mail::Refused => {
                    let v = call("mail_refused_list", json!({}))?;
                    let state = match (v["on"] == true, v["error"].as_str()) { (false, _) => "Kein Postfach eingerichtet.".to_owned(), (_, Some(e)) => format!("Fehler: {e}"), _ => format!("Zuletzt abgerufen: {}", s(&v["checked_at"])) };
                    format!("{state}\n{}", list(&v["refused"], |r| format!("{}  {}  {}\n    {}", s(&r["at"]), s(&r["sender"]), s(&r["subject"]), s(&r["reason"])), "Nichts abgewiesen."))
                }
            }
        }
        Command::Hook(h) => match h {
            Hook::List { board } => list(&call("hook_list", json!({"board": board}))?["hooks"], |h| {
                let events = h["events"].as_array().map(|e| e.iter().map(s).collect::<Vec<_>>().join(", ")).unwrap_or_default();
                let sent = list(&h["deliveries"], |d| format!("    {}  {:<8} {}  {}", s(&d["at"]), s(&d["state"]), s(&d["event"]), s(&d["error"])), "    noch keine Zustellung");
                format!("{}  {}  {}  ({}){}\n{sent}", s(&h["id"]), s(&h["name"]), s(&h["url"]), if events.is_empty() { "alle Ereignisse" } else { &events }, if h["enabled"] != true { "  angehalten" } else if h["problem"].is_string() { "  ruht: Wer ihn angelegt hat, verwaltet das Board nicht mehr" } else { "" })
            }, "Keine Webhooks."),
            Hook::Add { board, name, url, events } => {
                let made = call("hook_create", json!({"board": board, "name": name, "url": url, "events": events}))?;
                format!("{}\nGeheimnis für die Signatur: {}", s(&made["id"]), s(&made["secret"]))
            }
            Hook::Edit { id, name, url, events } => {
                call("hook_update", json!({"hook": id, "name": name, "url": url, "events": events}))?;
                "Webhook geändert".into()
            }
            Hook::On { id } => {
                call("hook_update", json!({"hook": id, "enabled": true}))?;
                "Webhook eingeschaltet".into()
            }
            Hook::Off { id } => {
                call("hook_update", json!({"hook": id, "enabled": false}))?;
                "Webhook angehalten".into()
            }
            Hook::Test { id } => {
                call("hook_test", json!({"hook": id}))?;
                "Probe unterwegs. Wie es ausging, zeigt pinboard hook list.".into()
            }
            Hook::Delete { id } => {
                call("hook_delete", json!({"hook": id}))?;
                "Webhook gelöscht".into()
            }
        },
        Command::Helper(h) => {
            let (note, key, who, word) = match h { Helper::Add { note, who } => (note, "add_helpers", who, "Helfer eingetragen"), Helper::Remove { note, who } => (note, "remove_helpers", who, "Helfer ausgetragen") };
            call("notes_change", json!({"notes": [note], key: who}))?;
            word.into()
        }
        Command::Rule(r) => {
            let line = |r: &Value| {
                let off = if r["enabled"] == false { "  (angehalten)" } else { "" };
                let problem = r["problem"].as_str().map(|p| format!("  Achtung: {p}")).unwrap_or_default();
                format!("{}  {}: {}{off}{problem}", s(&r["id"]), s(&r["when_text"]), s(&r["then_text"]))
            };
            match r {
                Rule::List { board } => list(&call("rule_list", json!({"board": board}))?["rules"], line, "Keine Regeln."),
                Rule::Add { board, when, column, tag, days, helpers, assign, color, add_tags, remove_tags, due_in, to, overwrite } => {
                    let when = match when { When::Created => "created", When::Column => "column", When::Done => "done", When::Tag => "tag", When::Overdue => "overdue", When::Soon => "soon", When::Resting => "resting" };
                    let then = json!({"assign": assign, "add_helpers": helpers, "color": color, "add_tags": add_tags, "remove_tags": remove_tags, "due_in": due_in, "column": to, "overwrite": overwrite});
                    line(&call("rule_create", json!({"board": board, "rule": {"when": when, "column": column, "tag": tag, "days": days, "then": then}}))?)
                }
                Rule::On { id } => line(&call("rule_update", json!({"id": id, "enabled": true}))?),
                Rule::Off { id } => line(&call("rule_update", json!({"id": id, "enabled": false}))?),
                Rule::Delete { id } => {
                    call("rule_delete", json!({"id": id}))?;
                    "Regel gelöscht".into()
                }
            }
        }
        Command::Poll(p) => match p {
            Poll::Start { board, title, dots, hidden } => {
                call("poll_start", json!({"board": board, "title": title, "dots": dots, "hidden": hidden}))?;
                "Abstimmung begonnen".into()
            }
            Poll::Vote { note, dots } => format!("Noch frei: {}", call("poll_vote", json!({"note": note, "dots": dots}))?["left"]),
            Poll::End { board } => list(&call("poll_end", json!({"board": board}))?["result"], |r| format!("{:>4}  {:>4}  {}", r["votes"], r["note"], s(&r["title"])), "Niemand hat abgestimmt."),
            Poll::Sort { board } => format!("Zettel an neuem Platz: {}", call("poll_sort", json!({"board": board}))?["moved"]),
            Poll::Clear { board } => {
                call("poll_clear", json!({"board": board}))?;
                "Abstimmung weggenommen".into()
            }
        },
        Command::Export { board, format, out } => {
            let format = match format { Format::Markdown => "markdown", Format::Json => "json" };
            let text = s(&call("board_export", json!({"board": board, "format": format}))?["content"]).to_owned();
            match out {
                Some(file) => {
                    std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
                    format!("„{board}“ steht in {}", file.display())
                }
                None => text,
            }
        }
        Command::Backups(Backups::List) => {
            let all = call("backup_list", json!({}))?;
            let error = all["error"].as_str().map(|e| format!("Fehler: {e}\n")).unwrap_or_default();
            format!("{error}{}\n{}", s(&all["folder"]), list(&all["files"], |f| format!("  {}  {} KB", s(&f["name"]), f["size"].as_i64().unwrap_or_default() / 1024), "  Noch keine Sicherung"))
        }
        Command::Backups(Backups::Now) => {
            call("backup_now", json!({}))?;
            "Die Sicherung läuft. Ob sie fertig ist, zeigt: pinboard backups list".into()
        }
        Command::Done { note } => {
            call("note_done", json!({"note": note}))?;
            format!("Zettel {note} ist erledigt")
        }
        Command::Reopen { note } => {
            call("note_done", json!({"note": note, "done": false}))?;
            format!("Zettel {note} ist wieder offen")
        }
        Command::ToBoard { note } => {
            call("note_to_board", json!({"note": note}))?;
            format!("Zettel {note} ist jetzt ein Board")
        }
        Command::Delete { notes, with_board } => {
            let (mut out, gone, left) = if let [note] = notes.as_slice() {
                let v = call("note_delete", json!({"note": note, "with_board": with_board}))?;
                (format!("Zettel {note} gelöscht. Mit undo kommt er zurück."), v["boards"].as_i64(), json!([v["left"]]))
            } else {
                let v = call("notes_delete", json!({"notes": notes, "with_boards": with_board}))?;
                (format!("{} Zettel gelöscht. Mit undo kommen sie zurück.", v["deleted"]), v["boards"].as_i64(), v["left"].clone())
            };
            if let Some(n @ 1..) = gone {
                out += &format!("\nIm Papierkorb: {n} {}", if n == 1 { "Board" } else { "Boards" });
            }
            for b in left.as_array().into_iter().flatten().filter(|b| !b.is_null()) {
                out += &format!("\nDas Board „{}“ bleibt ohne Zettel stehen. Mit delete-board kommt es in den Papierkorb.", s(&b["title"]));
            }
            out
        }
        Command::Image { note, file, cover } => {
            let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let name = file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            call("image_add", json!({"note": note, "name": name, "content_base64": base64::engine::general_purpose::STANDARD.encode(bytes), "cover": cover}))?;
            format!("Bild an Zettel {note} gehängt")
        }
        Command::Search { query } => {
            let hits = call("search", json!({"query": query}))?;
            let boards = list(&hits["boards"], |b| format!("Board  {}", s(&b["title"])), "");
            let notes = list(&hits["notes"], |n| format!("{}  ({})", note_line(n), s(&n["board"])), "");
            let text = [boards, notes].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
            if text.is_empty() { "Nichts gefunden".into() } else { text }
        }
        Command::Due { until } => {
            let due = call("due_list", json!({"until": until}))?;
            list(&due["notes"], |n| format!("{}  {:>4}  {}  ({})", when(n), n["id"].to_string(), s(&n["title"]), s(&n["board"])), "Nichts fällig")
        }
        Command::Calendar { from, to, board, mine } => {
            let from = from.unwrap_or_else(|| pinboard_core::util::day(0));
            let to = to.unwrap_or_else(|| pinboard_core::util::day(30));
            let all = call("calendar", json!({"from": from, "to": to, "board": board, "mine": mine}))?;
            list(&all["notes"], |n| format!("{}  {} {:>4}  {}  ({})", when(n), if n["done"] == true { "[x]" } else { "[ ]" }, n["id"].to_string(), s(&n["title"]), s(&n["board"])), "Nichts in diesem Zeitraum")
        }
        Command::Review { from, to, board, mine } => {
            let all = call("review", json!({"from": from, "to": to, "board": board, "mine": mine}))?;
            let part = |key: &str, title: &str| {
                let rows = list(&all[key]["notes"], |n| format!("  {:>4}  {}  ({}{})", n["id"].to_string(), s(&n["title"]), s(&n["board"]), n["due"].as_str().filter(|_| key != "done").map(|d| format!(", {d}")).unwrap_or_default()), "  nichts");
                format!("{title}: {}\n{rows}", all[key]["total"])
            };
            [format!("{} bis {}, {} neu", s(&all["from"]), s(&all["to"]), all["created"]["total"]), part("done", "Erledigt"), part("overdue", "Überfällig"), part("next", "In den nächsten sieben Tagen"), part("quiet", "Seit 30 Tagen unverändert")].join("\n\n")
        }
        Command::History { board } => {
            let h = call("history", json!({"board": board}))?;
            list(
                &h["changes"],
                |c| format!("{:>5}  {}  {} ({}): {}{}", c["id"].to_string(), s(&c["at"]), s(&c["account"]), s(&c["channel"]), s(&c["summary"]), if c["undone"] == true { "  [zurückgenommen]" } else { "" }),
                "Noch keine Änderungen",
            )
        }
        Command::Undo { board, change } => format!("Zurückgenommen: {}", s(&call("undo", json!({"board": board, "change": change}))?["undone"])),
        Command::Link { note, board } => {
            call("note_link_board", json!({"note": note, "board": board}))?;
            board.map_or_else(|| format!("Verweis von Zettel {note} gelöst"), |b| format!("Zettel {note} zeigt jetzt auf „{b}“"))
        }
        Command::Sync { note, kind, target, issue, connection, comments } => {
            let kind = match kind { LinkKind::Task => "task", LinkKind::Event => "event", LinkKind::Issue => "issue" };
            // A list made a moment ago shall be known.
            refresh(client)?;
            call("link_create", json!({"note": note, "kind": kind, "target": target, "issue": issue, "connection": connection, "comments": comments}))?;
            format!("Zettel {note} ist verknüpft, der Abgleich folgt gleich")
        }
        Command::SyncComments { link, off } => {
            call("link_comments", json!({"link": link, "comments": !off}))?;
            if off { "Kommentare bleiben jetzt hier".into() } else { "Kommentare gehen ab jetzt mit GitHub mit".into() }
        }
        Command::Unsync { link } => {
            call("link_remove", json!({"link": link}))?;
            "Verknüpfung gelöst".into()
        }
        Command::SyncNow => {
            call("sync_now", json!({}))?;
            "Der Abgleich läuft".into()
        }
        Command::Connect(Connect::List) => list(
            &call("connection_list", json!({}))?["connections"],
            |c| {
                let empty = Vec::new();
                let targets: Vec<&str> = c["targets"].as_array().unwrap_or(&empty).iter().map(|t| s(&t["name"])).collect();
                let state = match s(&c["state"]) { "ok" => targets.join(", "), "new" => "wird geprüft".into(), _ => format!("Fehler: {}", s(&c["error"])) };
                format!("{}  {}  {}\n    {state}", s(&c["id"]), s(&c["name"]), s(&c["username"]))
            },
            "Noch keine Verbindungen",
        ),
        Command::Connect(Connect::Nextcloud { url, username }) => {
            call("connection_create", json!({"kind": "nextcloud", "url": url, "username": username, "secret": read_line()?}))?;
            "Angelegt. Ob sie geht, zeigt gleich: pinboard connect list".into()
        }
        Command::Connect(Connect::Github { url }) => {
            call("connection_create", json!({"kind": "github", "url": url, "secret": read_line()?}))?;
            "Angelegt. Ob sie geht, zeigt gleich: pinboard connect list".into()
        }
        Command::Connect(Connect::Check { id }) => {
            call("connection_check", json!({"connection": id}))?;
            "Die Verbindung wird geprüft".into()
        }
        Command::Connect(Connect::Refresh) => {
            refresh(client)?;
            return run(client, Command::Connect(Connect::List));
        }
        Command::Connect(Connect::Remove { id }) => {
            call("connection_remove", json!({"connection": id}))?;
            "Verbindung entfernt. Was schon dort liegt, bleibt dort.".into()
        }
        Command::Repo(Repo::Set { board, repo, connection, create_issues, comments }) => {
            call("board_repo_set", json!({"board": board, "repo": repo, "connection": connection, "create_issues": create_issues, "comments": comments}))?;
            format!("„{board}“ ist mit {repo} verbunden")
        }
        Command::Repo(Repo::Remove { board }) => {
            call("board_repo_remove", json!({"board": board}))?;
            format!("„{board}“ ist mit keinem Repo mehr verbunden")
        }
        Command::Icons => list(&call("icon_list", json!({}))?["icons"], |i| format!("{:<22} {}", s(&i["name"]), s(&i["label"])), ""),
        Command::RenameBoard { board, title } => {
            call("board_update", json!({"board": board, "title": title}))?;
            format!("Das Board heißt jetzt „{title}“")
        }
        Command::DeleteBoard { board } => {
            call("board_delete", json!({"board": board}))?;
            format!("„{board}“ liegt im Papierkorb")
        }
        Command::Trash(Trash::List) => list(&call("board_trash", json!({}))?["boards"], |b| format!("{}  {}  gelöscht {}", s(&b["id"]), s(&b["title"]), s(&b["deleted_at"])), "Der Papierkorb ist leer"),
        Command::Trash(Trash::Restore { id }) => {
            call("board_restore", json!({"id": id}))?;
            "Board wiederhergestellt".into()
        }
        Command::Column(Column::Add { board, title, done }) => {
            call("column_create", json!({"board": board, "title": title, "marks_done": done}))?;
            format!("Spalte „{title}“ angelegt")
        }
        Command::Column(Column::Rename { board, column, title }) => {
            call("column_update", json!({"column": column_id(client, &board, &column)?, "title": title}))?;
            format!("Die Spalte heißt jetzt „{title}“")
        }
        Command::Column(Column::Done { board, column, off }) => {
            call("column_update", json!({"column": column_id(client, &board, &column)?, "marks_done": !off}))?;
            if off { "Die Spalte ist wieder eine gewöhnliche".into() } else { "Erledigte Zettel wandern jetzt in diese Spalte".into() }
        }
        Command::Column(Column::Limit { board, column, max }) => {
            call("column_update", json!({"column": column_id(client, &board, &column)?, "max_notes": max}))?;
            if max == 0 { format!("„{column}“ hat keine Höchstzahl mehr") } else { format!("„{column}“ soll höchstens {max} Zettel haben") }
        }
        Command::Column(Column::Delete { board, column }) => {
            call("column_delete", json!({"column": column_id(client, &board, &column)?}))?;
            format!("Spalte „{column}“ gelöscht. Ihre Zettel sind noch da.")
        }
        Command::Member(Member::List { board }) => {
            let all = call("member_list", json!({"board": board}))?;
            let line = |m: &Value| format!("{:<8} {}", s(&m["role"]), s(&m["name"]));
            let groups = list(&all["groups"], |g| format!("{}  (Gruppe, {} Mitglieder)", line(g), g["people"].as_array().map_or(0, Vec::len)), "");
            [groups, list(&all["members"], line, "")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n")
        }
        Command::Member(Member::Set { board, who, role, group }) => {
            let role = match role { Right::Read => "read", Right::Comment => "comment", Right::Edit => "edit", Right::Manage => "manage" };
            call("member_set", json!({"board": board, "account": (!group).then_some(&who), "group": group.then_some(&who), "role": role}))?;
            format!("{who} hat jetzt das Recht {role}")
        }
        Command::Member(Member::Remove { board, who, group }) => {
            call("member_remove", json!({"board": board, "account": (!group).then_some(&who), "group": group.then_some(&who)}))?;
            format!("Das Recht von {who} ist entfernt")
        }
        Command::Account(Account::List) => list(&call("account_list", json!({}))?["accounts"], |a| format!("{:<8} {}{}", s(&a["kind"]), s(&a["name"]), match (a["disabled"] == true, a["is_admin"] == true) { (true, _) => "  (gesperrt)", (_, true) => "  (Verwaltung)", _ => "" }), ""),
        Command::Account(Account::Edit { account, name, email, admin }) => {
            call("account_update", json!({"account": account, "name": name, "email": email, "is_admin": admin}))?;
            format!("{account} geändert")
        }
        Command::Account(Account::Password { account }) => {
            call("account_password", json!({"account": account, "password": read_line()?}))?;
            format!("Das Passwort von {account} ist neu gesetzt")
        }
        Command::Account(Account::Enable { account }) => {
            call("account_enable", json!({"account": account}))?;
            format!("{account} kann sich wieder anmelden")
        }
        Command::Group(Group::List) => list(
            &call("group_list", json!({}))?["groups"],
            |g| {
                let names: Vec<&str> = g["members"].as_array().map(|m| m.iter().map(|p| s(&p["name"])).collect()).unwrap_or_default();
                format!("{}{}: {}", s(&g["name"]), if g["external"] == true { " (Anmeldedienst)" } else { "" }, if names.is_empty() { "niemand".into() } else { names.join(", ") })
            },
            "Noch keine Gruppen",
        ),
        Command::Group(Group::Add { name }) => {
            call("group_create", json!({"name": name}))?;
            format!("Gruppe „{name}“ angelegt")
        }
        Command::Group(Group::Rename { group, name }) => {
            call("group_rename", json!({"group": group, "name": name}))?;
            format!("Die Gruppe heißt jetzt „{name}“")
        }
        Command::Group(Group::Delete { group }) => {
            call("group_delete", json!({"group": group}))?;
            format!("Gruppe „{group}“ gelöscht")
        }
        Command::Group(Group::Join { group, account }) => {
            call("group_member_add", json!({"group": group, "account": account}))?;
            format!("{account} gehört jetzt zu „{group}“")
        }
        Command::Group(Group::Leave { group, account }) => {
            call("group_member_remove", json!({"group": group, "account": account}))?;
            format!("{account} gehört nicht mehr zu „{group}“")
        }
        Command::Whoami => {
            let me = call("whoami", json!({}))?;
            let empty = Vec::new();
            let groups: Vec<&str> = me["groups"].as_array().unwrap_or(&empty).iter().map(s).collect();
            let mut text = format!("{}{} an {}", s(&me["name"]), if me["is_admin"] == true { " (Verwaltung)" } else { "" }, client.url);
            if !groups.is_empty() {
                text += &format!("\nGruppen: {}", groups.join(", "));
            }
            text
        }
        Command::Account(Account::Person { name, email, admin }) => {
            call("account_create", json!({"kind": "person", "name": name, "email": email, "password": read_line()?, "is_admin": admin}))?;
            format!("{name} kann sich jetzt anmelden")
        }
        Command::Account(Account::Service { name }) => {
            call("account_create", json!({"kind": "service", "name": name}))?;
            format!("Dienst „{name}“ angelegt. Ein Token gibt es mit: pinboard token create NAME --account \"{name}\"")
        }
        Command::Account(Account::Disable { account }) => {
            call("account_disable", json!({"account": account}))?;
            format!("{account} ist gesperrt")
        }
        Command::Token(Token::List) => list(&call("token_list", json!({}))?["tokens"], |t| format!("{}  {}  {}  {}", s(&t["id"]), s(&t["prefix"]), s(&t["account"]), s(&t["name"])), "Keine Token"),
        Command::Token(Token::Create { name, account }) => s(&call("token_create", json!({"name": name, "account": account}))?["token"]).to_owned(),
        Command::Token(Token::Revoke { id }) => {
            call("token_revoke", json!({"token": id}))?;
            "Token widerrufen".into()
        }
        Command::Password => {
            call("password_change", json!({"current": read_line()?, "new": read_line()?}))?;
            "Passwort geändert".into()
        }
        Command::Ops => OPS.iter().map(|o| format!("{:<18} {}", o.name, o.description)).collect::<Vec<_>>().join("\n"),
        Command::Call { op, args } => {
            let args: Value = serde_json::from_str(&args).map_err(|e| format!("Die Angaben sind kein gültiges JSON: {e}"))?;
            serde_json::to_string_pretty(&client.call(&op, &args)?).unwrap_or_default()
        }
    })
}
