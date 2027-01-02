# Mail ans Board

![Die Adresse eines Boards im Dialog Teilen](bilder/mail-ans-board.png)

Eine Mail an die Adresse des Boards wird ein Zettel. Weiterleiten genügt: das Angebot, die Anfrage, das Foto vom Handy.

- Der Betreff wird der Titel, ohne „WG:“, „AW:“ und „Re:“. Der Text wird der Text.
- Bilder bis 8 MB erscheinen im Text, alles andere hängt als [Datei](anhaenge.md) am Zettel, bis 25 MB je Datei und 20 Stück.
- Der Zettel kommt in die erste Spalte, ohne Spalten frei auf die Tafel. [Regeln](regeln.md) gelten wie bei jedem neuen Zettel.
- Eine Antwort auf dieselbe Mail wird ein [Kommentar](zustaendige-und-kommentare.md) an ihrem Zettel, ohne den zitierten Teil.
- Im [Verlauf](boards.md#verlauf-und-rückgängig) steht „per Mail“, und „Rückgängig“ nimmt den Zettel zurück.

## Eine Adresse anlegen

Auf dem Board „Teilen“, ganz unten „Mail ans Board“, „Adresse anlegen“. Das darf, wer das Board verwaltet. Fehlt der Abschnitt, hat der Server noch [kein Postfach](#das-postfach-einrichten).

Die Adresse enthält ein zufälliges Stück und lässt sich nicht erraten. Ist sie in falsche Hände geraten, gibt „Neue Adresse“ dem Board eine andere, und die alte gilt sofort nicht mehr.

## Wer schreiben darf

**Nur Leute mit Konto** ist die Vorgabe. Angenommen wird eine Mail, wenn

1. die Adresse stimmt,
2. der Absender die E-Mail-Adresse eines Kontos ist, das dieses Board bearbeiten darf, und
3. der eigene Mailserver bestätigt hat, dass sie wirklich von dort kommt.

Der Zettel gehört dann dieser Person, als hätte sie ihn selbst angelegt.

**Auch Leute ohne Konto:** Mit diesem Häkchen reicht es, die Adresse zu kennen. Solche Zettel tragen das Schlagwort „Mail“ und nennen den Absender, auf Wunsch sortiert sie also eine Regel. Ist der Absender nicht bestätigt, steht das dabei. Ein `@Name` benachrichtigt niemanden.

Automatische Antworten wie „Ich bin im Urlaub“ nimmt das Pinboard nie an. Je Board werden es höchstens 60 Mails in der Stunde.

## Was abgewiesen wurde

![Das Postfach in den Einstellungen mit einer abgewiesenen Mail](bilder/postfach.png)

Die Verwaltung sieht unter Einstellungen, „Postfach“, wann zuletzt abgerufen wurde und was nicht ankam, jeweils mit Grund. Die Absender bekommen keine Antwort, sonst ließe sich das Pinboard benutzen, um andere mit Mails zu überschütten.

## Das Postfach einrichten

Das Pinboard ist kein Mailserver. Es holt die Mails jede Minute aus einem Postfach ab, das es schon gibt, über IMAP. Von außen erreichbar sein muss es dafür nicht.

Nimm ein **eigenes Postfach** nur für das Pinboard, denn der Ordner wird geleert: Übernommene Mails wandern nach „Abgelegt“, abgewiesene nach „Abgewiesen“. Gelöscht wird nichts.

Ein Postfach reicht für alle Boards. Es muss eine der beiden Arten von Adressen annehmen:

- **Mit Plus:** `pinboard+k7m2x9qd4hfe@example.org` kommt bei `pinboard@example.org` an. Das können viele Anbieter von selbst.
- **Ganze Domain** (Catch-all): Alles an `…@board.example.org` landet in einem Postfach.

| Variable | Bedeutung | Vorgabe |
|---|---|---|
| `PINBOARD_IMAP_HOST` | Rechner mit dem Postfach, leer: keine Mails | leer |
| `PINBOARD_IMAP_PORT` | | `993` |
| `PINBOARD_IMAP_SECURITY` | `tls`, `starttls` (meist Port 143) oder `none` | `tls` |
| `PINBOARD_IMAP_USER`, `PINBOARD_IMAP_PASSWORD` | Anmeldung | leer |
| `PINBOARD_IMAP_FOLDER` | Ordner, der geleert wird | `INBOX` |
| `PINBOARD_MAIL_ADDRESS` | `pinboard@example.org` oder `*@board.example.org` | leer |
| `PINBOARD_MAIL_AUTHSERV` | Name des eigenen Mailservers in seinen Prüfungen | leer |

Das Zertifikat des Mailservers muss von einer öffentlichen Stelle stammen.

### Echte Absender

Einen Absender kann jeder in eine Mail schreiben. Mailserver prüfen deshalb mit DKIM und DMARC, ob sie wirklich aus dieser Domain kommt, und schreiben das Ergebnis in die Kopfzeile `Authentication-Results`. Auch die könnte jemand fälschen. Darum glaubt das Pinboard nur der obersten und nur, wenn sie den Namen trägt, der in `PINBOARD_MAIL_AUTHSERV` steht.

So findest du den Namen: Schick dir selbst eine Mail in das Postfach und sieh dir ihre Kopfzeilen an. In `Authentication-Results: mx.example.org; dmarc=pass …` ist es `mx.example.org`. Oder lass die Variable zunächst leer: Unter „Abgewiesene Mails“ steht dann, welchen Namen die Mail nennt.

Schreibt dein Mailserver keine solche Zeile, geht nur die Einstellung „Auch Leute ohne Konto“.

## Command Line

```sh
pinboard mail on Dorffest            # legt eine Adresse an und zeigt sie
pinboard mail on Dorffest --open     # auch für Leute ohne Konto
pinboard mail address Dorffest
pinboard mail renew Dorffest
pinboard mail off Dorffest
pinboard mail fetch                  # sofort abrufen
pinboard mail refused                # was abgewiesen wurde
```

Über MCP sieht eine KI, ob ein Board eine Adresse hat, aber nicht, wie sie lautet, und sie kann keine anlegen.
