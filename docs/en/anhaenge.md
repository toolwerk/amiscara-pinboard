# Attaching files

![Open note with two attached files](bilder/anhaenge.png)

Files fit on every note: quotes, plans, minutes.

## Attaching

- Press “Image or file” in the open note,
- drag files into the open note, or
- paste them with Ctrl or Cmd and `V`.

Several at once work. Images in PNG, JPEG, GIF and WebP go into the text and are [visible there](zettel.md#images), everything else is a list below it. On the canvas a paper clip shows how many files a note has.

A file may be 25 MB, a note may have at most 50.

## Opening and deleting

A click on the name downloads the file. The browser never shows it directly on a page of Pinboard, so that somebody else's file can't run anything there. Pinboard doesn't check for viruses.

Delete with the cross; “Undo” brings the file back. That is why its content stays in the database. So deleting doesn't free any space.

## Who sees them

Whoever may see the board may download the files. Attaching and deleting needs the permission “Edit”. If you put a note on another board, the sharing of that board applies.

## Where they are

Files are in the database and so in every [backup](sicherung-und-export.md). Many large files also make every backup that much larger. If you copy a note or a board, the content isn't stored a second time.

Files are not synced with Nextcloud and GitHub. In an export they are in the folder `anhaenge`.

## Command line and AI

```sh
pinboard file add 48 Quote.pdf
pinboard note 48                        # also shows the ids of the files
pinboard file get <id> Quote.pdf
pinboard file read <id>                 # print text files directly
pinboard file delete <id>
```

Through MCP `file_add` attaches a file. `file_get` returns text files up to 200 KB as text, others up to 8 MB as Base64.
