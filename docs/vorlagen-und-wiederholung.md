# Vorlagen und Wiederholung

## Zettel, die wiederkommen

![Zettel, der sich alle zwei Wochen wiederholt](bilder/wiederholen.png)

Hat ein Zettel eine Fälligkeit, steht darunter „Wiederholen“: jeden Tag, Montag bis Freitag, jede Woche, alle 2 Wochen, jeden Monat, alle 3 Monate oder jedes Jahr. Auf der Tafel zeigt ihn ein Kreis aus zwei Pfeilen.

Wird er erledigt, liegt sofort der nächste mit neuem Datum da, in der Spalte, in der der alte war. Der alte bleibt als erledigt stehen.

- **Mit kommen** Text, Bilder, Dateien, Farbe, Icon, Schlagworte und die zuständige Person. Die Checkliste ist wieder offen. Zeigt der Zettel auf ein Board, zeigt auch der neue dorthin.
- **Nicht mit kommen** Kommentare und ein verknüpftes Issue. Aufgabe und Termin in Nextcloud entstehen für den neuen Zettel neu, in derselben Liste.
- **Das neue Datum** zählt ab der Fälligkeit, nicht ab dem Erledigen. Daten, die schon vorbei sind, werden übersprungen.
- **Monatsende:** Der 31. wird im Februar zum 28. und im März wieder zum 31.
- „Rückgängig“ nimmt beides zurück, das Erledigen und den neuen Zettel.

Über Command Line, MCP und API gehen auch andere Abstände, etwa `3 week` oder `10 day`.

## Board-Vorlagen

![Neues Board aus einer Vorlage](bilder/vorlage.png)

Jedes Board kann eine Vorlage sein: Board-Optionen, „Zur Vorlage machen“. Danach steht es beim Anlegen neuer Boards zur Wahl. Eine Vorlage bleibt ein gewöhnliches Board, du änderst sie wie jedes andere.

Das neue Board bekommt Spalten, Zettel, Bilder, Dateien, Pfeile, Bereiche, Checklisten, Schlagworte und alle Unterboards, die du sehen darfst, bis zu 50 Boards. Alles ist wieder offen. Fälligkeiten, Zuständige, Kommentare, Verknüpfungen und Archiviertes bleiben bei der Vorlage.

Wer die Vorlage nutzen darf, regelt [das Teilen](zusammenarbeit.md): Lesen reicht. Das neue Board gehört dir. Entsteht es auf einem anderen Board, gelten dort dieselben Rechte wie auf diesem.

## Kopieren

- **Board kopieren** in den Board-Optionen tut dasselbe mit einem Board, das keine Vorlage ist.
- **Kopieren** im Menü eines Zettels legt eine offene Kopie daneben.

## Command Line

```sh
pinboard add "Müll rausbringen" --board Haus --due 2027-01-05 --repeat week
pinboard edit 48 --repeat "2 week"
pinboard edit 48 --repeat ""                  # kommt nicht wieder
pinboard template Einweihung
pinboard copy-board Einweihung "Sommerfest" --parent Übersicht
pinboard copy 48
```
