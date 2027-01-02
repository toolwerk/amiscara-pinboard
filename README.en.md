# Amiscara Pinboard

[Deutsch](README.md) · **English**

Kanban board and sticky notes on one large canvas. Notes hang loose or sit in columns, and every note can be a board itself. Runs as one Docker container on your own server. Everything you can do with the mouse also works on the command line and through MCP.

![Board with three columns, loose notes and a sub-board](docs/en/bilder/board-hell.png)

**Status:** version 0.18.1. The [handbook](docs/en/README.md) explains everything in detail. The interface speaks English and German; each person gets the language of their browser.

## What it can do

**Canvas and notes**

- [Layout per board](docs/en/boards.md): mixed, columns only or loose only. Zoom, full screen, move in every direction
- [Notes](docs/en/zettel.md) with Markdown, checklists, images, colour, icon and a tick for done
- [Due date with time and reminder](docs/en/erinnerungen.md)
- [Arrows between notes and named areas](docs/en/pfeile-und-bereiche.md) on the canvas
- [Drawing](docs/en/zeichnen.md) with mouse, finger or pen, also across notes
- [Files](docs/en/anhaenge.md) on every note
- Every note can [be a board itself](docs/en/boards.md#boards-in-boards) and then shows “n of y done”
- [One note on several boards](docs/en/mehrere-boards.md): with the project and in the weekly plan, content and tick the same everywhere
- [Custom fields](docs/en/felder.md) such as amount or hours, with totals per column and board
- [Tidy up with one button](docs/en/aufraeumen.md): side by side, by colour, tag, person or due date
- [Tags, filters, multiple selection and archive](docs/en/viele-zettel.md) for full boards, and [what is left lying fades](docs/en/viele-zettel.md#fading)
- [Templates and notes that come back](docs/en/vorlagen-und-wiederholung.md)
- [Calendar](docs/en/kalender.md) across all boards, [to subscribe to in your own calendar](docs/en/kalender-abo.md), and [weekly review](docs/en/rueckblick.md), also by email on Mondays
- [Rules per board](docs/en/regeln.md): “When a note comes into ‘In progress’, whoever moves it becomes the assignee”, also by time: “three days overdue, then pink”
- [Timed round with face-down notes](docs/en/workshop.md): first everybody writes on their own, then the notes are turned over
- [Voting with dots](docs/en/abstimmen.md) and sorting the notes by the result
- [Presenting](docs/en/praesentieren.md): the canvas on a projector, area by area
- [Printing and PDF](docs/en/drucken.md): the canvas for the wall, notes to cut out, or a list
- [Import](docs/en/import.md) from Trello, Nextcloud Deck and other Pinboards
- [A search field that also does things](docs/en/befehlsleiste.md): `new Replace lamp tomorrow #Tech`
- [Sharing from your phone](docs/en/teilen-vom-handy.md): a link, text or photo from another app becomes a note
- [Dictation](docs/en/diktat.md): press `D`, say the title, done
- [History](docs/en/boards.md#history-and-undo) with undo for every change, wherever it came from

**In a team**

- [Several people at the same time](docs/en/zusammenarbeit.md) on one canvas, with mouse pointers and protection against overwriting each other
- Share boards with people and groups: read, comment, edit, manage
- [Read link](docs/en/lese-link.md): show a board to people without an account
- [Contribution link](docs/en/mitmach-link.md): people without an account contribute through an address or a QR code, with approval
- [Email to the board](docs/en/mail-ans-board.md): forwarded emails become notes, with attachments
- [Assignee, helpers, “My notes” and comments](docs/en/zustaendige-und-kommentare.md) with `@name`
- [Notifications](docs/en/benachrichtigungen.md) with a bell, in the browser, by email or with ntfy to your phone

**Connected**

- [Nextcloud](docs/en/verbindungen.md#nextcloud): notes as tasks or events, both ways
- [GitHub](docs/en/verbindungen.md#github): a note as an issue including comments, or a whole board with a repo
- [AI on the board](docs/en/ki.md): split notes into tasks, summarise boards, turn minutes into notes. With Claude or a model in your own network, allowed per board, always only as a suggestion
- [Webhooks](docs/en/webhooks.md): every change at once to n8n, Node-RED or a script of your own
- [Command line](docs/command-line.md) (German), [MCP and API](docs/en/mcp-und-api.md): everything you can do with the mouse, with separate access for AI and scripts

**Running it**

- Manage [people, groups and services](docs/en/verwaltung.md) in the browser, sign in with a password and a [second factor](docs/en/zweiter-faktor.md), a [passkey](docs/en/passkey.md) or through [Keycloak](docs/en/keycloak.md)
- [Backup every night](docs/en/sicherung-und-export.md), export per board as Markdown and JSON
- [Light and dark](docs/en/darstellung.md), choice of accent colour, background, pattern and language, [installable as an app](docs/en/als-app.md)

| A note with comments and links | My notes |
|---|---|
| ![Open note with checklist, comments, task and event](docs/en/bilder/zettel.png) | ![All open notes of a person, by due date](docs/en/bilder/meine-zettel.png) |
| **Dictation** | **Notifications** |
| ![Open note whose text is being dictated](docs/en/bilder/diktat.png) | ![The bell with new messages](docs/en/bilder/glocke.png) |
| **Several notes at once** | **Filter** |
| ![Three selected notes with the bar for shared changes](docs/en/bilder/auswahl.png) | ![Board filtered by a tag](docs/en/bilder/filter.png) |
| **Calendar** | **Search and do** |
| ![Month view with notes from all boards](docs/en/bilder/kalender.png) | ![The search field creates a note with date and tag](docs/en/bilder/befehlsleiste.png) |
| **Arrows and areas** | **Files on a note** |
| ![Canvas with two named areas and notes joined by arrows](docs/en/bilder/pfeile.png) | ![Open note with two attached files](docs/en/bilder/anhaenge.png) |
| **Voting** | **Presenting** |
| ![Board with a running vote, some notes carry dots](docs/en/bilder/abstimmen.png) | ![One area fills the screen](docs/en/bilder/praesentieren.png) |
| **Rules per board** | **Import** |
| ![Four rules of a board](docs/en/bilder/regeln.png) | ![Dialog for importing from Pinboard, Trello and Nextcloud Deck](docs/en/bilder/import.png) |
| **Contributing without an account** | **Drawing** |
| ![The page on a phone and the poster with a QR code](docs/en/bilder/mitmachen.png) | ![Canvas with a circled note and a drawn arrow](docs/en/bilder/zeichnen.png) |
| **AI splits a note** | **Email to the board** |
| ![Suggestions of the AI with ticks to choose from](docs/en/bilder/ki-aufgaben.png) | ![The address of a board in the share dialog](docs/en/bilder/mail-ans-board.png) |
| **Round with face-down notes** | **Custom fields with totals** |
| ![Canvas with a clock and face-down notes](docs/en/bilder/runde.png) | ![Board with amounts and totals](docs/en/bilder/felder.png) |
| **Tidying up** | **One note on several boards** |
| ![Loose notes ordered by colour](docs/en/bilder/aufraeumen.png) | ![Note that is also on another board](docs/en/bilder/mehrere-boards.png) |
| **What is left lying fades** | **Subscribe to the calendar** |
| ![Canvas on which notes untouched for a while lose their colour](docs/en/bilder/verblassen.png) | ![Dialog with the address for your own calendar](docs/en/bilder/kalender-abo.png) |
| **Printing** | **Webhooks** |
| ![Preview of the canvas on one sheet](docs/en/bilder/drucken-tafel.png) | ![Two webhooks with their last deliveries](docs/en/bilder/webhooks.png) |
| **Read link for guests** | **Signing in with a passkey** |
| ![The board as a guest sees it](docs/en/bilder/gast.png) | ![Sign-in page with the button for passkeys](docs/en/bilder/anmelden.png) |
| **Dark** | **Loose only** |
| ![The board in dark mode](docs/en/bilder/board-dunkel.png) | ![Canvas without columns](docs/en/bilder/anordnung-frei.png) |

![Board, note and My notes on a phone](docs/en/bilder/handy.png)

## Setting it up

There is no ready-made image to download yet, you build the container yourself:

```sh
git clone https://github.com/toolwerk/amiscara-pinboard
cd amiscara-pinboard
scripts/toolwerk-dist.sh     # gets the parts of the interface, needs access to toolwerk/toolwerk-ui
cp .env.example .env         # set address and port
docker compose up -d --build
```

Then open `http://localhost:8080` and create the first account. Best do that right away: until then anybody who can reach the address can do it.

Everything else, such as reverse proxy, variables and lost passwords, is under [Setting up and updating](docs/en/einrichten.md).

**Installing a new version:** `git pull`, `scripts/toolwerk-dist.sh`, then `docker compose up -d --build`. The data stays, the database is adapted when the server starts.

## Command line and MCP

The program in the container is also the command line. You get a token under Settings, My access. The command line itself speaks German; its commands and options are English.

```sh
export PINBOARD_URL=https://pinboard.example.org PINBOARD_TOKEN=pin_…
pinboard add "Replace lamp" --board "Village cinema" --due 2027-01-08 --assignee ich
pinboard mine
pinboard comment add 48 "@Berta Example, does Saturday work?"
pinboard done 48
```

For an AI, create a service with a token under Settings, Services and share the boards you want with it. Then, for example:

```sh
claude mcp add --transport http pinboard https://pinboard.example.org/mcp --header "Authorization: Bearer pin_…"
```

## Development

```sh
scripts/toolwerk-dist.sh
cargo test
cargo run -p pinboard-app -- serve
```

`scripts/durchspielen.py` uses the interface in Chromium, Firefox and WebKit and checks the result. `scripts/messen.py` measures full boards.

Without access to Toolwerk UI the tests run with `PINBOARD_WITHOUT_TOOLWERK=1`. The interface then has no look and can't be played through.

[Architecture](docs/architektur.md) and [concept](docs/konzept.md) are in German.

## License

[AGPL-3.0](LICENSE). Toolwerk UI, the basis of the interface, is not part of it and not in the repo.
