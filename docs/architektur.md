# Architektur

Ein Rust-Programm, eine SQLite-Datei. Kein weiterer Dienst.

| Crate | Aufgabe |
|---|---|
| `pinboard-core` | Datenmodell, Regeln, Rechte, Verlauf. Kennt weder HTTP noch MCP |
| `pinboard-web` | Seiten, Dateien der Oberfläche, Sitzungen, REST-API |
| `pinboard-mcp` | MCP über Streamable HTTP unter `/mcp` |
| `pinboard-app` | Das Programm `pinboard`: Server und Command Line |

## Eine Tabelle für alle Vorgänge

Jeder Vorgang steht einmal in `ops::OPS`: Name, Beschreibung, Schema der Angaben, Funktion. Daraus entstehen die REST-API (`POST /api/v1/<vorgang>`), die MCP-Werkzeuge und `pinboard call`. Die Web-Oberfläche nutzt dieselbe API. So kann keine Bedienung mehr oder weniger als die andere, und Rechte werden an genau einer Stelle geprüft.

Ausnahme: Konten anlegen, Token anlegen und Passwörter ändern sind als `secret` markiert und erscheinen nicht in MCP. Eine KI soll sich keine weiteren Zugänge verschaffen können. Die Beschreibung der API liegt unter `/api/openapi.json`.

## Verlauf und gleichzeitige Änderungen

Der Server ist maßgeblich. Jede Änderung läuft in einer Transaktion und legt den Stand davor und danach in `changes` ab. Rückgängig stellt den Stand davor wieder her und ist selbst ein Eintrag im Verlauf.

`boards.version` zählt bei jeder Änderung hoch, auch in den Elternboards. Die Oberfläche fragt alle vier Sekunden mit der bekannten Version nach und bekommt meist nur „unverändert“.

**Entscheidung für 0.1:** Änderungsprotokoll statt CRDT. Es ist einfacher, lässt sich nachvollziehen und reicht, solange alle mit dem Server verbunden sind. Ändern zwei Personen gleichzeitig denselben Text, gewinnt die spätere Änderung, die frühere steht im Verlauf. Für Apps, die offline arbeiten (Stufe 2), muss diese Entscheidung neu geprüft werden.

## Sicherheit

- Passwörter mit Argon2id, Token und Sitzungen nur als Prüfsumme gespeichert
- Keycloak über OpenID Connect mit Code, PKCE, `state` und `nonce`. Das ID-Token kommt direkt vom Dienst über HTTPS, unverschlüsselte Adressen werden abgelehnt
- Cookie `HttpOnly` und `SameSite`, bei HTTPS `Secure`. Schreibende Anfragen aus dem Browser prüfen die Herkunft
- Inhaltsrichtlinie ohne Skripte und Stile im Dokument, keine Dateien von fremden Servern
- Markdown wird auf dem Server zu bereinigtem HTML
- Wer ein Board nicht sehen darf, erfährt auch nicht, dass es existiert. Das gilt auch für die Verwaltung
- Container ohne Root und ohne Shell, Dateisystem nur lesbar bis auf `/data`

## Oberfläche

JavaScript-Module ohne Framework und ohne Build-Schritt, eingebettet ins Programm. Bausteine und Schriften kommen aus Toolwerk UI in der Fassung aus `toolwerk-ui.lock.json`. Sie liegen nicht im Repo, der Build prüft ihre Prüfsummen. Eigene Gestaltung gibt es nur für das, was Toolwerk UI nicht hat: Tafel, Zettel und Werkzeugleiste (`assets/board.css`).
