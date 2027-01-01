# Mitmach-Link: Beiträge ohne Konto

![Die Seite am Handy, daneben der Aushang mit QR-Code](bilder/mitmachen.png)

Wünsche fürs Dorffest, Fragen in der Versammlung, Ideen fürs Programm: Über einen Mitmach-Link schreiben Leute etwas für ein Board, ohne sich anzumelden. Was sie schreiben, wartet im Eingang. Erst wenn es jemand freigibt, hängt es als Zettel an der Tafel.

## Anlegen

![Dialog für einen neuen Mitmach-Link](bilder/mitmach-link.png)

Auf dem Board „Teilen“, darunter „Mitmach-Link anlegen“. Das darf, wer das Board verwaltet.

- **Überschrift und ein paar Worte dazu:** stehen auf der Seite und auf dem Aushang.
- **Freigegebenes kommt** frei auf die Tafel, in einen [Bereich](pfeile-und-bereiche.md#bereiche) oder in eine Spalte. In einem Bereich legt das Pinboard die Zettel nebeneinander auf freie Plätze.
- **Farbe** der Zettel und wie lange der Link **gilt**: einen Tag bis 90 Tage, oder bis du ihn löschst.
- **Nach dem Namen fragen:** Das Feld darf leer bleiben.
- **Board ansehen lassen:** zeigt dazu den Knopf „Board ansehen“. Zu sehen ist dann dasselbe wie mit einem [Lese-Link](lese-link.md) ohne Zusätze. Ist es aus, sieht niemand etwas vom Board.

Danach kopierst du die Adresse oder öffnest den **Aushang**: eine Seite mit Überschrift, QR-Code und Adresse, zum Ausdrucken oder für den Beamer. Ein Board kann bis zu 20 Mitmach-Links haben.

## Der Eingang

![Der Eingang mit drei Beiträgen](bilder/eingang.png)

Wartet etwas, steht oben am Board „3 Beiträge warten“. Den Eingang sehen alle, die das Board bearbeiten dürfen.

- **Freigeben** macht einen Zettel daraus. Die erste Zeile wird der Titel, der Rest der Text, ein Name steht als „Von …“ darunter. [Regeln](regeln.md) des Boards gelten wie bei jedem neuen Zettel.
- **Ablehnen** nimmt den Beitrag weg.
- **Alle** auf einmal geht auch, bis zu 200 in einem Schritt.

Beides steht im [Verlauf](boards.md#verlauf-und-rückgängig) und lässt sich zurücknehmen. Dann wartet der Beitrag wieder. Abgelehnte Beiträge werden nach 30 Tagen gelöscht.

Wer den Link angelegt hat, bekommt eine [Benachrichtigung](benachrichtigungen.md), wenn etwas eintrifft. Solange sie ungelesen ist, kommt keine weitere, auch wenn hundert Leute schreiben.

## Schutz

- Ein Beitrag hat höchstens 1000 Zeichen und enthält nur Text, keine Bilder oder Dateien.
- Je Link kommen höchstens 60 Beiträge in der Minute an, und höchstens 500 warten zugleich. Danach bittet die Seite um etwas Geduld.
- Zweimal dasselbe innerhalb von zehn Minuten zählt als ein Beitrag.
- Ein `@Name` in einem Beitrag benachrichtigt niemanden.
- Gespeichert werden Text, Name und Zeit. Internetadressen und Geräte hält das Pinboard nicht fest. Ein vorgeschalteter Reverse Proxy tut das womöglich in seinen Protokollen.

Ein Link endet wie ein Lese-Link: wenn seine Zeit um ist, wenn ihn jemand löscht oder wenn die Person, die ihn angelegt hat, das Board nicht mehr verwaltet. Was bis dahin eingegangen ist, bleibt im Eingang.

Damit der QR-Code die richtige Adresse enthält, muss `PINBOARD_PUBLIC_URL` stimmen. Die Handys im Saal müssen den Server erreichen können.

## Command Line

```sh
pinboard join add Sommerfest "Was fehlt euch?" --area Wünsche --days 7 --show-board
pinboard join list Sommerfest
pinboard join inbox Sommerfest
pinboard join accept 12 13
pinboard join refuse 14
pinboard join delete <id>
```

Über MCP kann eine KI den Eingang lesen, freigeben und ablehnen, aber keine Links anlegen und keine Adressen sehen. Beiträge stammen von Unbekannten, das sagt ihr das Pinboard dazu. Lass sie trotzdem nicht unbeaufsichtigt entscheiden.
