# Custom fields with totals

![A board with the fields amount, hours and place, at the top the totals](bilder/felder.png)

A board gets its own details for its notes: what does it cost, how long does it take, where is it. Pinboard adds up the numbers.

## Creating fields

![The fields of a board](bilder/felder-anlegen.png)

Board options, “Fields”, “Create field”. There are three types:

- **Number**, with a unit such as €, h or m². Only numbers have a total.
- **Choice** from options you define
- **Text**, up to 200 characters

Name, unit and options can be changed later, the type can't. A board has at most 20 fields. If you delete a field, it disappears from all notes; “Undo” brings it back with its content.

## Filling in

In the open note the fields are on the right with the properties. You can write amounts the way you are used to: with an English interface `1,250.50`, `1250.5` and `€1,250.50` are the same. With a German one it is `1.250,50`.

What is filled in appears on the note on the canvas.

## Totals

- **Column:** below its title
- **Board:** at the top next to “n of y done”, with the part of the notes that are still open

Notes in the archive don't count, and a [filter](viele-zettel.md) doesn't change the total.

## When notes move

On another board a note keeps the values for which there is a field with the same name. If it is on [several boards](mehrere-boards.md), it has its own values on each. [Copies, templates](vorlagen-und-wiederholung.md), [export and import](sicherung-und-export.md) take the fields along.

## Command line

```sh
pinboard field add "Summer party" Amount --unit €
pinboard field add "Summer party" Place --kind choice --options Hall,Fairground
pinboard field set 48 Amount=380 Place=Hall
pinboard field set 48 Place=
pinboard field list "Summer party"       # with the totals
```

Command line, MCP and API read text numbers the German way: a lone point with three digits behind it, as in `1.200`, divides thousands.
