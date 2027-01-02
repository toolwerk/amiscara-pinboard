# Amiscara Pinboard

**Deutsch** · [English](README.en.md)

Kanban-Board und Notizzettel auf einer großen Tafel. Zettel hängen frei oder stecken in Spalten, und jeder Zettel kann selbst wieder ein Board sein. Läuft als ein Docker-Container auf dem eigenen Server. Alles, was mit der Maus geht, geht auch per Command Line und MCP.

![Board mit drei Spalten, freien Zetteln und einem Unterboard](docs/bilder/board-hell.png)

**Stand:** Version 0.18.1. Alles im Einzelnen erklärt das [Handbuch](docs/README.md), was noch kommt, steht im [Umsetzungsplan](docs/umsetzungsplan.md).

## Was es kann

**Tafel und Zettel**

- [Anordnung pro Board](docs/boards.md): gemischt, nur Spalten oder nur frei. Zoom, Vollbild, in alle Richtungen verschieben
- [Zettel](docs/zettel.md) mit Markdown, Checklisten, Bildern, Farbe, Icon und Erledigt-Haken
- [Fälligkeit mit Uhrzeit und Erinnerung](docs/erinnerungen.md)
- [Pfeile zwischen Zetteln und benannte Bereiche](docs/pfeile-und-bereiche.md) auf der freien Tafel
- [Zeichnen](docs/zeichnen.md) mit Maus, Finger oder Stift, auch über Zettel hinweg
- [Dateien](docs/anhaenge.md) an jedem Zettel
- Jeder Zettel kann [selbst ein Board sein](docs/boards.md#boards-in-boards) und zeigt dann „n von y erledigt“
- [Ein Zettel auf mehreren Boards](docs/mehrere-boards.md): beim Projekt und im Wochenplan, Inhalt und Haken überall gleich
- [Eigene Felder](docs/felder.md) wie Betrag oder Stunden, mit Summe je Spalte und Board
- [Aufräumen per Knopf](docs/aufraeumen.md): nebeneinander, nach Farbe, Schlagwort, Person oder Fälligkeit
- [Schlagworte, Filter, Mehrfachauswahl und Archiv](docs/viele-zettel.md) für volle Tafeln, und [was liegen bleibt, verblasst](docs/viele-zettel.md#verblassen)
- [Vorlagen und Zettel, die wiederkommen](docs/vorlagen-und-wiederholung.md)
- [Kalender](docs/kalender.md) über alle Boards, [im eigenen Kalender abonnierbar](docs/kalender-abo.md), und [Wochenrückblick](docs/rueckblick.md), auch montags per Mail
- [Regeln pro Board](docs/regeln.md): „Kommt ein Zettel in ‚In Arbeit‘, wird zuständig, wer ihn bewegt“, auch nach Zeit: „Drei Tage überfällig, dann rosa“
- [Runde mit Uhr und verdeckten Zetteln](docs/workshop.md): erst schreiben alle für sich, dann wird aufgedeckt
- [Abstimmen mit Punkten](docs/abstimmen.md) und die Zettel nach dem Ergebnis ordnen
- [Präsentieren](docs/praesentieren.md): die Tafel am Beamer, Bereich für Bereich
- [Drucken und PDF](docs/drucken.md): die Tafel zum Aushängen, Zettel zum Ausschneiden oder eine Liste
- [Import](docs/import.md) aus Trello, Nextcloud Deck und anderen Pinboards
- [Suchfeld, das auch ausführt](docs/befehlsleiste.md): `neu Lampe tauschen morgen #Technik`
- [Vom Handy teilen](docs/teilen-vom-handy.md): Link, Text oder Foto aus einer anderen App wird ein Zettel
- [Diktieren](docs/diktat.md): Taste `D` drücken, Titel sagen, fertig
- [Verlauf](docs/boards.md#verlauf-und-rückgängig) mit Rückgängig für jede Änderung, egal woher sie kam

**Im Team**

- [Mehrere Personen gleichzeitig](docs/zusammenarbeit.md) auf einer Tafel, mit Mauszeigern und Schutz vor gegenseitigem Überschreiben
- Boards mit Personen und Gruppen teilen: Lesen, Kommentieren, Bearbeiten, Verwalten
- [Lese-Link](docs/lese-link.md): ein Board Leuten ohne Konto zeigen
- [Mitmach-Link](docs/mitmach-link.md): Leute ohne Konto tragen etwas bei, über Adresse oder QR-Code, mit Freigabe
- [Mail ans Board](docs/mail-ans-board.md): weitergeleitete Mails werden Zettel, mit Anhängen
- [Zuständige Person, Helfer, „Meine Zettel“ und Kommentare](docs/zustaendige-und-kommentare.md) mit `@Name`
- [Benachrichtigungen](docs/benachrichtigungen.md) mit Glocke, im Browser, per Mail oder mit ntfy aufs Handy

**Verbunden**

- [Nextcloud](docs/verbindungen.md#nextcloud): Zettel als Aufgabe oder Termin, in beide Richtungen
- [GitHub](docs/verbindungen.md#github): Zettel als Issue samt Kommentaren, oder ein ganzes Board mit einem Repo
- [KI am Board](docs/ki.md): Zettel in Aufgaben zerlegen, Boards zusammenfassen, aus einem Protokoll Zettel machen. Mit Claude oder einem Modell im eigenen Netz, pro Board erlaubt, immer nur als Vorschlag
- [Webhooks](docs/webhooks.md): jede Änderung sofort an n8n, Node-RED oder ein eigenes Skript
- [Command Line](docs/command-line.md), [MCP und API](docs/mcp-und-api.md): alles, was mit der Maus geht, mit eigenen Zugängen für KI und Skripte

**Betrieb**

- [Personen, Gruppen und Dienste](docs/verwaltung.md) im Browser verwalten, Anmeldung mit Passwort und [zweitem Faktor](docs/zweiter-faktor.md), [Passkey](docs/passkey.md) oder über [Keycloak](docs/keycloak.md)
- [Sicherung jede Nacht](docs/sicherung-und-export.md), Export pro Board als Markdown und JSON
- [Hell und dunkel](docs/darstellung.md), Akzentfarbe, Untergrund und Muster wählbar, [Deutsch und Englisch](docs/darstellung.md#sprache) je Person, [als App installierbar](docs/als-app.md)

| Ein Zettel mit Kommentaren und Verknüpfungen | Meine Zettel |
|---|---|
| ![Geöffneter Zettel mit Checkliste, Kommentaren, Aufgabe und Termin](docs/bilder/zettel.png) | ![Alle offenen Zettel einer Person, nach Fälligkeit](docs/bilder/meine-zettel.png) |
| **Diktieren** | **Benachrichtigungen** |
| ![Geöffneter Zettel, dessen Text gerade diktiert wird](docs/bilder/diktat.png) | ![Die Glocke mit neuen Nachrichten](docs/bilder/glocke.png) |
| **Mehrere Zettel auf einmal** | **Filtern** |
| ![Drei ausgewählte Zettel mit der Leiste für gemeinsame Änderungen](docs/bilder/auswahl.png) | ![Board, gefiltert nach einem Schlagwort](docs/bilder/filter.png) |
| **Kalender** | **Suchen und ausführen** |
| ![Monatsansicht mit Zetteln aus allen Boards](docs/bilder/kalender.png) | ![Das Suchfeld legt einen Zettel mit Datum und Schlagwort an](docs/bilder/befehlsleiste.png) |
| **Pfeile und Bereiche** | **Dateien am Zettel** |
| ![Tafel mit zwei benannten Bereichen und Zetteln, die Pfeile verbinden](docs/bilder/pfeile.png) | ![Geöffneter Zettel mit zwei angehängten Dateien](docs/bilder/anhaenge.png) |
| **Abstimmen** | **Präsentieren** |
| ![Board mit laufender Abstimmung, auf einigen Zetteln kleben Punkte](docs/bilder/abstimmen.png) | ![Ein Bereich füllt den Bildschirm](docs/bilder/praesentieren.png) |
| **Regeln pro Board** | **Import** |
| ![Vier Regeln eines Boards](docs/bilder/regeln.png) | ![Dialog zum Importieren aus Pinboard, Trello und Nextcloud Deck](docs/bilder/import.png) |
| **Mitmachen ohne Konto** | **Zeichnen** |
| ![Die Seite am Handy und der Aushang mit QR-Code](docs/bilder/mitmachen.png) | ![Tafel mit eingekreistem Zettel und gezeichnetem Pfeil](docs/bilder/zeichnen.png) |
| **KI zerlegt einen Zettel** | **Mail ans Board** |
| ![Vorschläge der KI mit Häkchen zum Auswählen](docs/bilder/ki-aufgaben.png) | ![Die Adresse eines Boards im Dialog Teilen](docs/bilder/mail-ans-board.png) |
| **Runde mit verdeckten Zetteln** | **Eigene Felder mit Summe** |
| ![Tafel mit Uhr und verdeckten Zetteln](docs/bilder/runde.png) | ![Board mit Beträgen und Summen](docs/bilder/felder.png) |
| **Aufräumen** | **Ein Zettel auf mehreren Boards** |
| ![Freie Zettel, nach Farbe geordnet](docs/bilder/aufraeumen.png) | ![Zettel, der auch auf einem anderen Board hängt](docs/bilder/mehrere-boards.png) |
| **Was liegen bleibt, verblasst** | **Kalender abonnieren** |
| ![Tafel, auf der länger unberührte Zettel ihre Farbe verlieren](docs/bilder/verblassen.png) | ![Dialog mit der Adresse für den eigenen Kalender](docs/bilder/kalender-abo.png) |
| **Drucken** | **Webhooks** |
| ![Vorschau der Tafel auf einem Blatt](docs/bilder/drucken-tafel.png) | ![Zwei Webhooks mit ihren letzten Zustellungen](docs/bilder/webhooks.png) |
| **Lese-Link für Gäste** | **Anmelden mit Passkey** |
| ![Das Board, wie ein Gast es sieht](docs/bilder/gast.png) | ![Anmeldeseite mit dem Knopf für Passkeys](docs/bilder/anmelden.png) |
| **Dunkel** | **Nur frei** |
| ![Das Board im Dunkelmodus](docs/bilder/board-dunkel.png) | ![Tafel ohne Spalten](docs/bilder/anordnung-frei.png) |

![Board, Zettel und Meine Zettel auf dem Handy](docs/bilder/handy.png)

## Einrichten

Es gibt noch kein fertiges Image zum Herunterladen, der Container wird selbst gebaut:

```sh
git clone https://github.com/toolwerk/amiscara-pinboard
cd amiscara-pinboard
scripts/toolwerk-dist.sh     # holt die Oberflächen-Bausteine, braucht Zugriff auf toolwerk/toolwerk-ui
cp .env.example .env         # Adresse und Port anpassen
docker compose up -d --build
```

Danach `http://localhost:8080` öffnen und das erste Konto anlegen. Das am besten sofort erledigen: Bis dahin kann es jeder tun, der die Adresse erreicht.

Alles Weitere, etwa Reverse Proxy, Variablen und verlorene Passwörter, steht unter [Einrichten und aktualisieren](docs/einrichten.md).

**Neue Version einspielen:** `git pull`, `scripts/toolwerk-dist.sh`, dann `docker compose up -d --build`. Die Daten bleiben, die Datenbank wird beim Start angepasst.

## Command Line und MCP

Das Programm im Container ist zugleich die Command Line. Ein Token gibt es unter Einstellungen, Mein Zugang.

```sh
export PINBOARD_URL=https://pinboard.example.org PINBOARD_TOKEN=pin_…
pinboard add "Lampe tauschen" --board Dorfkino --due 2027-01-08 --assignee ich
pinboard mine
pinboard comment add 48 "@Berta Beispiel, passt Samstag?"
pinboard done 48
```

Für eine KI unter Einstellungen, Dienste einen Dienst mit Token anlegen und ihn auf den gewünschten Boards freigeben. Dann zum Beispiel:

```sh
claude mcp add --transport http pinboard https://pinboard.example.org/mcp --header "Authorization: Bearer pin_…"
```

## Entwickeln

```sh
scripts/toolwerk-dist.sh
cargo test
cargo run -p pinboard-app -- serve
```

`scripts/durchspielen.py` bedient die Oberfläche in Chromium, Firefox und WebKit und prüft das Ergebnis. `scripts/messen.py` misst volle Boards.

Ohne Zugriff auf Toolwerk UI laufen die Tests mit `PINBOARD_WITHOUT_TOOLWERK=1`. Die Oberfläche hat dann kein Aussehen und lässt sich nicht durchspielen.

[Architektur](docs/architektur.md), [Konzept](docs/konzept.md) und alles andere listet das [Handbuch](docs/README.md). Die Bilder macht `scripts/bilder.py` neu, die englischen `scripts/bilder_en.py`.

## Lizenz

[AGPL-3.0](LICENSE). Toolwerk UI, die Grundlage der Oberfläche, gehört nicht dazu und liegt nicht im Repo.
