# Importing boards

![Dialog for importing with the three possible sources](bilder/import.png)

Pinboard takes over boards from three sources: from its own export, from Trello and from Nextcloud Deck. “Create board”, below it “Import from file”, or type `Import boards` into the [search field](befehlsleiste.md). Pinboard recognises by itself where the file comes from.

- From the left bar a board of its own is created.
- From the toolbar of a board (“Board”) a note is created there that points to the new board. It inherits the permissions of that board, and “Undo” takes back the whole import.

An import always creates new boards. It never changes existing ones, and the same file twice gives two boards.

## From Pinboard

The ZIP file from [“Export”](sicherung-und-export.md#taking-a-board-with-you) brings everything: columns, notes, arrows, areas, drawings, rules, images, files, comments, archive and the sub-boards that were part of the export. That is how a board moves to another server. A single JSON file works too, then without images and files.

## From Trello

Open the menu at the top right of the board, choose the item for printing, exporting and sharing, then the export as JSON. If the browser only shows the content instead of downloading it, save the page with `Ctrl S` or `⌘ S` as `.json`. This also works with the free Trello.

| In Trello | In Pinboard |
|---|---|
| Lists | Columns. If one is called “Done” (or “Erledigt”, “Fertig”), its notes are done |
| Cards with description | Notes with text |
| Checklists | Checklists in the text, under their name |
| Labels | Tags. The first one decides the colour of the note |
| Due date | Day without a time |
| Archived cards and lists | Archive |
| Attachments | Links in the text, the files themselves stay with Trello |
| Comments | Comments. Trello only includes the latest thousand events of a board |

Cover images, votes, fields from power-ups and template cards are not included.

## From Nextcloud Deck

Deck exports on the server, with the name of the account:

```sh
occ deck:export alex > deck.json
# Nextcloud in a container:
docker compose exec -u www-data app php occ deck:export alex > deck.json
```

The file contains all boards of this account, and all of them come along. Columns, cards with description, tags, due date, done and comments are taken over. Deck doesn't write archived cards and attachments into the export.

Checked with Deck 1.16 on Nextcloud 32.

## People and times

- **Assignees** stay if an account here has exactly the same name and may see the new board. Otherwise the names are at the bottom of the note's text, and Pinboard tells you after the import who is missing. If a card has several people, the first becomes the assignee and the others become [helpers](zustaendige-und-kommentare.md#helpers).
- **Comments** belong to you after the import, since the accounts from there don't exist here. In front of each it says who wrote it and when.
- **Created and done** keep their old date. So the [weekly review](rueckblick.md) counts nothing twice.
- Nobody gets [notifications](benachrichtigungen.md) because of an import.

## Limits

At once 50 boards and 5000 notes are possible, the file may be 200 MB, unpacked 500 MB. If something goes wrong, nothing is left half done: either everything arrives or nothing.

## Command line and MCP

```sh
pinboard import garden-shed.zip
pinboard import trello.json --parent Overview
pinboard import deck.json
```

An AI imports with `board_import` and passes the content of the JSON file as text. ZIP files only work in the browser and on the command line.
