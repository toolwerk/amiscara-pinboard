# Eigene Felder mit Summe

![Ein Board mit den Feldern Betrag, Stunden und Ort, oben die Summen](bilder/felder.png)

Ein Board bekommt eigene Angaben für seine Zettel: Was kostet es, wie lange dauert es, wo findet es statt. Zahlen zählt das Pinboard zusammen.

## Felder anlegen

![Die Felder eines Boards](bilder/felder-anlegen.png)

Board-Optionen, „Felder“, „Feld anlegen“. Drei Arten gibt es:

- **Zahl**, mit einer Einheit wie €, h oder m². Nur Zahlen haben eine Summe.
- **Auswahl** aus Möglichkeiten, die du vorgibst
- **Text**, bis 200 Zeichen

Name, Einheit und Möglichkeiten lassen sich später ändern, die Art nicht. Ein Board hat höchstens 20 Felder. Löschst du ein Feld, verschwindet es von allen Zetteln, „Rückgängig“ holt es samt Inhalt zurück.

## Ausfüllen

Im offenen Zettel stehen die Felder rechts bei den Eigenschaften. Beträge kannst du schreiben wie gewohnt: `1.250,50`, `1250.5` und `1.250,50 €` sind dasselbe. `1.200` gilt als eintausendzweihundert. Mit englischer Oberfläche schreibst du `1,250.50`.

Was ausgefüllt ist, steht auf dem Zettel an der Tafel.

## Summen

- **Spalte:** unter ihrem Titel
- **Board:** oben neben „n von y erledigt“, dazu der Teil der noch offenen Zettel

Zettel im Archiv zählen nicht mit, ein [Filter](viele-zettel.md) ändert nichts an der Summe.

## Wenn Zettel umziehen

Auf einem anderen Board behält ein Zettel die Werte, für die es dort ein Feld mit demselben Namen gibt. Hängt er auf [mehreren Boards](mehrere-boards.md), hat er auf jedem eigene Werte. [Kopien, Vorlagen](vorlagen-und-wiederholung.md), [Export und Import](sicherung-und-export.md) nehmen die Felder mit.

## Command Line

```sh
pinboard field add Sommerfest Betrag --unit €
pinboard field add Sommerfest Ort --kind choice --options Halle,Festplatz
pinboard field set 48 Betrag=380 Ort=Halle
pinboard field set 48 Ort=
pinboard field list Sommerfest       # mit den Summen
```
