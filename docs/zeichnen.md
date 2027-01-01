# Zeichnen

![Tafel mit eingekreistem Zettel, Markierung und gezeichnetem Pfeil, unten die Stifte](bilder/zeichnen.png)

Einkreisen, unterstreichen, schnell etwas skizzieren: Auf der freien Tafel zeichnest du mit Maus, Finger oder Stift, auch über Zettel und Spalten hinweg. Das geht in den Anordnungen „Gemischt“ und „Nur frei“.

„Zeichnen“ in der Werkzeugleiste oder die Taste `Z` schaltet ein. Die Leiste zeigt dann die Stifte:

| | |
|---|---|
| Stift | fünf Farben, dünn, mittel und dick |
| Textmarker | breit und durchscheinend, in denselben Farben |
| Radierer | nimmt jeden Strich ganz weg, den er berührt |
| Rückgängig | auch `Strg Z` oder `⌘ Z`, Strich für Strich |
| Fertig | oder Esc. Danach lassen sich Zettel wieder anfassen |

Farbe und Stärke merkt sich der Browser. Schwarz ist im Dunkelmodus Weiß, damit es zu sehen bleibt.

## Tablet und Stift

Mit zwei Fingern schiebst du die Tafel, mit einem zeichnest du. Sobald ein Stift benutzt wurde, zeichnet nur noch er: Ein Finger schiebt dann, und der Handballen hinterlässt nichts.

Auf dem Handy zeigt das Pinboard die Zettel als Liste. Gezeichnetes ist dort nicht zu sehen.

## Gut zu wissen

- Andere sehen einen Strich, sobald er fertig ist. Mit einem [Lese-Link](lese-link.md), beim [Präsentieren](praesentieren.md) und [Drucken](drucken.md) ist er auch dabei.
- Liegt die Mitte eines Strichs in einem [Bereich](pfeile-und-bereiche.md#bereiche), geht er mit, wenn du den Bereich verschiebst. An einem Zettel hängt er nicht. Soll eine Linie Zetteln folgen, nimm einen [Pfeil](pfeile-und-bereiche.md#pfeile).
- Jeder Strich steht im [Verlauf](boards.md#verlauf-und-rückgängig). Beim Kopieren, Exportieren und Importieren kommt die Zeichnung mit.
- Stellst du das Board auf „Nur Spalten“, verschwindet sie, ist aber beim Zurückstellen wieder da.
- Ein Board fasst bis zu 3000 Striche.

## Command Line

```sh
pinboard ink add Sommerfest 100 100 300 100 300 200 --color red --width 5
pinboard ink add Sommerfest 100 300 280 300 --color orange --width 18 --marker
pinboard ink delete Sommerfest             # alles wegwischen
```

Punkte stehen als x und y hintereinander, ein Zettel ist 232 breit. Über [MCP und API](mcp-und-api.md) heißen die Vorgänge `stroke_create` und `stroke_delete`, so kann auch eine KI etwas einkreisen.
