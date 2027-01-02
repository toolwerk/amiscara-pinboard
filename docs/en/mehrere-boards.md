# One note on several boards

![A note that is also on another board](bilder/mehrere-boards.png)

The task belongs to the project and is in your weekly plan as well: put the same note on both boards instead of copying it.

Use “Also on another board” in the menu of the note, or “Is also on” in the open note. You need the permission “Edit” on both boards. A note is on at most 20 boards, once on each.

| The same everywhere | Its own on every board |
|---|---|
| Title, text, colour, icon, images | Column and place on the canvas |
| Done, due date, reminder, repetition | Archive |
| Assignee, helpers, tags | [Custom fields](felder.md) |
| Comments and files | Arrows, dots of a vote |
| The board it stands for | Links with Nextcloud and GitHub |

If somebody ticks it, that applies everywhere, and on every board the note moves to the column for finished notes if there is one.

## Who sees what

Permissions apply per board as always. Whoever sees only one of the boards sees the whole note there, with comments and files, but doesn't learn that it is somewhere else too. So only put a note where its content may be read.

In “My notes”, “Due”, calendar, review and search it appears only once.

## Taking off and undoing

“Take off this board” removes it only there. It is only gone once it has been deleted from the last board.

A change is in the [history](boards.md#history-and-undo) of every board. It can be undone where it happened, and then that applies everywhere again. On the others the entry says “on another board”.

[Rules](regeln.md) and [webhooks](webhooks.md) of the other boards notice the change too. Rules only run there if the person who changed something may also edit there.

## Command line

```sh
pinboard also 48 "Weekly plan"
pinboard also 48 "Weekly plan" --column "To do"
```

`pinboard delete` with the number the note has on the other board takes it off there again.
