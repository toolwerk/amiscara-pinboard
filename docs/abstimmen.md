# Abstimmen mit Punkten

![Board mit laufender Abstimmung, auf einigen Zetteln kleben Punkte](bilder/abstimmen.png)

Was machen wir zuerst? Wie am Flipchart bekommen alle ein paar Klebepunkte und verteilen sie auf die Zettel.

## Beginnen

Board-Optionen, „Abstimmen“. Das darf, wer das Board bearbeiten darf.

- **Frage:** steht oben über dem Board. Ohne Angabe heißt sie „Abstimmung“.
- **Punkte je Person:** 1 bis 20, üblich sind drei.
- **Verdeckt abstimmen:** Jede Person sieht nur die eigenen Punkte, bis die Abstimmung beendet ist. So schaut niemand, wo schon viele kleben.

Auf jedem Board läuft höchstens eine Abstimmung.

## Punkte kleben

Das Plus auf einem Zettel klebt einen Punkt, mehrere auf demselben Zettel sind erlaubt. Ein Klick auf deine Punkte nimmt einen wieder weg. Oben steht, wie viele du noch hast und wie viele Personen schon dabei waren.

Mitmachen können alle mit Zugriff auf das Board, auch wer nur lesen darf, dazu Dienste wie eine KI. Gäste mit einem [Lese-Link](lese-link.md) sehen von der Abstimmung nichts.

**Wer wofür gestimmt hat, zeigt das Pinboard niemandem,** auch nicht der Verwaltung und nicht im Verlauf. In der Datenbank muss es stehen, damit jede Person ihre Punkte ändern kann. Wer an die Datenbank oder eine [Sicherung](sicherung-und-export.md) kommt, kann es also herausfinden. Und wer bei einer offenen Abstimmung zuschaut, während nur eine Person klebt, kann sich denken, von wem die Punkte sind. Dafür gibt es die verdeckte.

Wird ein Zettel gelöscht oder archiviert, bekommen alle ihre Punkte davon zurück, solange die Abstimmung läuft.

## Ergebnis

![Dasselbe Board nach dem Sortieren, das Ergebnis steht auf den Zetteln](bilder/abstimmen-ergebnis.png)

„Beenden“ zeigt auf jedem Zettel die Summe. Danach:

- **Nach Ergebnis sortieren** legt in jeder Spalte das Meistgewünschte nach oben. Freie Zettel tauschen ihre Plätze, aber nur innerhalb ihres Bereichs. Gleichstand behält die Reihenfolge.
- **Ausblenden** nimmt Ergebnis und Punkte vom Board. Auch die nächste Abstimmung ersetzt das alte Ergebnis.

Beginnen, Beenden, Sortieren und Ausblenden stehen im Verlauf und lassen sich zurücknehmen. Wer „Beenden“ zurücknimmt, lässt weiter abstimmen.

Im [Export](sicherung-und-export.md#ein-board-mitnehmen) ist die Abstimmung nicht enthalten.

## Command Line und MCP

```sh
pinboard poll start Gartenhaus --title "Was zuerst?" --dots 3 --hidden
pinboard poll vote 48 2        # zwei Punkte auf Zettel 48, 0 nimmt sie weg
pinboard poll end Gartenhaus   # zeigt auch das Ergebnis
pinboard poll sort Gartenhaus
pinboard poll clear Gartenhaus
```

Über MCP heißen die Vorgänge `poll_start`, `poll_vote`, `poll_end`, `poll_sort` und `poll_clear`. Den Stand zeigt `board_get`.
