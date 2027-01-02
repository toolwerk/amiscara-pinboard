# Templates and repetition

## Notes that come back

![Note that repeats every two weeks](bilder/wiederholen.png)

If a note has a due date, “Repeat” is below it: every day, Monday to Friday, every week, every 2 weeks, every month, every 3 months or every year. On the canvas a circle of two arrows shows it.

When it is done, the next one with a new date is there at once, in the column the old one was in. The old one stays as done.

- **What comes along:** text, images, files, colour, icon, tags and the assignee. The checklist is open again. If the note points to a board, so does the new one.
- **What doesn't:** comments and a linked issue. Task and event in Nextcloud are created anew for the new note, in the same list.
- **The new date** counts from the due date, not from when it was done. Dates that have already passed are skipped.
- **End of the month:** the 31st becomes the 28th in February and the 31st again in March.
- “Undo” takes back both, marking it as done and the new note.

Through command line, MCP and API other intervals work too, such as `3 week` or `10 day`.

## Board templates

![New board from a template](bilder/vorlage.png)

Every board can be a template: board options, “Make it a template”. After that you can choose it when creating new boards. A template stays an ordinary board, you change it like any other.

The new board gets columns, notes, images, files, arrows, areas, checklists, tags and all sub-boards you may see, up to 50 boards. Everything is open again. Due dates, assignees, comments, links and archived notes stay with the template.

[Sharing](zusammenarbeit.md) decides who may use the template: reading is enough. The new board belongs to you. If it is created on another board, the same permissions apply as on that one.

## Copying

- **Copy board** in the board options does the same with a board that is not a template.
- **Copy** in the menu of a note puts an open copy next to it.

## Command line

```sh
pinboard add "Take out the bins" --board House --due 2027-01-05 --repeat week
pinboard edit 48 --repeat "2 week"
pinboard edit 48 --repeat ""                  # doesn't come back
pinboard template "Opening party"
pinboard copy-board "Opening party" "Summer party" --parent Overview
pinboard copy 48
```
