# Subscribing to the calendar

![Dialog for subscribing with an address just created](bilder/kalender-abo.png)

Notes with a date appear in the calendar you use anyway, next to the dentist and bin collection. Pinboard gives out an address for this, which the calendar asks again and again by itself.

## Setting it up

1. In the [calendar](kalender.md) of Pinboard, press “Subscribe”.
2. Choose what should go in: **My notes** (assignee or helper), **All boards** or a single board.
3. “Create subscription”, then copy the address or directly “Open in the calendar of this device”.

| Calendar | Where the address goes |
|---|---|
| Apple on a Mac | File, “New Calendar Subscription” |
| iPhone, iPad | Calendar, “Calendars” at the bottom, “Add Calendar”, “Add Subscription Calendar” |
| Nextcloud | Calendar, “New calendar”, “New subscription from link” |
| Google Calendar | in the browser “Other calendars”, “From URL” |
| Thunderbird | “New Calendar”, “On the Network” |
| Outlook | “Add calendar”, “Subscribe from web” |

The calendar must be able to reach the server. Google and Outlook on the web ask from outside, so they don't find a Pinboard that only runs in your home network.

## What is in the calendar

- All open notes with a date. Finished and archived ones and templates are missing.
- All day without a [time](erinnerungen.md), half an hour with one. Both count as “free” and block nothing.
- Title, board, assignee and tags. The text of the note stays in Pinboard. If `PINBOARD_PUBLIC_URL` is set, a link leads to the note.

It goes one way: you can only make changes in Pinboard. If a note should run both ways with a calendar, [link it with Nextcloud](verbindungen.md#nextcloud).

**How fast changes arrive** is up to the calendar. Pinboard suggests one hour. Apple lets you set it, Google takes up to a day.

## The address is a key

Whoever knows it can read along without signing in. So it is better to give every device its own subscription, then you can delete one without disturbing the others. Once deleted, the address stops working immediately. The list shows when a subscription was last fetched.

A subscription only ever shows what your account may see right now. If you lose a board, its notes disappear. If your account is blocked, none of your subscriptions work any more. At most 20 subscriptions per account are possible.

## Command line

```sh
pinboard feed add                       # my notes
pinboard feed add --board "Garden shed"
pinboard feed add --all
pinboard feed list
pinboard feed delete <id>
```

Through MCP subscriptions can be listed and deleted, but not created, and the addresses are not shown there.
