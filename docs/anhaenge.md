# Dateien anhängen

![Geöffneter Zettel mit zwei angehängten Dateien](bilder/anhaenge.png)

An jeden Zettel passen Dateien: Angebote, Pläne, Protokolle.

## Anhängen

- „Bild oder Datei“ im geöffneten Zettel drücken,
- Dateien in den geöffneten Zettel ziehen oder
- mit Strg oder Cmd und `V` einfügen.

Mehrere auf einmal gehen. Bilder in PNG, JPEG, GIF und WebP landen im Text und sind dort [zu sehen](zettel.md#bilder), alles andere steht als Liste darunter. Auf der Tafel zeigt eine Büroklammer, wie viele Dateien an einem Zettel hängen.

Eine Datei darf 25 MB groß sein, ein Zettel höchstens 50 haben.

## Öffnen und löschen

Ein Klick auf den Namen lädt die Datei herunter. Der Browser zeigt sie nie direkt auf der Seite des Pinboards an, damit eine fremde Datei dort nichts ausführen kann. Auf Viren prüft das Pinboard nicht.

Löschen geht über das Kreuz, „Rückgängig“ holt die Datei zurück. Deshalb bleibt ihr Inhalt in der Datenbank. Platz wird durch das Löschen also nicht frei.

## Wer sie sieht

Wer das Board sehen darf, darf die Dateien laden. Anhängen und löschen braucht das Recht „Bearbeiten“. Legst du einen Zettel auf ein anderes Board, gilt dessen Freigabe.

## Wo sie liegen

Dateien liegen in der Datenbank und sind damit in jeder [Sicherung](sicherung-und-export.md). Viele große Dateien machen auch jede Sicherung entsprechend groß. Kopierst du einen Zettel oder ein Board, wird der Inhalt nicht noch einmal gespeichert.

Mit Nextcloud und GitHub werden Dateien nicht abgeglichen. Beim Export liegen sie im Ordner `anhaenge`.

## Command Line und KI

```sh
pinboard file add 48 Angebot.pdf
pinboard note 48                        # zeigt auch die Ids der Dateien
pinboard file get <id> Angebot.pdf
pinboard file read <id>                 # Textdateien direkt ausgeben
pinboard file delete <id>
```

Über MCP hängt `file_add` eine Datei an. `file_get` liefert Textdateien bis 200 KB als Text, anderes bis 8 MB als Base64.
