//! The table of all operations. Every surface reads it: `/api/v1/<name>`,
//! the command line and the MCP tools. A new function starts here.

pub mod accounts;
pub mod boards;
pub mod notes;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::ctx::Ctx;
use crate::error::{CoreError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Read,
    Write,
    /// Removes something or takes access away.
    Destructive,
}

pub struct OpSpec {
    pub name: &'static str,
    pub kind: Kind,
    /// Takes or returns a password or token. Not offered over MCP, because
    /// everything there ends up in the context of a language model.
    pub secret: bool,
    pub description: &'static str,
    pub schema: fn() -> Value,
    pub run: fn(&Ctx, Value) -> Result<Value>,
}

/// No arguments.
#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Nothing {}

pub(crate) fn parse<A: DeserializeOwned>(args: Value) -> Result<A> {
    let args = if args.is_null() { Value::Object(serde_json::Map::new()) } else { args };
    serde_json::from_value(args).map_err(|e| CoreError::Invalid(format!("Angaben passen nicht: {e}")))
}

macro_rules! op {
    ($name:literal, $kind:ident, $args:ty, $run:path, $text:literal) => {
        op!($name, $kind, $args, $run, $text, false)
    };
    ($name:literal, $kind:ident, $args:ty, $run:path, $text:literal, $secret:literal) => {
        OpSpec {
            name: $name,
            kind: Kind::$kind,
            secret: $secret,
            description: $text,
            schema: || schemars::schema_for!($args).to_value(),
            run: |ctx, args| $run(ctx, parse::<$args>(args)?),
        }
    };
}

