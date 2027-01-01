# Boards

Ein Board ist eine Tafel mit Zetteln. Jede Person hat eine eigene „Übersicht“, auf der alles beginnt.

![Board mit drei Spalten, freien Zetteln und einem Unterboard](bilder/board-hell.png)

## Drei Anordnungen

Unter den Board-Optionen (drei Punkte oben rechts) lässt sich die Anordnung jederzeit umstellen. Es geht dabei nichts verloren: Zettel behalten Platz und Spalte für den Fall, dass du zurückwechselst.

| Anordnung | Was sie tut |
|---|---|
| **Gemischt** | Spalten und freie Zettel nebeneinander auf einer Fläche |
| **Nur Spalten** | Klassisches Kanban, jeder Zettel liegt in einer Spalte |
| **Nur frei** | Tafel ohne Spalten, jeder Zettel hängt, wo du willst |

| Nur Spalten | Nur frei |
|---|---|
| ![Kanban-Board mit Spalten](bilder/anordnung-spalten.png) | ![Tafel mit freien Zetteln](bilder/anordnung-frei.png) |

## Spalten

- Neue Boards beginnen mit „Offen“, „In Arbeit“ und „Erledigt“.
- Spalten anlegen: in der Werkzeugleiste unten. Umbenennen und löschen: im Menü der Spalte.
- In der gemischten Anordnung lassen sich Spalten an ihrem Kopf verschieben.
- Eine Spalte kann die für Erledigtes sein. Abgehakte Zettel wandern dann dorthin, und wieder geöffnete kehren an ihren alten Platz zurück.
- **Höchstzahl:** Im Menü der Spalte legst du fest, wie viele Zettel sie haben soll. Oben steht dann „4 von 5“, und bei zu vielen wird die Zahl rot. Verschieben geht trotzdem. Mitgezählt wird auch, was ein Filter gerade ausblendet.
- Wird eine Spalte gelöscht, bleiben ihre Zettel.

![Die Spalte „In Arbeit“ hat mehr Zettel, als sie soll](bilder/hoechstzahl.png)

## Boards in Boards

![Unterboard mit Brotkrumen und Baum in der Seitenleiste](bilder/unterboard.png)

Jeder Zettel kann ein Board werden („In Board verwandeln“). Der Zettel zeigt dann, wie weit das Board ist: „1 von 3 erledigt“. „Board“ in der Werkzeugleiste legt ein neues gleich als Zettel an. „Mit Board verknüpfen“ lässt einen Zettel auf ein Board zeigen, das es schon gibt.

Die Seitenleiste zeigt alle Boards als Baum zum Auf- und Zuklappen. Boards von anderen stehen unter „Mit mir geteilt“.

## Bewegen

- Hintergrund ziehen verschiebt die Tafel in alle Richtungen.
- Zoom von 25 bis 200 Prozent: Knöpfe unten, oder Strg beziehungsweise Cmd mit dem Mausrad.
- Der Vollbildknopf blendet alles außer der Tafel aus.
- Doppelklick auf die Tafel legt genau dort einen Zettel an.

Zusammenhänge zeigen [Pfeile, und benannte Bereiche](pfeile-und-bereiche.md) gliedern die Tafel.

## Suchen

![Suchfeld mit einem Treffer](bilder/suche.png)

Strg oder Cmd und `K` springt ins Suchfeld. Gesucht wird in Titeln und Texten aller Boards, die du sehen darfst. Das Feld kann auch [etwas ausführen](befehlsleiste.md), etwa einen Zettel anlegen.

Die Uhr in der linken Leiste zeigt alles, was in den nächsten sieben Tagen fällig oder schon überfällig ist. Weiter voraus schaut der [Kalender](kalender.md).

![Liste fälliger Zettel über alle Boards](bilder/faellig.png)

## Verlauf und Rückgängig

![Verlauf eines Boards mit Zurück-Knöpfen](bilder/verlauf.png)

Jede Änderung steht im Verlauf: was, von wem, wann und auf welchem Weg (Browser, Command Line, MCP, Nextcloud, GitHub). „Zurück“ nimmt eine einzelne Änderung zurück, auch eine ältere. Hat danach jemand dieselbe Stelle geändert, sagt das Pinboard das und lässt sie stehen. „Rückgängig“ in der Werkzeugleiste nimmt die letzte eigene Änderung zurück.

Was nachts von allein ins Archiv wandert, steht im Verlauf mit dem Zusatz „von selbst“.

## Board-Optionen

![Menü mit Anordnung, Archiv, Kopieren, Vorlage, Exportieren und Löschen](bilder/board-optionen.png)

- **Mit GitHub-Repo verbinden:** siehe [Nextcloud und GitHub](verbindungen.md#github)
- **Archiv:** siehe [Viele Zettel im Griff](viele-zettel.md#archiv)
- **Board kopieren, zur Vorlage machen:** siehe [Vorlagen](vorlagen-und-wiederholung.md#board-vorlagen)
- **Webhooks:** siehe [Webhooks](webhooks.md)
- **Drucken:** siehe [Drucken und PDF](drucken.md)
- **Exportieren:** siehe [Sicherung und Export](sicherung-und-export.md#ein-board-mitnehmen)
- **Board löschen:** siehe [Löschen und wiederherstellen](#löschen-und-wiederherstellen)

## Löschen und wiederherstellen

![Rückfrage beim Löschen eines Zettels, hinter dem ein Board liegt](bilder/board-loeschen.png)

Löschst du einen Zettel, hinter dem ein Board liegt, fragt das Pinboard nach:

- **Mit Board löschen:** Das Board kommt in den Papierkorb, mit allen Unterboards, die nur dort einen Platz haben.
- **Nur den Zettel:** Das Board bleibt und steht danach ohne Platz auf einer Tafel in der Seitenleiste. Mit „Mit Board verknüpfen“ bekommt es wieder einen.

Zeigt noch ein anderer Zettel auf das Board, bleibt es in jedem Fall. Boards, die jemand anderes verwaltet, werden nie mitgelöscht.

„Rückgängig“ bringt Zettel und Boards zusammen zurück. Auch später geht das noch: Der Papierkorb liegt unter Einstellungen, „Wiederherstellen“ holt das Board mit seinen Unterboards und seinem Zettel. Von selbst geleert wird der Papierkorb nicht.

Über „Board löschen“ in den Board-Optionen geht dasselbe vom Board aus. Auf der Command Line löscht `pinboard delete 48 --with-board` beides.

## Am Handy

![Board, Zettel und Meine Zettel auf dem Handy, hell und dunkel](bilder/handy.png)

Auf schmalen Bildschirmen zeigt das Board eine Spalte nach der anderen. Zettel verschiebst du dort über ihr Menü.
