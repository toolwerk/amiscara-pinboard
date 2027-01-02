# Ein Zettel auf mehreren Boards

![Ein Zettel, der auch auf einem anderen Board hängt](bilder/mehrere-boards.png)

Die Aufgabe gehört zum Projekt und steht zugleich in deiner Wochenplanung: Hänge denselben Zettel auf beide Boards, statt ihn zu kopieren.

Im Menü des Zettels „Auch auf ein anderes Board“ oder im offenen Zettel unter „Hängt auch auf“. Du brauchst auf beiden Boards das Recht „Bearbeiten“. Ein Zettel hängt auf höchstens 20 Boards, auf jedem einmal.

| Überall gleich | Auf jedem Board eigen |
|---|---|
| Titel, Text, Farbe, Icon, Bilder | Spalte und Platz auf der Tafel |
| Erledigt, Fälligkeit, Erinnerung, Wiederholung | Archiv |
| Zuständige, Helfer, Schlagworte | [eigene Felder](felder.md) |
| Kommentare und Dateien | Pfeile, Punkte einer Abstimmung |
| das Board, für das er steht | Verknüpfungen mit Nextcloud und GitHub |

Setzt jemand den Haken, gilt er überall, und auf jedem Board wandert der Zettel in die Spalte für Erledigtes, wenn es dort eine gibt.

## Wer sieht was

Die Rechte gelten wie immer pro Board. Wer nur eines der Boards sieht, sieht dort den ganzen Zettel samt Kommentaren und Dateien, erfährt aber nicht, dass er noch woanders hängt. Häng einen Zettel also nur dorthin, wo sein Inhalt gelesen werden darf.

In „Meine Zettel“, „Fällig“, Kalender, Rückblick und Suche steht er nur einmal.

## Abnehmen und zurücknehmen

„Von diesem Board nehmen“ nimmt ihn nur dort weg. Erst wenn er vom letzten Board gelöscht ist, ist er weg.

Eine Änderung steht im [Verlauf](boards.md#verlauf-und-rückgängig) jedes Boards. Zurücknehmen lässt sie sich dort, wo sie geschehen ist, und gilt dann wieder überall. Auf den anderen steht „auf einem anderen Board“ dabei.

[Regeln](regeln.md) und [Webhooks](webhooks.md) der anderen Boards bemerken die Änderung auch. Regeln laufen dort nur, wenn die Person, die etwas geändert hat, auch dort bearbeiten darf.

## Command Line

```sh
pinboard also 48 Wochenplan
pinboard also 48 Wochenplan --column Offen
```

`pinboard delete` mit der Nummer, die der Zettel auf dem anderen Board hat, nimmt ihn dort wieder weg.
