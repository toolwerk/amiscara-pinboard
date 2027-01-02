# Drawing

![Canvas with a circled note, a highlight and a drawn arrow, at the bottom the pens](bilder/zeichnen.png)

Circle, underline, quickly sketch something: on the canvas you draw with mouse, finger or pen, also across notes and columns. This works in the layouts “Mixed” and “Loose only”.

“Draw” in the toolbar or the key `Z` switches it on. The bar then shows the pens:

| | |
|---|---|
| Pen | five colours, thin, medium and thick |
| Highlighter | wide and see-through, in the same colours |
| Eraser | takes away every stroke it touches as a whole |
| Undo | also `Ctrl Z` or `⌘ Z`, stroke by stroke |
| Finish | or Esc. After that you can handle notes again |

The browser remembers colour and thickness. Black is white in dark mode, so that it stays visible.

## Tablet and pen

With two fingers you move the canvas, with one you draw. Once a pen has been used, only the pen draws: a finger then moves the canvas, and the palm of your hand leaves nothing behind.

On a phone Pinboard shows the notes as a list. Drawings are not visible there.

## Good to know

- Others see a stroke as soon as it is finished. It is also there with a [read link](lese-link.md), when [presenting](praesentieren.md) and when [printing](drucken.md).
- If the middle of a stroke is in an [area](pfeile-und-bereiche.md#areas), it comes along when you move the area. It isn't tied to a note. If a line is to follow notes, use an [arrow](pfeile-und-bereiche.md#arrows).
- Every stroke is in the [history](boards.md#history-and-undo). The drawing comes along when copying, exporting and importing.
- If you change the board to “Columns only” it disappears, but it is back when you change the layout again.
- A board holds up to 3000 strokes.

## Command line

```sh
pinboard ink add "Summer party" 100 100 300 100 300 200 --color red --width 5
pinboard ink add "Summer party" 100 300 280 300 --color orange --width 18 --marker
pinboard ink delete "Summer party"         # wipe everything off
```

Points are given as x and y one after the other, a note is 232 wide. Through [MCP and API](mcp-und-api.md) the operations are called `stroke_create` and `stroke_delete`, so an AI can circle something too.
