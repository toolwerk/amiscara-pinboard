# Time and reminder

![Open note with due date, time and reminder](bilder/uhrzeit.png)

If a note has a date, “Time” is below it on the right of the open note. It is optional. The canvas then says “Tomorrow, 15:30”, and the note is overdue from that time on, not only on the next day.

- **Another day:** if you drag the note to another day in the [calendar](kalender.md), the time stays.
- **All day again:** empty the time. If you remove the date, the time goes too.
- **Repeat:** a [note that comes back](vorlagen-und-wiederholung.md#notes-that-come-back) keeps its time and reminder.

## Reminding

With the time comes a reminder, at first “At the time”. You can choose 5, 15 and 30 minutes, 1 and 2 hours, one day and one week before, or “Never”. On the canvas a bell instead of the calendar sheet shows that there is a reminder.

| | |
|---|---|
| Who gets it | the assignee. If there is none, whoever set the reminder |
| Where it appears | in the bell, and in the ways you switched on under [Notifications](benachrichtigungen.md) |
| When | to the minute in bell and browser. Email and ntfy come about two minutes later, and only if you haven't read it by then |
| No longer needed | if the note is done, deleted or moved to another date, nothing comes, and an old reminder disappears |

A note with a reminder only reports at that time, not at 7 in the morning as well. If the server was off at the time in question, it catches up on reminders of the last twelve hours.

## Time zone

Times are in the time zone of the server, `PINBOARD_TIMEZONE`, by default `Europe/Berlin`. Whoever looks at the board from another time zone sees the same time as everybody else.

## Nextcloud and GitHub

If the note is [linked with Nextcloud](verbindungen.md#nextcloud), the time goes along both ways. GitHub issues know no due date.

## In the search field

```
new Pick up tomorrow at 3 pm
new Rehearsal on Friday 19:30 @me
48 at 9 am
```

Without a day, the next time the clock shows this is meant. If the note already has a date, `48 at 9 am` only changes the time.

## Command line

```sh
pinboard add "Pick up" --board "Garden shed" --due 2027-01-08 --time 15:30
pinboard edit 48 --time 16:00 --remind 30     # 30 minutes before
pinboard edit 48 --remind -1                  # no reminder
pinboard edit 48 --time ""                    # all day again
pinboard change 48 49 --due "2027-01-09 08:00"
```

Through [MCP and API](mcp-und-api.md) the fields are called `due` (also `2027-01-08 15:30`), `time` and `remind` in minutes.
