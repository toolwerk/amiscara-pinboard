# Lese-Link: ein Board ohne Konto zeigen

![Das Board, wie ein Gast es sieht](bilder/gast.png)

Mit einem Lese-Link zeigst du ein Board Leuten, die kein Konto haben: den Nachbarn den Stand beim Gartenhaus, dem Verein das Programm. Sie öffnen eine Adresse im Browser und können alles ansehen, aber nichts ändern. Sollen sie etwas beitragen, nimm einen [Mitmach-Link](mitmach-link.md).

## Anlegen

![Dialog für einen neuen Lese-Link](bilder/lese-link.png)

Auf dem Board „Teilen“, darunter „Lese-Link anlegen“. Das darf, wer das Board verwaltet.

- **Für wen:** ein Name zum Wiedererkennen. Er steht in der Liste und im Verlauf des Boards.
- **Gilt:** 7, 30 oder 90 Tage, ein Jahr oder bis du ihn löschst.
- **Auf Wunsch dabei:** Zuständige und Kommentare mit Namen, angehängte Dateien.

Danach erscheint die Adresse zum Kopieren. Später findest du sie in derselben Liste wieder. Dort steht auch, wann der Link zuletzt geöffnet wurde. Ein Board kann bis zu 20 Lese-Links haben, für jeden Kreis einen eigenen.

## Was Gäste sehen

| Immer | Nur auf Wunsch | Nie |
|---|---|---|
| Spalten, Zettel, Pfeile, Bereiche und Gezeichnetes | Zuständige und Kommentare | Archiv und Verlauf |
| Text, Bilder, Checklisten | Dateien zum Herunterladen | Unterboards, nur dass es eines gibt |
| Farbe, Icon, Fälligkeit, Schlagworte | | Mitglieder, Mail-Adressen, Verknüpfungen, Abstimmungen |

Steht ein Name im Text eines Zettels, ist er auch zu sehen. Ausgeblendet wird nur, was das Pinboard selbst dazuschreibt.

Änderungen kommen bei Gästen nach höchstens 15 Sekunden an. Wer angemeldet ist und einen Lese-Link öffnet, sieht dasselbe wie alle anderen. So kannst du prüfen, was du weitergibst. Mit dem Symbol oben rechts können Gäste das Board auch [drucken](drucken.md).

## Wann ein Link endet

- Seine Zeit ist um, oder jemand löscht ihn.
- Das Board liegt im Papierkorb. Wird es wiederhergestellt, gilt der Link wieder.
- Wer ihn angelegt hat, verwaltet das Board nicht mehr oder ist gesperrt. So bleibt kein Link zurück, für den niemand mehr zuständig ist.

Gelöschte Links lassen sich nicht zurückholen. Leg einfach einen neuen an.

## Sicherheit

Die Adresse ist der Schlüssel: Wer sie kennt, kommt hinein, auch wenn sie weitergeleitet wurde. Gib sie nur weiter, wenn das in Ordnung ist. Erraten lässt sie sich nicht, und Suchmaschinen sind gebeten, sie nicht aufzunehmen.

Vollständig steht die Adresse auch in den Protokollen eines Reverse Proxy, wenn er Anfragen mitschreibt.

## Command Line

```sh
pinboard read-link add Gartenhaus Nachbarn --days 30
pinboard read-link add Gartenhaus Bauteam --days 0 --people --files
pinboard read-link list Gartenhaus
pinboard read-link delete <id>
```

Über MCP kann eine KI Lese-Links auflisten und löschen, aber keine anlegen und keine Adressen sehen.
