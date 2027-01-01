# Webhooks

![Zwei Webhooks eines Boards mit ihren letzten Zustellungen](bilder/webhooks.png)

Ein Webhook meldet Änderungen eines Boards an einen anderen Dienst, im selben Moment, ohne dass der nachfragen muss. So schaltet ein erledigter Zettel in Node-RED eine Lampe aus oder landet über n8n in einer Tabelle.

## Anlegen

![Formular mit Name, Adresse und Ereignissen](bilder/webhook-anlegen.png)

Board-Optionen, „Webhooks“, „Webhook anlegen“. Das darf, wer das Board verwaltet.

1. Name und Adresse eintragen und die Ereignisse wählen.
2. Das **Geheimnis** kopieren. Es erscheint nur einmal. Damit prüft die Gegenseite, dass eine Meldung wirklich von deinem Pinboard kommt.
3. „Weiter und Probe senden“ zeigt sofort, ob es klappt.

Ein Board hat höchstens zehn Webhooks. Sie gelten nur für dieses Board, Unterboards brauchen eigene.

## Ereignisse

| Ereignis | Wann |
|---|---|
| `note.created` | Ein Zettel ist neu auf dem Board, auch wenn er von einem anderen kommt |
| `note.changed` | Titel, Text, Farbe, Fälligkeit, Zuständige, Helfer oder Schlagworte sind anders |
| `note.moved` | Er liegt in einer anderen Spalte, an einem anderen Platz oder auf einem anderen Board |
| `note.done`, `note.reopened` | Erledigt oder wieder geöffnet |
| `note.deleted` | Gelöscht |
| `comment.created` | Jemand hat kommentiert |
| `board.changed` | Alles andere: Spalten, Regeln, Rechte, Name |
| `test` | Eine Probe |

Es zählt, was geschehen ist, nicht auf welchem Weg. Ein Haken im Browser, `pinboard done`, eine KI, eine [Regel](regeln.md) und der Abgleich mit Nextcloud lösen dasselbe aus. Punkte einer [Abstimmung](abstimmen.md) werden nie gemeldet.

## Was ankommt

Ein `POST` mit JSON:

```json
{
  "type": "note.done",
  "events": ["note.done", "note.moved"],
  "timestamp": "2027-01-08T09:30:00Z",
  "change": 512,
  "server": "https://pinboard.example.org",
  "board": {"id": "…", "title": "Gartenhaus"},
  "account": {"name": "Berta Beispiel", "kind": "person"},
  "channel": "web",
  "summary": "„Holz bestellen“ erledigt",
  "notes": [{"id": 48, "title": "Holz bestellen", "events": ["note.done", "note.moved"], "done": true,
             "due": "2027-01-08", "column": "Erledigt", "assignee": "Berta Beispiel", "tags": ["Einkauf"],
             "path": "/board/…?zettel=48"}],
  "more_notes": 0
}
```

- Eine Änderung ergibt **eine Meldung**, auch wenn sie mehrere Zettel betrifft. `type` ist das erste Ereignis, `events` nennt alle.
- Höchstens 50 Zettel stehen einzeln darin, `more_notes` zählt den Rest.
- Der Text eines Zettels fehlt absichtlich. Wer ihn braucht, holt ihn mit einem Token über die [API](mcp-und-api.md) (`note_get`).
- Bei `comment.created` kommt `comment` mit dem Text des Kommentars dazu.
- `server` ist `PINBOARD_PUBLIC_URL`, wenn sie gesetzt ist.

## Die Signatur prüfen

Die Kopfzeilen folgen [Standard Webhooks](https://www.standardwebhooks.com/), fertige Bibliotheken gibt es dort für viele Sprachen.

| Kopfzeile | Inhalt |
|---|---|
| `webhook-id` | Kennung der Meldung, bei jedem Versuch dieselbe |
| `webhook-timestamp` | Sekunden seit 1970 |
| `webhook-signature` | `v1,` und die Signatur in Base64 |

Die Signatur ist HMAC-SHA256 über `id.timestamp.body`. Der Schlüssel ist das Geheimnis ohne `whsec_`, aus Base64 gelesen. In Python:

```python
import base64, hashlib, hmac

def echt(geheimnis, kopf, body):
    schluessel = base64.b64decode(geheimnis.removeprefix("whsec_"))
    text = f"{kopf['webhook-id']}.{kopf['webhook-timestamp']}.".encode() + body
    soll = base64.b64encode(hmac.new(schluessel, text, hashlib.sha256).digest()).decode()
    return hmac.compare_digest("v1," + soll, kopf["webhook-signature"])
```

Lehne auch Meldungen ab, deren Zeit mehr als fünf Minuten abweicht, und merk dir die `webhook-id`: Geht die Antwort verloren, kommt dieselbe Meldung noch einmal.

## Wenn es nicht klappt

Als angekommen gilt eine Antwort mit Status 200 bis 299 innerhalb von zehn Sekunden. Sonst versucht es das Pinboard nach 30 Sekunden, 5 und 30 Minuten, 2, 6 und 12 Stunden noch einmal. Danach gibt es diese Meldung auf. Nach drei aufgegebenen Meldungen hintereinander hält der Webhook an. Im Dialog siehst du die letzten zehn Zustellungen samt Grund und schaltest ihn dort wieder ein.

Die Reihenfolge ist nicht garantiert: Eine Meldung, die wiederholt wird, kann nach einer jüngeren ankommen. `change` zählt hoch.

## Dienste im eigenen Netz

Ins Internet gehen Webhooks nur mit `https://`. Adressen im eigenen Netz sind gesperrt, sonst könnte jede Person mit einem Board den Server auf Geräte zugreifen lassen, die sie selbst nicht erreicht. Läuft n8n bei dir zu Hause, gib den Rechner in der `.env` frei:

```sh
PINBOARD_WEBHOOK_HOSTS=n8n.lan,192.168.1.20
```

Es zählt der Name genau so, wie er in der Adresse steht, ohne Port. Für diese Rechner geht auch `http://`. Umleitungen werden nie verfolgt.

## Gut zu wissen

- Ein Webhook läuft unter dem Namen dessen, der ihn angelegt oder zuletzt geändert hat. Verwaltet diese Person das Board nicht mehr, ruht er, bis ihn jemand anderes öffnet und speichert.
- Adresse und Geheimnis liegen verschlüsselt in der Datenbank. Kopien, Vorlagen und Export enthalten keine Webhooks.
- Anlegen und Löschen stehen im Verlauf, lassen sich aber nicht zurücknehmen.

## Command Line

```sh
pinboard hook add Gartenhaus n8n https://n8n.example.org/webhook/abc --events note.created,note.done
pinboard hook list Gartenhaus
pinboard hook test ID
pinboard hook off ID           # anhalten, on schaltet ihn wieder ein
pinboard hook delete ID
```

Über MCP kann eine KI Webhooks auflisten, proben und löschen, aber keine anlegen oder ändern und keine vollständigen Adressen sehen.
