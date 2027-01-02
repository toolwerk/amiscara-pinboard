# Einrichten und aktualisieren

Das Pinboard ist ein Container mit einer SQLite-Datei. Es braucht keine weitere Datenbank.

## Starten

Es gibt noch kein fertiges Image zum Herunterladen, der Container wird selbst gebaut. Nötig sind Docker mit Compose und Zugriff auf `toolwerk/toolwerk-ui`.

```sh
git clone https://github.com/toolwerk/amiscara-pinboard
cd amiscara-pinboard
scripts/toolwerk-dist.sh     # holt die Oberflächen-Bausteine
cp .env.example .env         # Adresse und Port anpassen
docker compose up -d --build
```

Ist Port 8080 schon belegt, in der `.env` bei `PINBOARD_PORT` einen anderen eintragen.

## Das erste Konto

![Formular für das erste Konto](bilder/einrichten.png)

`http://localhost:8080` öffnen und das erste Konto anlegen. Es gehört zur Verwaltung. Das am besten sofort erledigen: Bis dahin kann es jeder tun, der die Adresse erreicht. Weitere Personen legt danach die [Verwaltung](verwaltung.md) an.

## Hinter einem Reverse Proxy

`PINBOARD_PUBLIC_URL` auf die öffentliche Adresse setzen, zum Beispiel `https://pinboard.example.org`. Mit `https://` wird das Anmelde-Cookie nur verschlüsselt gesendet. Die Adresse steht auch in den Links von Mails und ntfy.

HTTPS ist nötig für [Diktat](diktat.md), [Passkeys](passkey.md) und Systemmeldungen des Browsers. Für die Live-Zusammenarbeit darf der Proxy Antworten unter `/api/live` nicht sammeln. Mit nginx, Caddy und Traefik ist dafür nichts einzustellen. Damit sich [Dateien](anhaenge.md) bis 25 MB anhängen lassen, muss der Proxy so große Anfragen annehmen, bei nginx mit `client_max_body_size 30m;`. HTTP/2 ist zu empfehlen, sonst hält ein Browser höchstens sechs Verbindungen zugleich offen.

## Variablen

| Variable | Bedeutung | Vorgabe |
|---|---|---|
| `PINBOARD_PUBLIC_URL` | Öffentliche Adresse, nötig für Mails und [Passkeys](passkey.md) | leer |
| `PINBOARD_PORT` | Port auf dem Host, nur in `compose.yaml` | `8080` |
| `PINBOARD_LISTEN` | Adresse und Port im Container | `0.0.0.0:8080` |
| `PINBOARD_DATA` | Ordner für die Daten | `/data` |
| `PINBOARD_LOG` | `error`, `warn`, `info` oder `debug` | `info` |
| `PINBOARD_LOG_FORMAT` | `text` oder `json` | `text` |
| `PINBOARD_TIMEZONE` | Zeitzone für [Uhrzeiten](erinnerungen.md), „morgens“ und „nachts“ | `Europe/Berlin` |
| `PINBOARD_REQUIRE_SECOND_FACTOR` | `true`: Wer sich mit Passwort anmeldet, braucht einen [zweiten Faktor](zweiter-faktor.md) | `false` |
| `PINBOARD_WEBHOOK_HOSTS` | Rechner im eigenen Netz, an die [Webhooks](webhooks.md#dienste-im-eigenen-netz) gehen dürfen, mit Komma getrennt | leer |
| `PINBOARD_BACKUP_…` | [Sicherung](sicherung-und-export.md) | jede Nacht, 14 Stück |
| `PINBOARD_SMTP_…` | [Mail](benachrichtigungen.md#mail) | aus |
| `PINBOARD_IMAP_…`, `PINBOARD_MAIL_…` | [Mail ans Board](mail-ans-board.md#das-postfach-einrichten) | aus |
| `PINBOARD_OIDC_…` | [Keycloak](keycloak.md) | aus |

Die [KI am Board](ki.md#einen-dienst-einrichten) braucht keine Variable, sie wird im Browser eingerichtet.

## Neue Version einspielen

```sh
git pull
scripts/toolwerk-dist.sh
docker compose up -d --build
```

Die Daten bleiben. Die Datenbank wird beim Start angepasst, ein Weg zurück zur älteren Version führt danach nur über eine [Sicherung](sicherung-und-export.md). Vor einem größeren Sprung deshalb unter Einstellungen, Sicherung „Jetzt sichern“ drücken.

## Passwort vergessen

Die Verwaltung setzt es unter Einstellungen, Personen neu. Hat niemand mehr Zugang, geht es auf dem Server:

```sh
echo 'das-neue-passwort' | docker compose exec -T pinboard pinboard reset-password name@example.org
```

Beides löscht auch Passkeys und den [zweiten Faktor](zweiter-faktor.md) der Person.
