# Boards

A board is a canvas with notes. Every person has an “Overview” of their own where everything begins.

![Board with three columns, loose notes and a sub-board](bilder/board-hell.png)

## Three layouts

You can change the layout at any time under the board options (three dots at the top right). Nothing is lost: notes remember their place and column in case you switch back.

| Layout | What it does |
|---|---|
| **Mixed** | Columns and loose notes next to each other on one canvas |
| **Columns only** | Classic Kanban, every note is in a column |
| **Loose only** | Canvas without columns, every note hangs where you want it |

| Columns only | Loose only |
|---|---|
| ![Kanban board with columns](bilder/anordnung-spalten.png) | ![Canvas with loose notes](bilder/anordnung-frei.png) |

## Columns

- New boards start with “To do”, “In progress” and “Done”.
- Create columns in the toolbar at the bottom. Rename and delete them in the menu of the column.
- In the mixed layout you can move columns by their head.
- One column can be the one for finished notes. Ticked notes then move there, and reopened ones return to their old place.
- **Limit:** in the menu of the column you set how many notes it should have. The head then shows “4 of 5”, and the number turns red when there are too many. You can still move notes there. Notes hidden by a filter are counted too.
- If a column is deleted, its notes stay.

![The column “In progress” has more notes than it should](bilder/hoechstzahl.png)

## Boards in boards

![Sub-board with breadcrumbs and the tree in the sidebar](bilder/unterboard.png)

Every note can become a board (“Turn into a board”). The note then shows how far the board has got: “1 of 3 done”. “Board” in the toolbar creates a new one as a note right away. “Link to a board” makes a note point to a board that already exists.

The sidebar shows all boards as a tree that you can expand and collapse. Other people's boards are under “Shared with me”.

## Moving around

- Drag the background to move the canvas in any direction.
- Zoom from 25 to 200 percent: buttons at the bottom, or Ctrl or Cmd with the mouse wheel.
- The full-screen button hides everything except the canvas.
- Double-click the canvas to create a note right there.

[Arrows show how things belong together, and named areas](pfeile-und-bereiche.md) structure the canvas.

## Searching

![Search field with one result](bilder/suche.png)

Ctrl or Cmd and `K` jumps to the search field. It searches the titles and texts of all boards you may see. The field can also [do things](befehlsleiste.md), such as create a note.

The clock in the left bar shows everything that is due in the next seven days or already overdue. The [calendar](kalender.md) looks further ahead.

![List of notes due across all boards](bilder/faellig.png)

## History and undo

![History of a board with undo buttons](bilder/verlauf.png)

Every change is in the history: what, by whom, when and how (browser, command line, MCP, Nextcloud, GitHub). “Undo” next to an entry takes back that single change, even an older one. If somebody has changed the same place since, Pinboard says so and leaves it alone. “Undo” in the toolbar takes back your own last change.

What goes into the archive by itself at night carries “by itself” in the history.

Everybody reads the history in their own [language](darstellung.md#language).

## Board options

![Menu with layout, archive, copy, template, export and delete](bilder/board-optionen.png)

- **Connect to a GitHub repo:** see [Nextcloud and GitHub](verbindungen.md#github)
- **Archive:** see [Keeping many notes under control](viele-zettel.md#archive)
- **Copy board, make it a template:** see [Templates](vorlagen-und-wiederholung.md#board-templates)
- **Webhooks:** see [Webhooks](webhooks.md)
- **Print:** see [Printing and PDF](drucken.md)
- **Export:** see [Backup and export](sicherung-und-export.md#taking-a-board-with-you)
- **Delete board:** see [Deleting and restoring](#deleting-and-restoring)

## Deleting and restoring

![Question when deleting a note with a board behind it](bilder/board-loeschen.png)

If you delete a note that has a board behind it, Pinboard asks:

- **Delete with board:** the board goes to the trash, with all sub-boards that only have a place there.
- **Only the note:** the board stays and is then in the sidebar without a place on a canvas. “Link to a board” gives it one again.

If another note still points to the board, it stays in any case. Boards managed by somebody else are never deleted along with a note.

“Undo” brings notes and boards back together. That works later too: the trash is under Settings, and “Restore” brings back the board with its sub-boards and its note. The trash is never emptied by itself.

“Delete board” in the board options does the same from the board. On the command line `pinboard delete 48 --with-board` deletes both.

## On your phone

![Board, note and My notes on a phone, light and dark](bilder/handy.png)

On narrow screens the board shows one column after the other. There you move notes through their menu.
