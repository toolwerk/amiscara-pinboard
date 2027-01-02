# Weekly review

![Review with numbers and the finished notes](bilder/rueckblick.png)

The review in the left bar shows for one week what has happened on all your boards:

| Part | Shows |
|---|---|
| Done | what was finished this week |
| Overdue | open notes whose date has passed |
| In the next seven days | what is due next |
| Unchanged for more than 30 days | open notes without a date that nobody has touched |
| Newly added | what was created this week |

With the arrows you go through the weeks. Older ones only have “Done” and “Newly added”, because the other parts refer to today. On Mondays the page opens with the past week, otherwise with the current one.

“Only mine” only shows notes that are assigned to you. “Copy as text” puts everything on the clipboard as Markdown, for example for minutes or an email. Who finished what is not counted: the review should show the work and not be a ranking.

If you reopen a finished note, it disappears from the review of its week.

## By email on Mondays

Under Settings, Notifications you can subscribe to the review, for your own notes or for all boards. It comes on Mondays after 7 am for the week before, for the first time on the Monday after you switched it on. If there was nothing to report, no email comes. If the server was off on Monday, it catches up on Tuesday.

The server needs [email sending](benachrichtigungen.md#email) for this.

## Command line

```sh
pinboard review                                     # the last seven days
pinboard review --from 2027-01-04 --to 2027-01-10 --board "Garden shed"
pinboard review --mine
pinboard notify set --weekly all                    # by email on Mondays, off switches it off
```

An AI gets the same with the operation `review` and can write a report from it, for example.
