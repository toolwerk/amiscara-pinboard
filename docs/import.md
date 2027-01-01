# Boards importieren

![Dialog zum Importieren mit den drei möglichen Quellen](bilder/import.png)

Das Pinboard übernimmt Boards aus drei Quellen: aus seinem eigenen Export, aus Trello und aus Nextcloud Deck. „Board anlegen“, darunter „Aus Datei importieren“, oder `Boards importieren` ins [Suchfeld](befehlsleiste.md) tippen. Woher die Datei stammt, erkennt das Pinboard selbst.

- Aus der linken Leiste entsteht ein Board für sich.
- Aus der Werkzeugleiste eines Boards („Board“) entsteht dort ein Zettel, der auf das neue Board zeigt. Es übernimmt dessen Rechte, und „Rückgängig“ nimmt den ganzen Import zurück.

Ein Import legt immer neue Boards an. Vorhandene ändert er nie, und zweimal dieselbe Datei ergibt zwei Boards.

## Aus dem Pinboard

Die ZIP-Datei aus [„Exportieren“](sicherung-und-export.md#ein-board-mitnehmen) bringt alles mit: Spalten, Zettel, Pfeile, Bereiche, Gezeichnetes, Regeln, Bilder, Dateien, Kommentare, Archiv und die Unterboards, die beim Export dabei waren. So zieht ein Board auf einen anderen Server um. Eine einzelne JSON-Datei geht auch, dann ohne Bilder und Dateien.

## Aus Trello

Im Board das Menü rechts oben öffnen, den Punkt zum Drucken, Exportieren und Teilen wählen, dann den Export als JSON. Zeigt der Browser den Inhalt nur an, statt ihn herunterzuladen, speichere die Seite mit `Strg S` oder `⌘ S` als `.json`. Das geht auch mit dem kostenlosen Trello.

| In Trello | Im Pinboard |
|---|---|
| Listen | Spalten. Heißt eine „Erledigt“, „Fertig“ oder „Done“, sind ihre Zettel erledigt |
| Karten mit Beschreibung | Zettel mit Text |
| Checklisten | Checklisten im Text, unter ihrem Namen |
| Labels | Schlagworte. Das erste bestimmt die Farbe des Zettels |
| Fälligkeit | Tag ohne Uhrzeit |
| Archivierte Karten und Listen | Archiv |
| Anhänge | Links im Text, die Dateien selbst bleiben bei Trello |
| Kommentare | Kommentare. Trello gibt nur die neuesten tausend Ereignisse eines Boards mit |

Nicht dabei sind Titelbilder, Abstimmungen, Felder aus Power-Ups und Vorlagenkarten.

## Aus Nextcloud Deck

Deck exportiert auf dem Server, mit dem Namen des Kontos:

```sh
occ deck:export alex > deck.json
# Nextcloud im Container:
docker compose exec -u www-data app php occ deck:export alex > deck.json
```

In der Datei sind alle Boards dieses Kontos, und alle kommen mit. Übernommen werden Spalten, Karten mit Beschreibung, Schlagworte, Fälligkeit, erledigt und Kommentare. Archivierte Karten und Anhänge schreibt Deck nicht in den Export.

Geprüft mit Deck 1.16 unter Nextcloud 32.

## Personen und Zeiten

- **Zuständige** bleiben, wenn hier ein Konto genau so heißt und das neue Board sehen darf. Sonst stehen die Namen unten im Text des Zettels, und das Pinboard sagt dir nach dem Import, wer fehlt. Hat eine Karte mehrere Personen, wird die erste zuständig und die anderen werden [Helfer](zustaendige-und-kommentare.md#helfer).
- **Kommentare** gehören nach dem Import dir, denn die Konten von dort gibt es hier nicht. Davor steht, wer sie wann geschrieben hat.
- **Angelegt und erledigt** behalten ihr altes Datum. Der [Wochenrückblick](rueckblick.md) zählt also nichts doppelt.
- Niemand bekommt [Benachrichtigungen](benachrichtigungen.md) wegen eines Imports.

## Grenzen

Auf einmal gehen 50 Boards und 5000 Zettel, die Datei darf 200 MB groß sein, ausgepackt 500 MB. Geht etwas schief, entsteht nichts halb: Entweder kommt alles an oder nichts.

## Command Line und MCP

```sh
pinboard import gartenhaus.zip
pinboard import trello.json --parent Übersicht
pinboard import deck.json
```

Eine KI importiert mit `board_import`, sie gibt den Inhalt der JSON-Datei als Text mit. ZIP-Dateien gehen nur im Browser und auf der Command Line.
