# Zuständige und Kommentare

## Wer sich kümmert

Im geöffneten Zettel steht rechts „Zuständig“. Zur Wahl stehen alle, die das Board sehen dürfen, auch eine KI. Es ist immer genau eine Person oder niemand. Auf der Tafel erscheint ihr Gesicht auf dem Zettel. Schneller geht „Selbst übernehmen“ im Menü des Zettels.

Wer einen Zettel bekommt, hört davon über die [Benachrichtigungen](benachrichtigungen.md).

## Meine Zettel

![Meine Zettel, geordnet nach Fälligkeit](bilder/meine-zettel.png)

Die Person in der linken Leiste öffnet alle offenen Zettel, für die du zuständig bist, über alle Boards und nach Fälligkeit geordnet. Abhaken geht direkt dort.

## Kommentare

![Kommentare, im Feld wird gerade ein Name vorgeschlagen](bilder/kommentare.png)

Kommentare stehen unter dem Text des Zettels. Sie sind Markdown wie der Text. Strg oder Cmd und Eingabe schickt ab, das Mikrofon schreibt mit. Ein angefangener Kommentar bleibt stehen, wenn du den Zettel schließt und wieder öffnest, solange die Seite offen ist.

- **@Name** sagt jemandem Bescheid. Nach dem `@` schlägt das Feld Personen und Gruppen des Boards vor. Eine Gruppe ruft alle ihre Mitglieder. Wer das Board nicht sehen darf, wird auch nicht gerufen.
- Auch im Text eines Zettels wirkt `@Name`, aber nur beim ersten Mal.
- **Wer sonst davon hört:** die zuständige Person und alle, die den Zettel schon kommentiert haben.
- **Ändern** kann nur, wer den Kommentar geschrieben hat. **Löschen** kann das auch, wer das Board verwaltet. Über den Verlauf holt ihn nur zurück, wer ihn geändert oder gelöscht hat.
- Kommentieren braucht das Recht „Bearbeiten“.

Kommentare können mit einem verknüpften Issue bei GitHub mitgehen. Das ist ausgeschaltet, bis jemand es einschaltet: siehe [Kommentare und GitHub](verbindungen.md#kommentare).

## Command Line

```sh
pinboard assign 48 ich
pinboard assign 48 "Berta Beispiel"
pinboard assign 48                       # niemand mehr
pinboard mine
pinboard comment add 48 "@Berta Beispiel, passt das so?"
pinboard note 48                         # zeigt auch die Kommentare mit ihrer Nummer
pinboard comment edit 7 "Hat sich erledigt"
```