pub static OPS: &[OpSpec] = &[
    op!("board_list", Read, Nothing, boards::list, "Listet alle Boards, auf die du Zugriff hast, mit Fortschritt (done von total), deinem Recht und dem übergeordneten Board (parent_id)."),
    op!("board_get", Read, boards::GetArgs, boards::get, "Zeigt ein Board mit Spalten und allen Zetteln. board ist die Id oder der genaue Titel. Mit known_version kommt nur unchanged zurück, wenn sich nichts geändert hat."),
    op!("board_create", Write, boards::CreateArgs, boards::create, "Legt ein Board an. arrangement: mixed (Spalten und freie Zettel, Vorgabe), columns (nur Spalten) oder free (ohne Spalten). Ohne columns entstehen Offen, In Arbeit und Erledigt; eine leere Liste legt keine an. Mit parent entsteht auf diesem Board ein Zettel, der auf das neue Board zeigt."),
    op!("board_update", Write, boards::UpdateArgs, boards::update, "Ändert Titel oder Anordnung eines Boards. Beim Wechsel der Anordnung geht nichts verloren."),
    op!("board_delete", Destructive, boards::BoardArgs, boards::delete, "Legt ein Board in den Papierkorb. Braucht das Recht manage. Mit board_restore kommt es zurück."),
    op!("board_trash", Read, Nothing, boards::trash, "Listet gelöschte Boards, die du wiederherstellen darfst."),
    op!("board_restore", Write, boards::IdArgs, boards::restore, "Holt ein Board aus dem Papierkorb zurück (id aus board_trash)."),
    op!("column_create", Write, boards::ColumnCreateArgs, boards::column_create, "Legt eine Spalte an. marks_done=true macht sie zur Spalte für Erledigtes; davon gibt es höchstens eine je Board."),
    op!("column_update", Write, boards::ColumnUpdateArgs, boards::column_update, "Ändert Titel, Lage oder marks_done einer Spalte (column ist die Id)."),
    op!("column_delete", Destructive, boards::ColumnArgs, boards::column_delete, "Löscht eine Spalte. Ihre Zettel bleiben und liegen danach frei auf der Tafel."),
    op!("note_get", Read, notes::NoteArgs, notes::get, "Zeigt einen Zettel (note ist seine Nummer) mit Text, HTML-Fassung und Verlauf."),
    op!("note_create", Write, notes::CreateArgs, notes::create, "Legt einen Zettel an. body ist Markdown, „- [ ] Text“ wird zur Checkliste. column ist Id oder Titel einer Spalte; ohne column liegt der Zettel frei. due als JJJJ-MM-TT. color: yellow, blue, green, pink, white."),
    op!("note_update", Write, notes::UpdateArgs, notes::update, "Ändert Titel, Text, Farbe, Fälligkeit, Icon (icon: Name aus icon_list) oder Titelbild (cover: Id eines Bildes dieses Zettels). Nicht genannte Felder bleiben, ein leerer Text bei due, icon oder cover nimmt die Angabe weg."),
    op!("icon_list", Read, Nothing, notes::icon_list, "Listet die Icons, die ein Zettel tragen kann."),
    op!("note_move", Write, notes::MoveArgs, notes::mv, "Verschiebt einen Zettel: mit column in eine Spalte (before: Nummer des Zettels, vor dem er liegen soll), mit x und y frei auf die Tafel, mit board auf ein anderes Board. Landet er in der Spalte für Erledigtes, ist er erledigt."),
    op!("note_done", Write, notes::DoneArgs, notes::done, "Setzt einen Zettel auf erledigt oder mit done=false wieder auf offen. Gibt es eine Spalte für Erledigtes, wandert er dorthin und beim Öffnen wieder zurück."),
    op!("note_to_board", Write, notes::ToBoardArgs, notes::to_board, "Macht aus einem Zettel ein eigenes Board. Der Zettel bleibt und zeigt den Fortschritt. Die Rechte kommen vom bisherigen Board. columns wie bei board_create."),
    op!("note_link_board", Write, notes::LinkArgs, notes::link_board, "Lässt einen Zettel auf ein vorhandenes Board zeigen. Ohne board wird der Verweis gelöst; das Board bleibt."),
    op!("note_delete", Destructive, notes::NoteArgs, notes::delete, "Löscht einen Zettel. Mit undo kommt er zurück."),
    op!("image_add", Write, notes::ImageArgs, notes::image_add, "Hängt ein Bild an einen Zettel (PNG, JPEG, GIF oder WebP, höchstens 8 MB, Inhalt als Base64) und fügt es am Ende des Textes ein, mit cover=true als Titelbild oben auf dem Zettel."),
    op!("search", Read, notes::SearchArgs, notes::search, "Sucht in Titeln und Texten der Zettel und in den Titeln der Boards."),
    op!("due_list", Read, notes::DueArgs, notes::due_list, "Listet offene Zettel mit Fälligkeit bis zu einem Tag (until als JJJJ-MM-TT, Vorgabe heute in UTC), älteste zuerst."),
    op!("history", Read, boards::HistoryArgs, boards::history, "Zeigt den Verlauf eines Boards, neueste Änderung zuerst: wer, über welchen Weg, was."),
    op!("undo", Write, boards::UndoArgs, boards::undo, "Nimmt die letzte eigene Änderung auf einem Board zurück oder mit change eine bestimmte aus history. Geht nicht, wenn dieselben Zettel danach geändert wurden."),
    op!("member_list", Read, boards::BoardArgs, boards::members, "Zeigt, wer auf ein Board zugreifen darf."),
    op!("member_set", Write, boards::MemberArgs, boards::member_set, "Gibt einem Konto ein Recht auf ein Board: read, edit oder manage. account ist Id, Name oder E-Mail-Adresse. Braucht manage."),
    op!("member_remove", Destructive, boards::MemberRemoveArgs, boards::member_remove, "Nimmt einem Konto den Zugriff auf ein Board. Braucht manage."),
    op!("account_list", Read, Nothing, accounts::list, "Listet die Konten: Personen und Dienste (KI, Skripte)."),
    op!("account_create", Write, accounts::CreateArgs, accounts::create, "Legt ein Konto an, nur für die Verwaltung. kind person braucht E-Mail-Adresse und Passwort, kind service meldet sich nur mit Token an.", true),
    op!("account_disable", Destructive, accounts::AccountArgs, accounts::disable, "Sperrt ein Konto, nur für die Verwaltung. Sitzungen und Token gelten sofort nicht mehr."),
    op!("password_change", Write, accounts::PasswordArgs, accounts::password, "Ändert das eigene Passwort.", true),
    op!("token_create", Write, accounts::TokenArgs, accounts::token_create, "Erzeugt ein Token für das eigene Konto oder, als Verwaltung, für einen Dienst. Das Token erscheint nur einmal.", true),
    op!("token_list", Read, Nothing, accounts::token_list, "Listet Token mit Name, Anfang und letzter Nutzung. Die Verwaltung sieht auch die Token der Dienste."),
    op!("token_revoke", Destructive, accounts::TokenRevokeArgs, accounts::token_revoke, "Widerruft ein Token sofort."),
];

pub fn find(name: &str) -> Option<&'static OpSpec> {
    OPS.iter().find(|o| o.name == name)
}
