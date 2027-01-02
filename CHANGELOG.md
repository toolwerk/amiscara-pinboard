# Changelog

Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), Versionen nach [Semantic Versioning](https://semver.org/lang/de/).

## [Unreleased]

## [0.18.1] - 2027-01-02

### Hinzugefügt

- Jedes Versions-Tag baut ein Image für amd64 und arm64 und legt es unter `ghcr.io/toolwerk/amiscara-pinboard` ab (#10)
- Im Image liegen die Lizenztexte aller enthaltenen Teile unter `/usr/share/licenses/pinboard`

## [0.18.0] - 2027-01-02

### Hinzugefügt

- Oberfläche auf Englisch: Seiten, Meldungen des Servers, Verlauf, Datum und Zahlen, dazu Mails, ntfy und der Wochenrückblick. Die Sprache folgt dem Browser und lässt sich unter Einstellungen, Darstellung festlegen (#12)
- Suchfeld und Diktat verstehen Englisch, wenn die Oberfläche englisch ist
- README und Handbuch auf Englisch, mit eigenen Bildern
- Die API antwortet mit `Accept-Language: en` auf Englisch

### Geändert

- Neue Boards bekommen ihre ersten Spalten in der Sprache der Person, die sie anlegt

## [0.17.0] - 2027-01-02

### Hinzugefügt

- Aufräumen: freie Zettel nebeneinander, nach Farbe, Schlagwort, Person oder Fälligkeit, für die Tafel, einen Bereich oder die Auswahl (#39)
- Runde mit Uhr, die alle sehen, und verdeckten Zetteln, die erst am Ende aufgedeckt werden (#40)
- Ein Zettel kann auf mehreren Boards hängen. Inhalt, Haken, Kommentare und Dateien sind überall gleich (#41)
- Eigene Felder je Board: Zahl, Text oder Auswahl. Zahlen mit Summe je Spalte und Board (#42)

## [0.16.0] - 2027-01-02

### Hinzugefügt

- KI am Board: einen Zettel in Aufgaben zerlegen, ein Board zusammenfassen, aus einem Text Zettel machen. Mit Claude oder jedem Dienst mit der Schnittstelle von OpenAI, auch im eigenen Netz. Pro Board erlaubt, immer nur als Vorschlag (#19)
- Mail ans Board: Mails an eine geheime Adresse werden Zettel, mit Anhängen, Antworten werden Kommentare. Das Pinboard holt sie aus einem Postfach ab und prüft den Absender (#21)
- Mehrere Zettel in einem Schritt anlegen: `notes_create` in MCP und API, `pinboard add-many`

## [0.15.0] - 2027-01-01

### Hinzugefügt

- Mitmach-Link: Leute ohne Konto schreiben Beiträge für ein Board, auch über einen Aushang mit QR-Code. Sie warten im Eingang, bis jemand sie freigibt, und landen auf Wunsch in einem Bereich oder einer Spalte (#27)
- Zeichnen auf der freien Tafel mit Stift, Textmarker und Radierer, mit Maus, Finger oder Stift. Striche gehen mit Bereichen mit und sind beim Präsentieren, Drucken, Exportieren und mit Lese-Link dabei (#33)

## [0.14.0] - 2027-01-01

### Geändert

- Termine und Aufgaben in Nextcloud gleichen auch die Uhrzeit ab, in beide Richtungen (#23)
- Ein Zettel, der ein Board ist, hinterlässt beim Löschen kein loses Board mehr: Das Pinboard fragt, ob es mit in den Papierkorb soll. Unterboards gehen mit und kommen zusammen zurück (#38)

### Hinzugefügt

- Fälligkeit mit Uhrzeit, und eine Erinnerung zur Uhrzeit oder bis zu 14 Tage vorher, in Glocke, Browser, Mail und ntfy (#23)
- Das Suchfeld versteht Uhrzeiten: „neu Abholen morgen um 15 Uhr“ (#23)
- Kalender-Abo: Zettel mit Datum im eigenen Kalender, für die eigenen Zettel, ein Board oder alle (#25)
- Zettel verblassen auf Wunsch, wenn lange nichts an ihnen geschieht (#15)
- Teilen vom Handy: Links, Texte, Fotos und PDFs aus anderen Apps werden Zettel (#17)
- `scripts/durchspielen.py` spielt die Oberfläche in Chromium, Firefox und WebKit durch (#8)
- Tests: Ein Haken in Nextcloud und ein neues GitHub-Issue lösen Regeln aus (#8)

### Behoben

- Firefox zeigte beim Verlassen einer Seite manchmal kurz „Der Server antwortet nicht“

## [0.13.1] - 2027-01-01

### Geändert

- Volle Boards sind um ein Vielfaches schneller, mit 5000 Zetteln gemessen (#9): Nicht sichtbare Zettel überspringt der Browser, nach einer Änderung wird nur neu gebaut, was sich geändert hat, und Boards gehen komprimiert über die Leitung
- Freie Zettel behalten ihre leichte Schräglage, auch wenn andere dazukommen oder verschwinden
- „Alles zeigen“ beginnt oben links, wenn die Tafel selbst bei 25 Prozent nicht ganz passt

### Hinzugefügt

- `scripts/messen.py` misst das Verhalten mit vielen Zetteln

## [0.13.0] - 2027-01-01

### Hinzugefügt

- Drucken und PDF: die Tafel auf 1 bis 9 Blättern, Zettel zum Ausschneiden oder eine Liste, auch für Gäste (#26)
- Webhooks pro Board, signiert nach Standard Webhooks, mit Wiederholung und Liste der letzten Zustellungen (#36)
- Zweiter Faktor für die Anmeldung mit Passwort, mit Notfallcodes und auf Wunsch Pflicht für alle (#37)
- Neue Variablen: `PINBOARD_WEBHOOK_HOSTS`, `PINBOARD_REQUIRE_SECOND_FACTOR`

### Geändert

- Ein von der Verwaltung oder auf dem Server neu gesetztes Passwort schaltet auch den zweiten Faktor aus

## [0.12.0] - 2027-01-01

### Hinzugefügt

- Höchstzahl pro Spalte: Oben steht „4 von 5“, zu viele fallen auf (#31)
- Regeln nach Zeit: überfällig, bald fällig oder zu lange in einer Spalte (#35)
- Recht „Kommentieren“ zwischen Lesen und Bearbeiten (#29)
- Helfer neben der zuständigen Person, auch in „Meine Zettel“, Filter, Kalender, Regeln, Import und Export (#28)

### Geändert

- Beim Import werden weitere Personen einer Karte zu Helfern, statt im Text zu stehen

## [0.11.0] - 2027-01-01

### Hinzugefügt

- Regeln pro Board: Kommt ein Zettel in eine Spalte, ist er neu, wird er erledigt oder bekommt er ein Schlagwort, folgen Zuständige, Fälligkeit, Spalte, Farbe oder Schlagworte von selbst
- Kopien, Vorlagen, Export und Import bringen die Regeln mit
- Neue Vorgänge: `rule_list`, `rule_create`, `rule_update`, `rule_delete`

## [0.10.0] - 2027-01-01

### Hinzugefügt

- Import aus dem eigenen Export (ZIP oder JSON), aus Trello und aus Nextcloud Deck
- Präsentieren: die Tafel im Vollbild, Bereich für Bereich oder Spalte für Spalte
- Abstimmen mit Punkten, auf Wunsch verdeckt, und die Zettel nach dem Ergebnis sortieren
- Neue Vorgänge: `board_import`, `poll_start`, `poll_vote`, `poll_end`, `poll_sort`, `poll_clear`

## [0.9.0] - 2027-01-01

### Hinzugefügt

- Kalender über alle Boards, als Monat und Woche. Ziehen ändert das Datum
- Wochenrückblick: erledigt, überfällig, als Nächstes und liegen geblieben, als Text kopierbar und auf Wunsch montags per Mail
- Das Suchfeld führt auch aus: Zettel anlegen und ändern, Seiten öffnen, Schalter umlegen
- Neue Vorgänge: `calendar`, `review`

## [0.8.0] - 2027-01-01

### Hinzugefügt

- Lese-Links: ein Board Leuten ohne Konto zeigen, mit Ablauf und auf Wunsch mit Kommentaren und Dateien
- Anmelden mit Passkey
- Neue Vorgänge: `read_link_list`, `read_link_create`, `read_link_delete`, `passkey_list`, `passkey_delete`

### Geändert

- Setzt die Verwaltung oder `reset-password` ein Passwort neu, werden auch die Passkeys des Kontos gelöscht

## [0.7.0] - 2027-01-01

### Hinzugefügt

- Pfeile zwischen Zetteln, mit Beschriftung. Sie gehen mit, wenn ein Zettel verschoben wird
- Benannte, farbige Bereiche auf der Tafel. Beim Verschieben kommt ihr Inhalt mit
- Dateien bis 25 MB an jedem Zettel, auch per Ziehen und Einfügen
- Kopien, Vorlagen und Export enthalten Pfeile, Bereiche und Dateien
- Neue Vorgänge: `arrow_create`, `arrow_update`, `arrow_delete`, `area_create`, `area_update`, `area_delete`, `file_add`, `file_get`, `file_delete`

### Geändert

- Meldungen unten haben einen deutlichen Kasten und sind auf der Tafel besser zu lesen

## [0.6.0] - 2027-01-01

### Hinzugefügt

- Schlagworte mit Vorschlägen, Suche mit `#`, Filter nach Schlagwort, Person und Farbe
- Mehrere Zettel auswählen (Strg oder Cmd, Umschalt, Rahmen ziehen) und gemeinsam ändern, verschieben oder löschen, mit einem Schritt zurück
- Archiv für Erledigtes, auf Wunsch räumt es sich nachts von selbst auf
- Wiederkehrende Zettel: täglich bis jährlich
- Boards als Vorlage, Boards und Zettel kopieren
- Mehrere Titel nacheinander diktieren
- Als App installierbar
- Neue Vorgänge: `notes_change`, `notes_delete`, `note_copy`, `tag_list`, `board_copy`, `board_archive`, `archive_list`

### Geändert

- Es steht immer nur die letzte Meldung unten, ältere verdecken nichts mehr
- Neue Boards bekommen auf der Tafel einen freien Platz

## [0.5.0] - 2027-01-01

### Hinzugefügt

- Zuständige Person pro Zettel, mit Gesicht auf der Tafel, und „Meine Zettel“ über alle Boards
- Kommentare mit Markdown, Diktat und `@Name` für Personen und Gruppen
- Kommentare gehen auf Wunsch mit GitHub mit, in beide Richtungen, für ein Issue oder ein ganzes Repo
- Benachrichtigungen: Glocke, Meldungen des Systems, Mail und ntfy. Anlässe sind Zuweisung, Erwähnung, Kommentar und Fälligkeit
- Sicherung jede Nacht im laufenden Betrieb, mit Verwaltungsseite, „Jetzt sichern“ und `pinboard backup`
- Export pro Board als ZIP mit Markdown, JSON und Bildern, auf der Command Line als Text
- Handbuch unter `docs/` mit einer Seite für jede Funktion, Bilder aus `scripts/bilder.py`
- Neue Vorgänge für API, MCP und Command Line: `assigned_list`, `comment_…`, `notification_…`, `notify_…`, `link_comments`, `board_export`, `backup_…`

### Geändert

- Am Handy bleibt „Schließen“ im geöffneten Zettel immer sichtbar
- Die Zeitzone ist einstellbar (`PINBOARD_TIMEZONE`, Vorgabe `Europe/Berlin`)

## [0.4.3] - 2026-12-31

### Hinzugefügt

- Auch den Text eines Zettels diktieren: Knopf „Text diktieren“ oder Taste `D` im offenen Zettel. Das Gesagte landet an der Schreibmarke, „neue Zeile“, „neuer Absatz“, „Punkt“ und „Komma“ werden zu Zeichen

## [0.4.2] - 2026-12-31

### Hinzugefügt

- Taste `D` auf dem Board: Titel sagen, nach der Pause entsteht der Zettel. Auch als Mikrofon in der Werkzeugleiste und am Handy
- Taste `N`: neuer Zettel nur mit Titel, ohne den großen Dialog
- Beide Tasten lassen sich unter Einstellungen, Darstellung abschalten

### Behoben

- Neue Zettel landen auf einem freien Platz im Ausschnitt statt übereinander
- Meldungen verdecken die Knöpfe am unteren Rand nicht mehr

## [0.4.1] - 2026-12-31

### Behoben

- Neue Kalender und Aufgabenlisten in Nextcloud und neue Repos bei GitHub erscheinen beim Verknüpfen von selbst, ohne die Verbindung von Hand neu zu prüfen

## [0.4.0] - 2026-12-31

### Hinzugefügt

- Live-Zusammenarbeit: Änderungen erscheinen sofort. Man sieht, wer auf der Tafel ist, wo die Mauszeiger sind und wer gerade an einem Text schreibt
- Schreiben zwei am selben Text, wird nichts überschrieben: Beide Fassungen stehen nebeneinander zur Auswahl
- Gruppen, hier angelegt oder aus Keycloak übernommen. Boards lassen sich mit Personen und Gruppen teilen
- Verwaltung im Browser für Personen, Gruppen und Dienste: anlegen, ändern, sperren und entsperren, Passwort neu setzen
- Jede neue Person bekommt eine eigene Übersicht
- Nextcloud: Zettel als Aufgabe, als ganztägiger Termin oder als beides, Abgleich in beide Richtungen
- GitHub: Zettel mit Issues verknüpfen oder ein ganzes Board mit einem Repo verbinden, Abgleich in beide Richtungen
- Boards als Baum zum Auf- und Zuklappen in der Navigation und in den Auswahldialogen
- Zettel im Browser mit einem vorhandenen Board verknüpfen und den Verweis wieder lösen
- Command Line: eigene Befehle für alle Vorgänge, darunter Spalten, Rechte, Gruppen, Konten, Token und Papierkorb. `pinboard whoami` zeigt das eigene Konto

### Geändert

- Am Handy sind Titelbilder höher und zeigen das ganze Bild im Format 16:9
- Heißen mehrere Boards gleich, ist mit dem Titel das eigene gemeint

### Hinweise

- Im Datenordner liegt neu die Datei `pinboard.key`. Sie gehört in jede Sicherung: Ohne sie sind die Zugänge zu Nextcloud und GitHub nicht mehr lesbar

## [0.1.4] - 2026-12-31

### Hinzugefügt

- Vollbild: nur die Tafel, ohne Menü und Kopfleiste

## [0.1.3] - 2026-12-31

### Hinzugefügt

- Tafel am Hintergrund anfassen und in alle Richtungen verschieben. Zettel und Spalten können auch links und oberhalb des bisherigen Randes liegen

### Geändert

- Das Muster des Untergrunds bewegt sich mit der Tafel
- „Alles zeigen“ rückt die Zettel in die Mitte

## [0.1.2] - 2026-12-31

### Hinzugefügt

- Zoom der Tafel von 25 bis 200 Prozent, mit „Alles zeigen“ und Strg oder Cmd plus Mausrad

### Geändert

- Endgültiges Logo: drei Spalten mit einem angehefteten Zettel

### Behoben

- Schräge Zettel wanderten bei jedem Verschieben um einen Pixel

## [0.1.1] - 2026-12-31

### Hinzugefügt

- Icon und Titelbild für jeden Zettel. Das Icon erscheint bei Boards auch im Menü
- Anmeldung über Keycloak oder einen anderen Dienst mit OpenID Connect, wahlweise
- Logo, vorläufig

### Behoben

- Zettel blieben nach einer schnellen Bewegung an der Maus hängen und verloren ihre Position

## [0.1.0] - 2026-12-31

### Hinzugefügt

- Boards, Zettel, Spalten und Unterboards mit Fortschritt „n von y erledigt“
- Anordnung pro Board: gemischt, nur Spalten, nur frei
- Erledigt-Haken mit automatischem Umzug in die Spalte für Erledigtes
- Konten, Dienste, Token und Rechte pro Board
- Verlauf und Rückgängig
- Web-Oberfläche, Command Line, REST-API und MCP über dieselben Vorgänge
- Docker-Image ohne Root, ein Volume, Einrichtung im Browser
