# Aufräumen

![Freie Zettel, nach Farbe geordnet, und das Menü Aufräumen](bilder/aufraeumen.png)

Nach einer Runde liegen die freien Zettel kreuz und quer. „Aufräumen“ in der Leiste unten bringt sie in Ordnung:

- **Nebeneinander:** in der Reihenfolge, in der sie jetzt liegen
- **Nach Farbe**, **Nach Schlagwort** oder **Nach Person:** jede Gruppe ein eigener Block. Bei mehreren Schlagworten zählt das erste, bei der Person die zuständige
- **Nach Fälligkeit:** das Dringendste zuerst

Zettel in Spalten bleiben, wo sie sind. Zettel in einem [Bereich](pfeile-und-bereiche.md#bereiche) bleiben in ihrem Bereich. Reicht seine Höhe nicht, wird er höher. Die übrigen ordnen sich dort, wo sie liegen. Wäre dort etwas im Weg, rücken sie neben Spalten und Bereiche.

Es geht auch nur mit einem Teil:

- **Ein Bereich:** über das Menü des Bereichs
- **Ausgewählte Zettel:** [mehrere auswählen](viele-zettel.md), dann „Weitere Aktionen“

[Pfeile](pfeile-und-bereiche.md) wandern mit. [Gezeichnetes](zeichnen.md) bleibt liegen, eingekreiste Zettel stehen danach also womöglich woanders.

Alles zusammen ist ein Schritt im [Verlauf](boards.md#verlauf-und-rückgängig), „Rückgängig“ legt jeden Zettel zurück an seinen Platz.

## Command Line

```sh
pinboard tidy Ideen
pinboard tidy Ideen --by color
pinboard tidy Ideen --by due --area Wünsche
```

Über Command Line, MCP und API kennt der Server die Höhe der Zettel nicht genau und schätzt sie.
