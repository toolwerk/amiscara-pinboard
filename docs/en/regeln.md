# Rules per board

![Four rules of a board, one of them paused](bilder/regeln.png)

What you do by hand with every note, the board can do itself: when a note comes into “In progress”, whoever moves it there becomes the assignee. When it gets urgent, it turns pink and is due tomorrow.

## Creating

![Form for a rule with when and then](bilder/regel-anlegen.png)

Board options, “Rules”, “Create rule”. Whoever may edit the board may do that. Everybody with access can see the rules.

**When a note …**

| Trigger | Also applies |
|---|---|
| comes into a column | when it is created there. Sorting within the column doesn't count |
| is new on the board | when it comes from another board or is created by [repetition](vorlagen-und-wiederholung.md#notes-that-come-back) |
| gets done | whether by tick, column or from Nextcloud and GitHub |
| gets a tag | when it is already created with it. Upper and lower case don't matter |

**Then …**

- **Assignee:** a certain person, “Whoever does it” or nobody
- **Helps with it:** adds [helpers](zustaendige-und-kommentare.md#helpers)
- **Due** in so many days, 0 is today
- Move **into another column**
- Change the **colour**
- Add or remove **tags**

Several together also work. An existing assignee stays, and so does an existing date. If the rule should replace both, tick “Also replace what is already there”.

## Rules by time

Three triggers don't depend on a change but on time:

| Trigger | Example |
|---|---|
| is overdue | Overdue for 3 days: colour pink |
| is due soon | Due in 2 days: tag “This week”. With 0 it applies on the day itself |
| stays in a column | In “In progress” for 14 days: move to “To do” |

- They only apply to open notes and run by themselves, also for notes that existed before the rule was created.
- Each runs **once per occasion**. If you undo what it did, it stays that way. Only a new date or a new stay in the column triggers it again.
- In the history they carry “by itself” and can be undone.
- “Whoever does it” doesn't exist here, since nobody does anything.
- A day changes by the time zone of the server (`PINBOARD_TIMEZONE`). In a column full 24 hours count.

## Good to know

- A tick in Nextcloud or a new issue from a [connected repo](verbindungen.md#github) triggers rules just like a click here.
- Rules apply to all ways: browser, command line, AI, Nextcloud and GitHub.
- **Undo** takes back the change and what the rule made of it in one step. The history says so: “‘Wood’ moved to ‘In progress’. Rule: assignee, colour”.
- **Rules don't trigger other rules.** So nothing can run in circles. If several rules apply to a change, they run in the order in which they were created.
- Undo, [import](import.md) and copying a board don't trigger rules.
- “Whoever does it” only fits when somebody does something themselves. If the change comes from Nextcloud or GitHub, the assignee stays as is.
- If the board has a column for finished notes, no rule moves a finished note out of it.
- If somebody becomes the assignee through a rule, the usual [notification](benachrichtigungen.md) comes.
- A board has at most 30 rules.

## Pausing and repairing

The tick in front of a rule pauses it without deleting it. If the column no longer exists or the person no longer has access, this is shown in red below the rule. It still does everything else, and nobody is held up in their work by it.

A [template or copy](vorlagen-und-wiederholung.md) brings its rules along, as does the [export](sicherung-und-export.md#taking-a-board-with-you) as JSON or ZIP.

## Command line and MCP

```sh
pinboard rule list "Garden shed"
pinboard rule add "Garden shed" --when column --column "In progress" --assign actor
pinboard rule add "Garden shed" --when tag --tag Urgent --color pink --due-in 1 --overwrite
pinboard rule add "Garden shed" --when created --add-tags New
pinboard rule add "Garden shed" --when overdue --days 3 --color pink
pinboard rule add "Garden shed" --when resting --column "In progress" --days 14 --to "To do"
pinboard rule off ID           # pause, on switches it on again
pinboard rule delete ID
```

Through MCP the operations are called `rule_list`, `rule_create`, `rule_update` and `rule_delete`.
