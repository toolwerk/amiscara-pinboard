# Benachrichtigungen

![Die Glocke mit zwei neuen Nachrichten](bilder/glocke.png)

Die Glocke oben rechts zählt, was neu ist. Ein Klick auf eine Nachricht öffnet den Zettel. Wer einen Zettel öffnet, hat damit alles dazu gelesen.

| Anlass | Wer davon hört |
|---|---|
| Ein Zettel wird jemandem gegeben | die neue zuständige Person |
| Jemand wird als Helfer eingetragen | die Person |
| `@Name` in Kommentar oder Text | die Person oder alle aus der Gruppe |
| Neuer Kommentar | die zuständige Person, die Helfer und alle, die dort schon kommentiert haben |
| Ein Zettel ist fällig | die zuständige Person, sonst wer das Board angelegt hat. Ab 7 Uhr, einmal je Datum |
| Beiträge über einen [Mitmach-Link](mitmach-link.md) | wer den Link angelegt hat, einmal, bis es gelesen ist |
| [Erinnerung](erinnerungen.md) an eine Uhrzeit | die zuständige Person, sonst wer die Erinnerung eingestellt hat |

Was du selbst tust, meldet dir niemand. Verlierst du den Zugriff auf ein Board, verschwinden auch die Nachrichten dazu. Nach 90 Tagen werden Nachrichten gelöscht.

## Auch außerhalb der Seite

![Einstellungen für Browser, Mail und ntfy](bilder/benachrichtigungen.png)

Unter Einstellungen, Benachrichtigungen. Alles hier ist ausgeschaltet, bis du es einschaltest. Welche Anlässe per Mail und ntfy kommen, lässt sich einzeln wählen. „Probe schicken“ zeigt, ob der Weg funktioniert.

### Meldungen des Systems

Der Browser zeigt eine Meldung, solange das Pinboard irgendwo offen ist, du aber gerade woanders bist. Aus dem Hintergrund kann das bis zu einer Minute dauern. Die Seite muss dafür mit `https://` erreichbar sein.

### Rückblick am Montag

Auf Wunsch kommt montags eine Mail mit dem [Wochenrückblick](rueckblick.md). Sie lässt sich getrennt von den anderen Mails einschalten.

## Mail

Mails kommen gesammelt und nur für das, was nach zwei Minuten noch ungelesen ist. Wer gerade im Pinboard arbeitet, bekommt keine.

Den Mailserver richtet ein, wer den Server betreibt, in der `.env`:

```sh
PINBOARD_SMTP_HOST=mail.example.org
PINBOARD_SMTP_PORT=587
PINBOARD_SMTP_SECURITY=starttls
PINBOARD_SMTP_USER=pinboard@example.org
PINBOARD_SMTP_PASSWORD=…
PINBOARD_SMTP_FROM=Pinboard <pinboard@example.org>
```

| `PINBOARD_SMTP_SECURITY` | Bedeutung |
|---|---|
| `starttls` | Verschlüsselt nach dem Verbinden, meist Port 587. Ohne Verschlüsselung geht nichts hinaus |
| `tls` | Von Anfang an verschlüsselt, meist Port 465 |
| `none` | Unverschlüsselt. Nur für einen Mailserver auf demselben Rechner oder im eigenen Netz |

Damit die Links in den Mails stimmen, muss `PINBOARD_PUBLIC_URL` gesetzt sein.

### Aufs Handy mit ntfy

[ntfy](https://ntfy.sh) ist eine freie App für Android und iPhone, die Nachrichten zu einem „Thema“ anzeigt.

1. In der App ein Thema mit einem Namen abonnieren, den niemand errät.
2. Im Pinboard die Adresse eintragen, zum Beispiel `https://ntfy.sh/mein-langer-name-7f3k`.
3. „Probe schicken“.

Auf `ntfy.sh` kann jeder mitlesen, der den Namen kennt. In den Nachrichten stehen Titel, Board und der Anfang des Kommentars. Wer das nicht möchte, betreibt einen eigenen ntfy-Server und trägt ein Token für ein geschütztes Thema ein. Es wird verschlüsselt gespeichert und nicht wieder angezeigt.

## Wenn etwas nicht ankommt

Der letzte Fehler steht rot auf der Einstellungsseite. Nach einem Fehler macht der jeweilige Weg fünf Minuten Pause und versucht es dann wieder. Was älter als 24 Stunden ist, geht nicht mehr hinaus. In der Glocke steht es weiterhin.

## Command Line

```sh
pinboard inbox list
pinboard inbox read --note 48
pinboard notify show
pinboard notify set --mail true --kinds mention,due --test
pinboard notify set --ntfy https://ntfy.sh/mein-thema
```

Ein Dienst, etwa eine KI, liest seine Nachrichten mit `notification_list` über [MCP oder API](mcp-und-api.md).
