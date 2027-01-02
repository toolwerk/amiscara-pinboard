# Runde mit Uhr und verdeckten Zetteln

![Eine Runde läuft: oben die Uhr, auf der Tafel verdeckte Zettel](bilder/runde.png)

Für Sitzungen, in denen alle erst für sich nachdenken sollen. Auf dem Board „Board-Optionen“, „Runde mit Uhr“. Beginnen darf sie, wer das Board bearbeiten darf.

![Der Dialog Runde beginnen](bilder/runde-beginnen.png)

## Die Uhr

Alle, die das Board offen haben, sehen dieselbe Zeit ablaufen. Mit „+ 1 Minute“ und „+ 5 Minuten“ gibst du mehr. Ist die Zeit um, sagt es das Pinboard allen, und die Uhr bleibt stehen, bis jemand die Runde beendet.

## Verdeckt schreiben

Mit „Verdeckt schreiben“ liegen neue Zettel umgedreht auf der Tafel. Alle sehen, dass etwas dazukommt, aber nur wer ihn geschrieben hat, liest den eigenen Zettel. So schreibt niemand vom anderen ab, und die erste Idee lenkt die übrigen nicht.

- Solange ein Zettel verdeckt ist, hat er Titel, Text und Farbe. Alles andere kommt nach dem Aufdecken.
- Verschieben, ändern und löschen kann ihn nur, wer ihn geschrieben hat.
- Zettel, die schon vorher da waren, bleiben offen.

**Aufdecken:** „Beenden und aufdecken“ dreht alle auf einmal um. Mit „Von selbst aufdecken“ geschieht es, sobald die Zeit um ist.

Verdeckt heißt wirklich verdeckt: Der Server gibt den Inhalt vorher niemandem, auch nicht über Suche, Verlauf, Export, [Lese-Link](lese-link.md), [Webhooks](webhooks.md), MCP oder API. Nur wer Zugriff auf die Datenbank des Servers hat, kann ihn lesen. Im Verlauf steht, wer einen verdeckten Zettel angelegt hat, danach also auch, von wem er ist.

Beginn und Ende einer Runde lassen sich nicht zurücknehmen.

## Danach

Ähnliches zusammenschieben oder [aufräumen](aufraeumen.md), dann [abstimmen](abstimmen.md). Kommen Leute ohne Konto dazu, passt der [Mitmach-Link](mitmach-link.md): Deren Beiträge warten ohnehin im Eingang.

## Command Line

```sh
pinboard workshop start Rückschau --title "Was lief gut?" --minutes 5 --covert --reveal
pinboard workshop add Rückschau 2
pinboard workshop end Rückschau
```
