# Tidying up

![Loose notes ordered by colour, and the menu Tidy up](bilder/aufraeumen.png)

After a round the loose notes lie all over the place. “Tidy up” in the bar at the bottom puts them in order:

- **Side by side:** in the order in which they are now
- **By colour**, **By tag** or **By person:** each group is a block of its own. With several tags the first one counts, with people the assignee
- **By due date:** most urgent first

Notes in columns stay where they are. Notes in an [area](pfeile-und-bereiche.md#areas) stay in their area. If it isn't high enough, it grows. The others are put in order where they are. If something were in the way there, they move next to columns and areas.

You can also tidy up only a part:

- **One area:** through the menu of the area
- **Selected notes:** [select several](viele-zettel.md), then “More actions”

[Arrows](pfeile-und-bereiche.md) come along. [Drawings](zeichnen.md) stay where they are, so circled notes may be somewhere else afterwards.

All of it is one step in the [history](boards.md#history-and-undo); “Undo” puts every note back in its place.

## Command line

```sh
pinboard tidy Ideas
pinboard tidy Ideas --by color
pinboard tidy Ideas --by due --area Wishes
```

Through command line, MCP and API the server doesn't know the height of the notes exactly and estimates it.
