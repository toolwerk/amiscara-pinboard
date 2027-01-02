# Arrows and areas

![Canvas with two named areas and notes joined by arrows](bilder/pfeile.png)

Arrows show what depends on what, or what belongs together. Areas give a piece of the canvas a name. Freehand works too: [Drawing](zeichnen.md). Both exist in the layouts “Mixed” and “Loose only”.

## Arrows

**Drawing**

- Point at a note with the mouse. A blue dot appears at its right edge. Drag from there to the other note and let go.
- Or choose “Draw an arrow” in the menu of the note and then click the other note. Esc cancels.

An arrow is tied to its two notes and comes along when you move them. It can also lead into columns and out of them.

**Changing**

![Menu of an arrow: label, reverse direction, delete](bilder/pfeil-menue.png)

A click on the line or its label opens the menu: add a label (up to 60 characters), reverse direction, delete.

**Good to know**

- Both notes must be on the same board. Between two notes there is at most one arrow in each direction.
- If you put one of the two on another board, into the archive or into the trash, the arrow disappears from the canvas. When the note comes back, so does the arrow.
- Arrows don't sort or block anything. A note can be ticked off even if the one before it is still open.
- In the open note its arrows are listed on the right. A click jumps to the other note. That way you also see them on a phone and in the layout “Columns only”, where no lines are drawn.

## Areas

- **Creating:** “Area” in the toolbar at the bottom. It goes to a free place in view.
- **Around existing notes:** [select](viele-zettel.md#changing-several-at-once) several notes, then “Put an area around them” under the three dots in the bar.
- **Moving:** drag its head. Everything in it comes along, including columns, smaller areas and [drawings](zeichnen.md).
- **Size:** drag the corner at the bottom right. The content stays where it is.
- **Renaming, colour, deleting:** in the menu under the three dots. When you delete it, the content stays.

A note belongs to an area when its top left corner is in it. There is nothing to enter: putting it there is enough.

Every change is in the [history](boards.md#history-and-undo). If you moved an area with its content, one “Undo” puts everything back.

## Command line

```sh
pinboard arrow add 48 49 --label "then"
pinboard arrow list "Garden shed"
pinboard arrow edit <id> --flip
pinboard area add "Garden shed" "Outside" --x 900 --y 60 --width 560 --height 360 --color green
pinboard area edit <id> --x 1200              # takes the content along
pinboard area edit <id> --x 1200 --alone      # leaves it where it is
```
