# MCP und API

Alles, was im Browser geht, geht auch hierüber: Es ist dieselbe Liste von Vorgängen mit denselben Rechten. Auch Rückgängig wirkt für alles, was eine KI getan hat.

## Ein eigener Zugang

1. Unter Einstellungen, [Dienste](verwaltung.md#dienste) einen Dienst anlegen, etwa „KI“, und ein Token dazu.
2. Die gewünschten Boards mit dem Dienst [teilen](zusammenarbeit.md). Andere sieht er nicht.

Oder unter „Mein Zugang“ ein Token für das eigene Konto anlegen. Dann arbeitet die KI mit allen deinen Rechten und unter deinem Namen.

## MCP

Streamable HTTP unter `/mcp`. In Claude Code:

```sh
claude mcp add --transport http pinboard https://pinboard.example.org/mcp --header "Authorization: Bearer pin_…"
```

Danach geht zum Beispiel „Was ist diese Woche fällig?“, „Leg die Punkte aus dem Protokoll als Zettel an und gib sie den Leuten“ oder „Fass die Kommentare zu Zettel 48 zusammen“.

Die Knöpfe direkt am Board beschreibt [KI am Board](ki.md).

Eine KI kann zuständig sein und mit `@KI` gerufen werden. Was sie zu tun hat, zeigen `assigned_list` und `notification_list`.

Konten, Token, Passwörter, Passkeys, der [zweite Faktor](zweiter-faktor.md), [Lese-Links](lese-link.md), [Mitmach-Links](mitmach-link.md), [Webhooks](webhooks.md), [Kalender-Abos](kalender-abo.md), die [Adresse für Mails](mail-ans-board.md), der Dienst für die [KI am Board](ki.md), Verbindungen und die Ziele von Benachrichtigungen lassen sich über MCP bewusst nicht einrichten. Eine KI soll sich keine weiteren Zugänge verschaffen können.

## API

Jeder Vorgang ist ein `POST` mit JSON:

```sh
curl https://pinboard.example.org/api/v1/note_create \
  -H "Authorization: Bearer pin_…" -H "Content-Type: application/json" \
  -d '{"board": "Gartenhaus", "title": "Dachpappe besorgen", "due": "2027-01-08", "assignee": "Berta Beispiel"}'
```

Dateien gehen auch ohne Base64: `POST /anhaenge/48?name=Angebot.pdf` mit dem Inhalt als `application/octet-stream` hängt eine an, `GET /anhaenge/<id>` lädt sie, beides mit demselben Token.

Soll ein Skript auf Änderungen reagieren, muss es nicht ständig nachfragen: Dafür gibt es [Webhooks](webhooks.md).

Fehler kommen mit passendem Statuscode und `{"error": {"code": "…", "message": "…"}}`. Boards und Konten lassen sich mit Id oder genauem Namen angeben.

Die vollständige Beschreibung (OpenAPI 3.1) liefert der Server unter `/api/openapi.json`. Kurz gelistet zeigt sie `pinboard ops`.
