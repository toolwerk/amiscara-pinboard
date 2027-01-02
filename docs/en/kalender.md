# Calendar

![Month view with notes from all boards](bilder/kalender.png)

The calendar in the left bar shows all notes with a date, across all boards you may see. Finished ones are struck through, overdue ones have a red border.

- **Month or week:** switch at the top right. The week also shows the board and the assignee of each note.
- **Turn pages** with the arrows, “Today” jumps back.
- **Time:** if the note has one, it is shown here in front of the title. More about it under [Time and reminder](erinnerungen.md).
- **Subscribe:** shows the notes [in your own calendar](kalender-abo.md), for example on your phone.
- **Narrow down:** “Only mine” shows what is assigned to you. Next to it you can choose a single board. The browser remembers both.

## Changing the date

Drag a note to another day, and it gets that date. A time stays. “Undo” at the bottom puts it back. With the keyboard: select the note, then Shift and the arrow keys. Left and right move it by a day, up and down by a week.

On boards you may only read, the notes stay where they are. If a note is linked with Nextcloud, the new date [goes there too](verbindungen.md#nextcloud).

## Creating notes

Double-click a day or use the plus in its corner. Enter a title, choose a board, a time if you like, done.

A click on a note opens it on its board. Notes without a date and templates are not in the calendar. Of [notes that come back](vorlagen-und-wiederholung.md#notes-that-come-back) only the next date is there.

## On your phone

There the calendar is a list of the days on which something is due. You change the date in the open note.

## Command line

```sh
pinboard calendar                                   # the next 30 days
pinboard calendar --from 2027-02-01 --to 2027-02-28 --board "Village cinema"
pinboard calendar --mine
pinboard edit 48 --due 2027-02-12
```
