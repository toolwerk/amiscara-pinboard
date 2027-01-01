# Viele Zettel im Griff

## Schlagworte

Im geöffneten Zettel stehen rechts die Schlagworte. Tippen und Eingabe drücken, mehrere mit Komma trennen. Was es auf dem Board schon gibt, schlägt das Feld vor. Groß und klein zählt nicht doppelt: „garten“ wird zu „Garten“, wenn das Board es so kennt.

- Höchstens 20 je Zettel, jedes bis 40 Zeichen.
- Sie gehören zum Zettel, nicht zum Board. Ein Schlagwort verschwindet, sobald kein Zettel es mehr trägt.
- `#Garten` im Suchfeld findet das Schlagwort auf allen Boards, ohne `#` sucht es auch in Titel und Text.

## Filtern

![Board, gefiltert nach einem Schlagwort](bilder/filter.png)

„Filtern“ oben zeigt nur, was passt: nur offene, bestimmte Schlagworte, Personen oder Farben. Innerhalb einer Gruppe reicht ein Treffer, zwischen den Gruppen muss alles passen. „Außen“ und „Einkauf“ zeigt also beides, zusammen mit „Berta“ nur das, was davon Berta gehört.

Der dunkle Knopf daneben sagt, wie viele Zettel gerade zu sehen sind, und hebt den Filter auf. Der Filter gilt nur für dich und nur, bis du das Board wechselst.

## Verblassen

![Tafel, auf der länger unberührte Zettel ihre Farbe verlieren](bilder/verblassen.png)

Auf einer vollen Tafel fällt nicht auf, was seit Wochen hängt. Unter Board-Optionen, „Verblassen“, lässt sich einstellen, nach wie vielen Tagen ohne Änderung ein Zettel Farbe verliert. Das geht in drei Stufen: bei 14 Tagen nach 14, 28 und 42. Der Text bleibt dabei gut lesbar, und wie lange nichts geschah, sagt der Zettel beim Darüberfahren und im geöffneten Zettel oben.

- **Auffrischen:** Jede Änderung am Zettel zählt, auch Verschieben und ein neuer Kommentar.
- **Nicht betroffen** sind erledigte Zettel, solche mit einer Fälligkeit, die noch kommt, und Zettel, hinter denen ein Board liegt.
- Die Einstellung gilt für alle auf dem Board, steht im Verlauf und geht beim Kopieren mit. Gäste mit [Lese-Link](lese-link.md) sehen die vollen Farben.

Wer es lieber als Liste mag: Der [Wochenrückblick](rueckblick.md) nennt, was seit über 30 Tagen unverändert ist. Und eine [Regel](regeln.md) kann Zettel, die liegen bleiben, von selbst jemandem geben.

## Mehrere auf einmal ändern

![Drei ausgewählte Zettel, unten die Leiste mit den Aktionen](bilder/auswahl.png)

| Auswählen | Wie |
|---|---|
| Einzeln | Strg, Cmd oder Umschalt halten und klicken |
| Mit der Tastatur | Leertaste auf einem Zettel |
| Mehrere am Stück | Umschalt halten und auf der freien Tafel einen Rahmen ziehen |
| Am Handy | im Menü des Zettels „Auswählen“, danach weitere antippen |
| Alle | in der Leiste unter den drei Punkten |

Die Leiste unten setzt alle auf erledigt, legt sie in eine Spalte oder auf ein anderes Board, ändert Farbe, Schlagworte, Zuständige und Datum, räumt sie ins Archiv oder löscht sie. Unter den drei Punkten legt sie auch einen [Bereich](pfeile-und-bereiche.md#bereiche) darum. Ziehst du einen ausgewählten Zettel, kommen die anderen mit und behalten ihren Abstand zueinander.

Alles steht als **eine** Änderung im Verlauf. Ein „Rückgängig“ nimmt sie für alle zurück. Esc hebt die Auswahl auf. Auf einmal gehen höchstens 200 Zettel.

## Archiv

![Archiv eines Boards mit Suche](bilder/archiv.png)

Erledigtes muss nicht auf der Tafel bleiben. Ins Archiv kommt es über das Menü des Zettels, über das Menü der Spalte für Erledigtes („Alle ins Archiv“) oder von selbst: Im Archiv lässt sich einstellen, nach wie vielen Tagen Erledigtes nachts weggeräumt wird.

- Archivierte Zettel zählen weiter: „7 von 9 erledigt“ bleibt richtig.
- Das Archiv öffnest du über den Knopf „im Archiv“ oben oder über die Board-Optionen. Die Suche findet archivierte Zettel auch.
- „Zurückholen“ legt einen Zettel wieder auf die Tafel. Öffnest du ihn wieder, kommt er ebenfalls zurück.
- Offene Zettel lassen sich nicht archivieren.

## Command Line

```sh
pinboard tag 48 Garten Eilig
pinboard tag 48 Eilig --remove
pinboard tag                                  # alle Schlagworte
pinboard search "#Garten"
pinboard change 48 49 50 --column "In Arbeit" --assignee ich
pinboard change 48 49 --add-tags Garten --due 2027-01-15
pinboard delete 51 52
pinboard fade Gartenhaus 14                   # 0: nicht mehr
pinboard archive done Gartenhaus --days 7
pinboard archive auto Gartenhaus 30
pinboard archive list Gartenhaus --query Holz
```

## Wie viele Zettel gehen?

Ausprobiert sind 5000 Zettel auf einem Board. Alles funktioniert, nur nicht mehr überall sofort:

| | 500 | 2000 | 5000 |
|---|---|---|---|
| Board öffnen | 0,8 s | 1,4 s | 2,6 s |
| Tafel verschieben, je Bild | 0,02 s | 0,03 s | 0,04 s |
| Zettel ablegen | 0,1 s | 0,3 s | 1,6 s |
| Änderung von jemand anderem zeigen | kaum messbar | 0,2 s | 0,5 s |

Gemessen in Chromium ohne Grafikkarte auf einem kleinen Server, ein gewöhnlicher Rechner ist eher schneller.

- **Bis etwa 2000 Zettel** merkst du kaum etwas davon. Darüber empfehlen sich Archiv und [Unterboards](boards.md#boards-in-boards).
- Zäh wird zuerst der Blick auf alles: Bei 25 Prozent Zoom sind Tausende Zettel zugleich zu sehen und müssen alle gezeichnet werden.
- Was im Archiv liegt, zählt nicht mit, und am Handy ist immer nur eine Spalte geladen.
