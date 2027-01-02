# Keeping many notes under control

## Tags

The tags are on the right in the open note. Type and press Enter, separate several with commas. The field suggests what the board already knows. Upper and lower case don't count twice: “garden” becomes “Garden” if the board knows it that way.

- At most 20 per note, each up to 40 characters.
- They belong to the note, not to the board. A tag disappears once no note carries it any more.
- `#Garden` in the search field finds the tag on all boards; without `#` it also searches title and text.

## Filters

![Board filtered by a tag](bilder/filter.png)

“Filter” at the top only shows what matches: open notes only, certain tags, people or colours. Within a group one match is enough, between the groups everything must match. So “Outside” and “Shopping” shows both, together with “Berta” only those of them that belong to Berta.

The dark button next to it says how many notes are visible right now and clears the filter. The filter only applies to you, and only until you change boards.

## Fading

![Canvas on which notes untouched for a while lose their colour](bilder/verblassen.png)

On a full canvas you don't notice what has been hanging there for weeks. Under board options, “Fade”, you can set after how many days without a change a note loses colour. It happens in three steps: with 14 days after 14, 28 and 42. The text stays easy to read, and the note says how long nothing has happened when you point at it and at the top of the open note.

- **Freshening up:** every change to the note counts, including moving it and a new comment.
- **Not affected** are finished notes, notes with a due date still ahead, and notes with a board behind them.
- The setting applies to everybody on the board, is in the history and goes along when copying. Guests with a [read link](lese-link.md) see the full colours.

If you prefer a list: the [weekly review](rueckblick.md) names what has not changed for more than 30 days. And a [rule](regeln.md) can give notes that are left lying to somebody by itself.

## Changing several at once

![Three selected notes, at the bottom the bar with the actions](bilder/auswahl.png)

| Selecting | How |
|---|---|
| One by one | Hold Ctrl, Cmd or Shift and click |
| With the keyboard | Space on a note |
| Several in one go | Hold Shift and drag a frame on the canvas |
| On your phone | “Select” in the menu of the note, then tap others |
| All | in the bar under the three dots |

The bar at the bottom marks all of them as done, puts them into a column or on another board, changes colour, tags, assignee and date, archives or deletes them. Under the three dots it also puts an [area](pfeile-und-bereiche.md#areas) around them. If you drag a selected note, the others come along and keep their distance from each other.

All of it is **one** change in the history. One “Undo” takes it back for all. Esc clears the selection. At most 200 notes at once.

## Archive

![Archive of a board with search](bilder/archiv.png)

Finished notes don't have to stay on the canvas. They get into the archive through the menu of the note, through the menu of the column for finished notes (“Archive all”) or by themselves: in the archive you can set after how many days finished notes are put away at night.

- Archived notes still count: “7 of 9 done” stays right.
- Open the archive with the button “archived” at the top or through the board options. The search finds archived notes too.
- “Bring back” puts a note on the canvas again. If you reopen it, it also comes back.
- Open notes can't be archived.

## Command line

```sh
pinboard tag 48 Garden Urgent
pinboard tag 48 Urgent --remove
pinboard tag                                  # all tags
pinboard search "#Garden"
pinboard change 48 49 50 --column "In progress" --assignee ich
pinboard change 48 49 --add-tags Garden --due 2027-01-15
pinboard delete 51 52
pinboard fade "Garden shed" 14                # 0: no more
pinboard archive done "Garden shed" --days 7
pinboard archive auto "Garden shed" 30
pinboard archive list "Garden shed" --query wood
```

## How many notes can it take?

5000 notes on one board have been tried. Everything works, just not everywhere at once any more:

| | 500 | 2000 | 5000 |
|---|---|---|---|
| Open the board | 0.8 s | 1.4 s | 2.6 s |
| Move the canvas, per frame | 0.02 s | 0.03 s | 0.04 s |
| Drop a note | 0.1 s | 0.3 s | 1.6 s |
| Show somebody else's change | hardly measurable | 0.2 s | 0.5 s |

Measured in Chromium without a graphics card on a small server; an ordinary computer is more likely faster.

- **Up to about 2000 notes** you hardly notice. Above that, use the archive and [sub-boards](boards.md#boards-in-boards).
- The first thing to get slow is the view of everything: at 25 percent zoom thousands of notes are visible at once and all have to be drawn.
- What is in the archive doesn't count, and on a phone only one column is loaded at a time.
