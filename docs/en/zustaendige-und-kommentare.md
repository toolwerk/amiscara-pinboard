# Assignees and comments

## Who takes care of it

“Assignee” is on the right in the open note. You can choose anybody who may see the board, including an AI. It is always exactly one person or nobody, so that it is clear whom to ask. Their face appears on the note on the canvas. “Take it on myself” in the menu of the note is quicker.

Whoever is given a note hears about it through the [notifications](benachrichtigungen.md).

## Helpers

![Note with one assignee and two helpers](bilder/helfer.png)

If several people take part, add them on the right of the note under “Helpers”, up to 20. “Help with it” in the menu of the note is quicker. On the canvas their faces are smaller and behind that of the assignee.

- Notes you help with also appear under “My notes”, in the [calendar](kalender.md) under “Only mine” and in the [weekly review](rueckblick.md).
- Helpers hear when they are added, and about new comments. Only the assignee is reminded of the due date.
- Whoever takes on a note is no longer a helper afterwards.
- In the [filter](viele-zettel.md) a name finds both: assignee and helper.

## My notes

![My notes, ordered by due date](bilder/meine-zettel.png)

The person in the left bar opens all open notes that are assigned to you or that you help with, across all boards and ordered by due date. You can tick them off right there.

## Comments

![Comments, a name is being suggested in the field](bilder/kommentare.png)

Comments are below the text of the note. They are Markdown like the text. Ctrl or Cmd and Enter sends, the microphone writes along. A comment you have started stays when you close the note and open it again, as long as the page is open.

- **@name** lets somebody know. After the `@` the field suggests people and groups of the board. A group calls all its members. Whoever may not see the board is not called.
- `@name` also works in the text of a note, but only the first time.
- **Who else hears about it:** the assignee, the helpers and everybody who has already commented on the note.
- **Editing** is only for whoever wrote the comment. **Deleting** is also possible for whoever manages the board. Only whoever changed or deleted it can bring it back through the history.
- Commenting needs at least the permission [“Comment”](zusammenarbeit.md#sharing-a-board).

Comments can go along with a linked issue on GitHub. That is switched off until somebody switches it on: see [Comments and GitHub](verbindungen.md#comments).

## Command line

```sh
pinboard assign 48 ich
pinboard assign 48 "Berta Example"
pinboard assign 48                       # nobody any more
pinboard helper add 48 "Carl Sample" ich
pinboard helper remove 48 ich
pinboard mine
pinboard comment add 48 "@Berta Example, is this all right?"
pinboard note 48                         # also shows the comments with their number
pinboard comment edit 7 "Settled"
```

`ich` means yourself.
