# Pfeile und Bereiche

![Tafel mit zwei benannten Bereichen und Zetteln, die Pfeile verbinden](bilder/pfeile.png)

Pfeile zeigen, was wovon abhängt oder was zusammengehört. Bereiche geben einem Stück der Tafel einen Namen. Freihand geht es auch: [Zeichnen](zeichnen.md). Beides gibt es in den Anordnungen „Gemischt“ und „Nur frei“.

## Pfeile

**Zeichnen**

- Mit der Maus auf einen Zettel gehen. Am rechten Rand erscheint ein blauer Punkt. Von dort zum anderen Zettel ziehen und loslassen.
- Oder im Menü des Zettels „Pfeil zeichnen“ wählen und dann den anderen Zettel anklicken. Esc bricht ab.

Ein Pfeil hängt an seinen beiden Zetteln und geht mit, wenn du sie verschiebst. Er kann auch in Spalten hinein und aus ihnen heraus führen.

**Ändern**

![Menü eines Pfeils: Beschriften, Richtung umdrehen, löschen](bilder/pfeil-menue.png)

Klick auf die Linie oder ihre Beschriftung öffnet das Menü: beschriften (bis 60 Zeichen), Richtung umdrehen, löschen.

**Gut zu wissen**

- Beide Zettel müssen auf demselben Board liegen. In jede Richtung gibt es zwischen zwei Zetteln höchstens einen Pfeil.
- Legst du einen der beiden auf ein anderes Board, ins Archiv oder in den Papierkorb, verschwindet der Pfeil von der Tafel. Kommt der Zettel zurück, ist auch der Pfeil wieder da.
- Pfeile ordnen nichts und sperren nichts. Ein Zettel lässt sich abhaken, auch wenn der davor noch offen ist.
- Im geöffneten Zettel stehen seine Pfeile rechts als Liste. Ein Klick springt zum anderen Zettel. So sieht man sie auch am Handy und in der Anordnung „Nur Spalten“, wo keine Linien gezeichnet werden.

## Bereiche

- **Anlegen:** „Bereich“ in der Werkzeugleiste unten. Er kommt an eine freie Stelle im Bild.
- **Um vorhandene Zettel:** mehrere Zettel [auswählen](viele-zettel.md#mehrere-auf-einmal-ändern), in der Leiste unter den drei Punkten „Bereich darum legen“.
- **Verschieben:** an der Kopfzeile ziehen. Alles, was darin liegt, kommt mit, auch Spalten, kleinere Bereiche und [Gezeichnetes](zeichnen.md).
- **Größe:** an der Ecke unten rechts ziehen. Der Inhalt bleibt, wo er ist.
- **Umbenennen, Farbe, löschen:** im Menü unter den drei Punkten. Beim Löschen bleibt der Inhalt.

Ein Zettel gehört zu einem Bereich, wenn seine linke obere Ecke darin liegt. Es gibt nichts einzutragen: hineinlegen genügt.

Jede Änderung steht im [Verlauf](boards.md#verlauf-und-rückgängig). Hast du einen Bereich samt Inhalt verschoben, legt ein „Rückgängig“ alles wieder zurück.

## Command Line

```sh
pinboard arrow add 48 49 --label "danach"
pinboard arrow list Gartenhaus
pinboard arrow edit <id> --flip
pinboard area add Gartenhaus "Außenanlage" --x 900 --y 60 --width 560 --height 360 --color green
pinboard area edit <id> --x 1200              # nimmt den Inhalt mit
pinboard area edit <id> --x 1200 --alone      # lässt ihn liegen
```
