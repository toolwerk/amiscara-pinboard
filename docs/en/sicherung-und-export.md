# Backup and export

## The nightly backup

![List of backups with Back up now](bilder/sicherung.png)

Every night from 3 am the server copies its database while it keeps running. The copy is checked before it counts. If the server was off at night, it catches up when it starts. Under Settings, Backup the administration sees all copies, any error and the button “Back up now”.

| Variable | Meaning | Default |
|---|---|---|
| `PINBOARD_BACKUP_DIR` | Folder for the copies | `/data/sicherungen` |
| `PINBOARD_BACKUP_KEEP` | So many are kept, `0` switches off the nightly one | `14` |
| `PINBOARD_TIMEZONE` | What “at night” goes by | `Europe/Berlin` |

**What is in it:** all boards, notes, images, files, comments, accounts and the history. Whoever has a backup can read everything.

**What is not in it:** the file `pinboard.key` next to the database. It encrypts the access details for Nextcloud, GitHub and ntfy. Keep it separately once. Without it everything else works, only these connections must be set up again. [Read links](lese-link.md) then stay valid, but their addresses can no longer be shown.

## Keeping the copies elsewhere

In the same volume backups help against mistakes but not against a broken disk. This puts them into a folder on the host that the rest of your backup takes along:

```yaml
# compose.override.yaml
services:
  pinboard:
    environment:
      PINBOARD_BACKUP_DIR: /backups
    volumes:
      - ./backups:/backups
```

The container runs without root, the folder must belong to it: `mkdir backups && sudo chown 65532:65532 backups`.

Copy the key file out once: `docker compose cp pinboard:/data/pinboard.key .`

## Restoring

```sh
docker compose stop
docker run --rm -v amiscara-pinboard_pinboard:/data busybox sh -c '
  cd /data
  for f in pinboard.sqlite*; do mv "$f" "old-$f"; done
  cp sicherungen/pinboard-2027-01-01-030017.sqlite pinboard.sqlite
  chown 65532:65532 pinboard.sqlite'
docker compose start
```

The old state stays as `old-pinboard.sqlite`. `docker volume ls` shows the name of the volume. A backup from an older version is adapted when the server starts.

## Backing up by hand

On the server, also while it is running:

```sh
docker compose exec pinboard pinboard backup /data/before-the-change.sqlite
```

## Taking a board with you

Board options, “Export” downloads a ZIP file. For the board and every sub-board you may see it contains:

- a **Markdown file** to read and work with, for example in Obsidian: columns as headings, notes with text, due date, assignee, arrows and comments
- a **JSON file** with all details, including colour, place on the canvas, icon, repetition, areas, strokes and [rules](regeln.md)
- the folders `bilder` and `anhaenge`

The export only needs the permission “Read”. The ZIP file can be [imported again on any Pinboard](import.md#from-pinboard), which creates a new board. To bring everything back to an old state, use the backups.

```sh
pinboard export "Garden shed" > garden-shed.md
pinboard export "Garden shed" --format json --out garden-shed.json
pinboard import garden-shed.json
pinboard backups list
pinboard backups now
```
